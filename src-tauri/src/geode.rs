//! Geode mod index client (api.geode-sdk.org) and local mod scanning.

use crate::error::{AppError, AppResult};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const INDEX_BASE: &str = "https://api.geode-sdk.org/v1";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeodeMod {
    pub id: String,
    pub name: String,
    pub description: String,
    #[serde(default)]
    pub about: Option<String>,
    #[serde(default)]
    pub changelog: Option<String>,
    #[serde(default)]
    pub featured: bool,
    #[serde(default)]
    pub download_count: u64,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub developers: Vec<ModDeveloper>,
    #[serde(default)]
    pub versions: Vec<ModVersion>,
    #[serde(default)]
    pub links: ModLinks,
    #[serde(default)]
    pub repository: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModDeveloper {
    pub username: String,
    #[serde(default)]
    pub display_name: String,
    #[serde(default)]
    pub is_owner: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModVersion {
    pub version: String,
    #[serde(default)]
    pub description: String,
    pub download_link: String,
    #[serde(default)]
    pub hash: Option<String>,
    #[serde(default)]
    pub geode: Option<String>,
    #[serde(default)]
    pub gd: serde_json::Value,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub early_load: bool,
    #[serde(default)]
    pub requires_patching: bool,
    #[serde(default)]
    pub api: bool,
    #[serde(default)]
    pub dependencies: Vec<ModDependency>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModDependency {
    pub id: String,
    #[serde(default)]
    pub version: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ModLinks {
    #[serde(default)]
    pub source: Option<String>,
    #[serde(default)]
    pub homepage: Option<String>,
    #[serde(default)]
    pub community: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct IndexPage {
    pub mods: Vec<GeodeMod>,
    pub total: Option<u64>,
}

#[derive(Debug, Deserialize)]
struct ApiResponse<T> {
    #[serde(default)]
    error: String,
    payload: Option<T>,
}

fn http_client() -> AppResult<reqwest::Client> {
    Ok(reqwest::Client::builder()
        .user_agent("ReverseGeometry/1.0 (+https://github.com)")
        .timeout(std::time::Duration::from_secs(30))
        .build()?)
}

/// List/search mods from the index. `query` matches name/id/description.
pub async fn list_mods(
    query: Option<&str>,
    featured_only: bool,
    limit: u32,
    offset: u32,
) -> AppResult<IndexPage> {
    let mut url = format!("{INDEX_BASE}/mods?limit={limit}&offset={offset}");
    if let Some(q) = query {
        if !q.trim().is_empty() {
            url.push_str(&format!("&query={}", urlencoding(q)));
        }
    }
    let resp: ApiResponse<serde_json::Value> =
        http_client()?.get(&url).send().await?.json().await?;
    if !resp.error.is_empty() {
        return Err(AppError::msg(format!("Geode index error: {}", resp.error)));
    }
    let payload = resp
        .payload
        .ok_or_else(|| AppError::msg("empty index response"))?;
    let data = payload
        .get("data")
        .and_then(|d| d.as_array())
        .cloned()
        .unwrap_or_default();
    let total = payload.get("total").and_then(|t| t.as_u64());
    let mut mods: Vec<GeodeMod> = data
        .into_iter()
        .filter_map(|v| serde_json::from_value(v).ok())
        .collect();
    if featured_only {
        mods.retain(|m| m.featured);
    }
    Ok(IndexPage { mods, total })
}

pub async fn get_mod(id: &str) -> AppResult<GeodeMod> {
    let url = format!("{INDEX_BASE}/mods/{}", urlencoding(id));
    let resp: ApiResponse<GeodeMod> = http_client()?.get(&url).send().await?.json().await?;
    if !resp.error.is_empty() {
        return Err(AppError::msg(format!("Geode index error: {}", resp.error)));
    }
    resp.payload
        .ok_or_else(|| AppError::NotFound(format!("mod {id}")))
}

fn urlencoding(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '~') {
                c.to_string()
            } else {
                format!("%{:02X}", c as u32)
            }
        })
        .collect()
}

/// Download a mod version to `dest` (.geode file), verifying hash when the
/// index provides one.
pub async fn download_mod(version: &ModVersion, dest: &Path) -> AppResult<PathBuf> {
    let resp = http_client()?.get(&version.download_link).send().await?;
    if !resp.status().is_success() {
        return Err(AppError::msg(format!(
            "download failed: HTTP {}",
            resp.status()
        )));
    }
    let bytes = resp.bytes().await?;
    if let Some(expected) = &version.hash {
        let actual = crate::util::sha256_bytes(&bytes);
        if !actual.eq_ignore_ascii_case(expected.trim_start_matches("sha256:")) {
            return Err(AppError::msg(format!(
                "mod hash mismatch: expected {expected}, got {actual}"
            )));
        }
    }
    tokio::fs::create_dir_all(dest.parent().unwrap_or(dest)).await?;
    tokio::fs::write(dest, &bytes).await?;
    Ok(dest.to_path_buf())
}

/// A mod installed locally (a `.geode` file in `geode/mods`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstalledMod {
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub geode_req: Option<String>,
    #[serde(default)]
    pub gd_req: serde_json::Value,
    pub path: PathBuf,
    pub size_bytes: u64,
    pub modified_at: i64,
}

fn read_mod_json_from_geode(path: &Path) -> Option<serde_json::Value> {
    let f = std::fs::File::open(path).ok()?;
    let mut zip = zip::ZipArchive::new(f).ok()?;
    let mut file = zip.by_name("mod.json").ok()?;
    let mut s = String::new();
    use std::io::Read;
    file.read_to_string(&mut s).ok()?;
    serde_json::from_str(&s).ok()
}

pub fn list_installed_mods(game_dir: &Path) -> AppResult<Vec<InstalledMod>> {
    let mods_dir = game_dir.join("geode/mods");
    let mut out = Vec::new();
    if !mods_dir.is_dir() {
        return Ok(out);
    }
    for entry in std::fs::read_dir(&mods_dir)? {
        let entry = entry?;
        let p = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if !(name.ends_with(".geode") || name.ends_with(".geode.disabled")) {
            continue;
        }
        let meta = entry.metadata()?;
        let modified_at = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        let json = read_mod_json_from_geode(&p);
        let get = |k: &str| json.as_ref().and_then(|j| j.get(k)).cloned();
        out.push(InstalledMod {
            id: get("id")
                .and_then(|v| v.as_str().map(String::from))
                .unwrap_or_else(|| {
                    name.trim_end_matches(".geode")
                        .trim_end_matches(".disabled")
                        .to_string()
                }),
            name: get("name")
                .and_then(|v| v.as_str().map(String::from))
                .unwrap_or_else(|| name.clone()),
            version: get("version")
                .and_then(|v| v.as_str().map(String::from))
                .unwrap_or_default(),
            author: get("developer")
                .and_then(|v| v.as_str().map(String::from))
                .unwrap_or_default(),
            description: get("description")
                .and_then(|v| v.as_str().map(String::from))
                .unwrap_or_default(),
            geode_req: get("geode").and_then(|v| v.as_str().map(String::from)),
            gd_req: get("gd").unwrap_or(serde_json::Value::Null),
            path: p,
            size_bytes: meta.len(),
            modified_at,
        });
    }
    out.sort_by_key(|a| a.name.to_lowercase());
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_index_mod() {
        let json = r#"{"id":"a.b","name":"B","description":"d","versions":[{"version":"1.0.0","download_link":"https://x","gd":{"win":"2.2091"},"geode":"6.0.0"}]}"#;
        let m: GeodeMod = serde_json::from_str(json).unwrap();
        assert_eq!(m.id, "a.b");
        assert_eq!(m.versions[0].version, "1.0.0");
        assert_eq!(m.versions[0].gd["win"], "2.2091");
    }

    #[test]
    fn urlencoding_works() {
        assert_eq!(urlencoding("a b/c"), "a%20b%2Fc");
        assert_eq!(urlencoding("geode.node-ids"), "geode.node-ids");
    }
}
