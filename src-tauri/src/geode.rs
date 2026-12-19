//! Geode mod index client (api.geode-sdk.org) and local mod scanning.

use crate::error::{AppError, AppResult};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const INDEX_BASE: &str = "https://api.geode-sdk.org/v1";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeodeMod {
    pub id: String,
    /// Display name. The index omits this at the top level and only provides
    /// it inside each version object, so callers must run `normalize_mod`.
    #[serde(default)]
    pub name: String,
    #[serde(default)]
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
    /// Mod display name (the index puts it on the version object).
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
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
/// The index paginates with 1-based `page` (10 items per page); `offset` is
/// silently ignored by the API.
pub async fn list_mods(
    query: Option<&str>,
    featured_only: bool,
    page: u32,
) -> AppResult<IndexPage> {
    let mut url = format!("{INDEX_BASE}/mods?page={}", page.max(1));
    if featured_only {
        url.push_str("&featured=true");
    }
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
    let total = payload
        .get("count")
        .or_else(|| payload.get("total"))
        .and_then(|t| t.as_u64());
    let mut mods: Vec<GeodeMod> = data
        .into_iter()
        .filter_map(|v| serde_json::from_value::<GeodeMod>(v).ok())
        .map(normalize_mod)
        .collect();
    if featured_only {
        mods.retain(|m| m.featured);
    }
    Ok(IndexPage { mods, total })
}

/// The index stores the display name/description on each version object, not
/// on the mod itself. Backfill them from the newest version when missing and
/// drop versions that carry no download link.
pub fn normalize_mod(mut m: GeodeMod) -> GeodeMod {
    m.versions.retain(|v| !v.download_link.is_empty());
    if m.name.is_empty() {
        if let Some(v) = m.versions.first() {
            m.name = v.name.clone();
        }
    }
    if m.name.is_empty() {
        m.name = m.id.clone();
    }
    if m.description.is_empty() {
        if let Some(v) = m.versions.first() {
            m.description = v.description.clone();
        }
    }
    m
}

/// Fetch every released version of a mod (the mod payload only embeds the
/// latest one). Returns an empty vec on failure so callers can fall back.
pub async fn get_mod_versions(id: &str) -> AppResult<Vec<ModVersion>> {
    let client = http_client()?;
    let mut out = Vec::new();
    // The index caps every endpoint at 10 items per page and paginates with a
    // 1-based `page` parameter.
    for page in 1..=50u32 {
        let url = format!(
            "{INDEX_BASE}/mods/{}/versions?page={}",
            urlencoding(id),
            page
        );
        let resp: ApiResponse<serde_json::Value> = client.get(&url).send().await?.json().await?;
        if !resp.error.is_empty() {
            return Err(AppError::msg(format!("Geode index error: {}", resp.error)));
        }
        let payload = resp
            .payload
            .ok_or_else(|| AppError::msg("empty versions response"))?;
        let data = payload
            .get("data")
            .and_then(|d| d.as_array())
            .cloned()
            .unwrap_or_default();
        let n = data.len();
        out.extend(
            data.into_iter()
                .filter_map(|v| serde_json::from_value::<ModVersion>(v).ok())
                .filter(|v| !v.download_link.is_empty()),
        );
        if n < 10 {
            break;
        }
    }
    // The API ignores `offset` and repeats page 1 if asked past the end, so
    // dedupe by version string as a safety net.
    let mut seen = std::collections::HashSet::new();
    out.retain(|v| seen.insert(v.version.clone()));
    Ok(out)
}

/// Fetch just the mod payload without the full version history — much cheaper
/// for update checks across many installed mods.
pub async fn get_mod_meta(id: &str) -> AppResult<GeodeMod> {
    let url = format!("{INDEX_BASE}/mods/{}", urlencoding(id));
    let resp: ApiResponse<GeodeMod> = http_client()?.get(&url).send().await?.json().await?;
    if !resp.error.is_empty() {
        return Err(AppError::msg(format!("Geode index error: {}", resp.error)));
    }
    resp.payload
        .map(normalize_mod)
        .ok_or_else(|| AppError::NotFound(format!("mod {id}")))
}

pub async fn get_mod(id: &str) -> AppResult<GeodeMod> {
    let mut m = get_mod_meta(id).await?;
    // Replace the embedded latest-only version list with the full history so
    // version selection, dependency info and update checks have real data.
    if let Ok(all) = get_mod_versions(id).await {
        if !all.is_empty() {
            m.versions = all;
        }
    }
    Ok(normalize_mod(m))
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
    /// Whether Geode will load the mod (from the loader's `saved.json`).
    #[serde(default = "default_enabled")]
    pub enabled: bool,
    pub path: PathBuf,
    pub size_bytes: u64,
    pub modified_at: i64,
}

fn default_enabled() -> bool {
    true
}

/// Path of the Geode loader state file inside a GeometryDash config dir.
/// Geode records per-mod load state as `should-load-<modid>` keys in
/// `geode/mods/geode.loader/saved.json` under the game's config directory
/// (the same directory that holds the save files).
pub fn loader_saved_json(save_dir: &Path) -> PathBuf {
    save_dir.join("geode/mods/geode.loader/saved.json")
}

/// Read the `should-load-<modid>` flags from a loader `saved.json`.
/// Mods without an explicit key default to enabled.
pub fn loader_enabled_map(path: &Path) -> std::collections::HashMap<String, bool> {
    let mut map = std::collections::HashMap::new();
    if let Ok(text) = std::fs::read_to_string(path) {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) {
            if let Some(obj) = v.as_object() {
                for (k, val) in obj {
                    if let Some(id) = k.strip_prefix("should-load-") {
                        if let Some(b) = val.as_bool() {
                            map.insert(id.to_string(), b);
                        }
                    }
                }
            }
        }
    }
    map
}

/// Set `should-load-<modid>` in the loader state file, creating it when the
/// file does not exist yet. Other keys are preserved.
pub fn set_loader_enabled(path: &Path, mod_id: &str, enabled: bool) -> AppResult<()> {
    let mut v: serde_json::Value = std::fs::read_to_string(path)
        .ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .filter(|v| v.is_object())
        .unwrap_or_else(|| serde_json::json!({}));
    v[format!("should-load-{mod_id}")] = serde_json::Value::Bool(enabled);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    crate::util::atomic_write(path, serde_json::to_string_pretty(&v)?.as_bytes())
}

/// Remove all loader state keys belonging to a mod (used on uninstall).
pub fn remove_loader_mod_state(path: &Path, mod_id: &str) -> AppResult<()> {
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(_) => return Ok(()),
    };
    let mut v: serde_json::Value = match serde_json::from_str::<serde_json::Value>(&text) {
        Ok(v) if v.is_object() => v,
        _ => return Ok(()),
    };
    if let Some(obj) = v.as_object_mut() {
        obj.remove(&format!("should-load-{mod_id}"));
        obj.remove(&format!("is-pinned-{mod_id}"));
        if let Some(serde_json::Value::Array(list)) = obj.get_mut("recently-updated") {
            list.retain(|e| e.get("id").and_then(|i| i.as_str()) != Some(mod_id));
        }
    }
    crate::util::atomic_write(path, serde_json::to_string_pretty(&v)?.as_bytes())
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
    list_installed_mods_with_enabled(game_dir, &std::collections::HashMap::new())
}

/// Like `list_installed_mods`, but marks each mod's enabled state from the
/// loader's `saved.json` flags.
pub fn list_installed_mods_with_enabled(
    game_dir: &Path,
    enabled_map: &std::collections::HashMap<String, bool>,
) -> AppResult<Vec<InstalledMod>> {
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
        let id = get("id")
            .and_then(|v| v.as_str().map(String::from))
            .unwrap_or_else(|| {
                name.trim_end_matches(".geode")
                    .trim_end_matches(".disabled")
                    .to_string()
            });
        let enabled = enabled_map.get(&id).copied().unwrap_or(true);
        out.push(InstalledMod {
            id,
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
            enabled,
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

    #[test]
    fn normalizes_real_index_shape() {
        // The real index omits top-level name/description and puts them on the
        // version objects; gd is a platform-keyed object.
        let json = r#"{"id":"a.b","repository":null,"featured":false,"download_count":1,"developers":[],"tags":[],"links":{"source":null},"versions":[{"name":"Bee","description":"mod desc","version":"1.0.0","download_link":"https://x","hash":"abc","geode":"6.0.0","gd":{"win":"2.2091","mac-arm":"2.2091"},"status":"accepted","dependencies":[]}]}"#;
        let m: GeodeMod = serde_json::from_value(serde_json::from_str(json).unwrap()).unwrap();
        let m = normalize_mod(m);
        assert_eq!(m.name, "Bee");
        assert_eq!(m.description, "mod desc");
        assert_eq!(m.versions[0].gd["win"], "2.2091");
        assert_eq!(m.versions[0].dependencies.len(), 0);
    }

    #[test]
    fn drops_versions_without_download() {
        let json = r#"{"id":"a.b","versions":[{"name":"B","version":"1.0.0","download_link":""},{"name":"B","version":"1.0.1","download_link":"https://x"}]}"#;
        let m: GeodeMod = serde_json::from_value(serde_json::from_str(json).unwrap()).unwrap();
        let m = normalize_mod(m);
        assert_eq!(m.versions.len(), 1);
        assert_eq!(m.versions[0].version, "1.0.1");
    }

    #[test]
    fn loader_enabled_state_roundtrip() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("geode/mods/geode.loader/saved.json");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, r#"{"should-load-a.b":true,"other-key":1}"#).unwrap();

        let map = loader_enabled_map(&path);
        assert_eq!(map.get("a.b"), Some(&true));
        assert_eq!(map.get("missing"), None);

        set_loader_enabled(&path, "a.b", false).unwrap();
        set_loader_enabled(&path, "c.d", true).unwrap();
        let v: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(v["should-load-a.b"], false);
        assert_eq!(v["should-load-c.d"], true);
        assert_eq!(v["other-key"], 1);

        remove_loader_mod_state(&path, "a.b").unwrap();
        let v: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert!(v.get("should-load-a.b").is_none());
        assert_eq!(v["should-load-c.d"], true);
    }

    #[test]
    fn set_loader_enabled_creates_file() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("nested/geode.loader/saved.json");
        set_loader_enabled(&path, "x.y", false).unwrap();
        assert!(path.is_file());
        assert_eq!(loader_enabled_map(&path).get("x.y"), Some(&false));
    }
}
