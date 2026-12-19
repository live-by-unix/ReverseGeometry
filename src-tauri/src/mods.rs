//! Mod install/update/enable/disable/uninstall operations.

use crate::error::{AppError, AppResult};
use crate::geode::{self, GeodeMod, InstalledMod, ModVersion};
use crate::steam::GameInstall;
use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize)]
pub struct CompatReport {
    pub compatible: bool,
    pub gd_ok: bool,
    pub geode_ok: bool,
    pub gd_requirement: Option<String>,
    pub geode_requirement: Option<String>,
    pub problems: Vec<String>,
}

/// Compare a required GD version spec against the installed version.
/// Specs look like "2.2091", "*", or platform-keyed objects handled by caller.
pub fn gd_version_matches(
    required: &serde_json::Value,
    platform_key: &str,
    installed: Option<&str>,
) -> bool {
    match required {
        serde_json::Value::String(s) => {
            if s == "*" || s.is_empty() {
                return true;
            }
            match (installed, semver::Version::parse(&normalize_gd(s))) {
                (Some(inst), Ok(req)) => {
                    let inst_v = semver::Version::parse(&normalize_gd(inst));
                    match inst_v {
                        Ok(iv) => iv >= req,
                        Err(_) => inst.starts_with(s.trim_start_matches('v')),
                    }
                }
                _ => false,
            }
        }
        serde_json::Value::Object(map) => {
            // Platform-keyed: {"win": "2.2091", "mac": "*"}
            if let Some(spec) = map.get(platform_key).or_else(|| map.get("*")) {
                return gd_version_matches(spec, platform_key, installed);
            }
            // No matching platform key -> treat as unknown/unsupported.
            false
        }
        _ => false,
    }
}

fn normalize_gd(v: &str) -> String {
    // GD versions "2.2091" -> semver "2.2091.0"
    let v = v.trim().trim_start_matches('v');
    let parts: Vec<&str> = v.split('.').collect();
    match parts.len() {
        1 => format!("{v}.0.0"),
        2 => format!("{}.{}.0", parts[0], parts[1]),
        _ => format!("{}.{}.{}", parts[0], parts[1], parts[2]),
    }
}

fn geode_version_matches(required: Option<&str>, installed: Option<&str>) -> bool {
    match (required, installed) {
        (None, _) => true,
        (Some("*"), Some(_)) => true,
        (Some(req), Some(inst)) => {
            let req = req.trim_start_matches('v');
            let inst = inst.trim_start_matches('v');
            match (
                semver::Version::parse(&normalize_geode(req)),
                semver::Version::parse(&normalize_geode(inst)),
            ) {
                (Ok(r), Ok(i)) => i >= r,
                _ => inst == req,
            }
        }
        _ => false,
    }
}

fn normalize_geode(v: &str) -> String {
    let v = v.trim().trim_start_matches('v');
    let parts: Vec<&str> = v.split('.').collect();
    match parts.len() {
        1 => format!("{v}.0.0"),
        2 => format!("{}.{}.0", parts[0], parts[1]),
        _ => v.to_string(),
    }
}

/// Platform keys used by the index's `gd` requirement objects, most specific
/// first. Linux GD runs the Windows build under Proton.
pub fn platform_keys() -> &'static [&'static str] {
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    return &["mac-arm", "mac-intel", "mac"];
    #[cfg(all(target_os = "macos", not(target_arch = "aarch64")))]
    return &["mac-intel", "mac-arm", "mac"];
    #[cfg(target_os = "windows")]
    return &["win", "windows"];
    #[cfg(target_os = "linux")]
    return &["win", "windows"];
    #[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
    return &["win"];
}

/// Pull the GD requirement for this platform out of a `gd` field, which may be
/// a plain string ("2.2091" / "*") or a platform-keyed object.
fn gd_requirement(version: &ModVersion) -> Option<serde_json::Value> {
    match &version.gd {
        serde_json::Value::Object(map) => {
            for key in platform_keys() {
                if let Some(v) = map.get(*key) {
                    return Some(v.clone());
                }
            }
            map.get("*").cloned()
        }
        other => Some(other.clone()),
    }
}

/// Evaluate whether a mod version can run on this installation.
pub fn check_compat(
    version: &ModVersion,
    gd_version: Option<&str>,
    geode_version: Option<&str>,
) -> CompatReport {
    let gd_req = gd_requirement(version);
    let gd_req_str = gd_req.as_ref().filter(|v| !v.is_null()).map(|v| {
        v.as_str()
            .map(String::from)
            .unwrap_or_else(|| v.to_string())
    });
    let geode_req = version.geode.as_deref();

    let gd_ok = match &gd_req {
        None | Some(serde_json::Value::Null) => true,
        Some(v) => gd_version_matches(v, platform_keys()[0], gd_version),
    };
    let geode_ok = geode_version_matches(geode_req, geode_version);

    let mut problems = Vec::new();
    if !gd_ok {
        problems.push(format!(
            "requires GD {} but installed version is {}",
            gd_req_str.as_deref().unwrap_or("unknown"),
            gd_version.unwrap_or("unknown")
        ));
    }
    if !geode_ok {
        problems.push(format!(
            "requires Geode {} but installed version is {}",
            geode_req.unwrap_or("*"),
            geode_version.unwrap_or("unknown")
        ));
    }
    CompatReport {
        compatible: gd_ok && geode_ok,
        gd_ok,
        geode_ok,
        gd_requirement: gd_req_str,
        geode_requirement: geode_req.map(String::from),
        problems,
    }
}

/// Ensure GD is not running before touching the mods directory.
fn ensure_game_closed(game_dir: &Path) -> AppResult<()> {
    if crate::steam::game_running(game_dir) {
        Err(AppError::GameRunning)
    } else {
        Ok(())
    }
}

fn mods_dir(game_dir: &Path) -> PathBuf {
    game_dir.join("geode/mods")
}

/// Numeric-ish version parts for comparison ("v" prefixes and pre-release
/// suffixes are stripped).
fn version_parts(v: &str) -> Vec<u64> {
    v.trim()
        .trim_start_matches('v')
        .split('.')
        .filter_map(|p| {
            p.trim_start_matches(|c: char| !c.is_ascii_digit())
                .parse()
                .ok()
        })
        .collect()
}

/// Pick the newest accepted index version compatible with the detected GD /
/// Geode versions. Falls back to the newest accepted version when nothing is
/// compatible so the caller can surface a precise compat error.
pub fn select_version<'a>(
    versions: &'a [ModVersion],
    gd_version: Option<&str>,
    geode_version: Option<&str>,
) -> Option<&'a ModVersion> {
    let accepted: Vec<&ModVersion> = versions
        .iter()
        .filter(|v| v.status == "accepted" || v.status.is_empty())
        .collect();
    if accepted.is_empty() {
        return None;
    }
    let mut best: Option<&ModVersion> = None;
    for v in &accepted {
        if !check_compat(v, gd_version, geode_version).compatible {
            continue;
        }
        if best.map_or(true, |b| version_newer(&v.version, &b.version)) {
            best = Some(v);
        }
    }
    if best.is_some() {
        return best;
    }
    // Nothing compatible: return the newest accepted so install_mod reports
    // the compatibility problem against the real latest version.
    let mut newest = accepted[0];
    for v in &accepted[1..] {
        if version_newer(&v.version, &newest.version) {
            newest = v;
        }
    }
    Some(newest)
}

/// Install a mod version, including any missing index dependencies (installed
/// recursively, newest compatible version each). Downloads to temp, verifies,
/// backs up any existing file, then atomically places the `.geode`.
/// `loader_state` is the Geode loader `saved.json` path; auto-installed
/// dependencies are marked enabled there so they actually load.
pub async fn install_mod(
    game: &GameInstall,
    mod_: &GeodeMod,
    version: &ModVersion,
    gd_version: Option<&str>,
    geode_version: Option<&str>,
    loader_state: Option<&Path>,
) -> AppResult<InstalledMod> {
    install_mod_inner(
        game,
        mod_,
        version,
        gd_version,
        geode_version,
        loader_state,
        &mut std::collections::HashSet::new(),
        0,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
async fn install_mod_inner(
    game: &GameInstall,
    mod_: &GeodeMod,
    version: &ModVersion,
    gd_version: Option<&str>,
    geode_version: Option<&str>,
    loader_state: Option<&Path>,
    visited: &mut std::collections::HashSet<String>,
    depth: u32,
) -> AppResult<InstalledMod> {
    if depth > 10 {
        return Err(AppError::msg("dependency resolution too deep"));
    }
    ensure_game_closed(&game.game_dir)?;
    let compat = check_compat(version, gd_version, geode_version);
    if !compat.compatible {
        return Err(AppError::msg(format!(
            "mod {} is not compatible: {}",
            mod_.id,
            compat.problems.join("; ")
        )));
    }

    // Install missing dependencies first so the mod loads correctly.
    if !version.dependencies.is_empty() {
        let installed_ids: std::collections::HashSet<String> =
            geode::list_installed_mods(&game.game_dir)?
                .into_iter()
                .map(|m| m.id)
                .collect();
        for dep in &version.dependencies {
            if installed_ids.contains(&dep.id) || visited.contains(&dep.id) {
                continue;
            }
            visited.insert(dep.id.clone());
            let dep_mod = geode::get_mod(&dep.id)
                .await
                .map_err(|e| AppError::msg(format!("dependency {} of {}: {e}", dep.id, mod_.id)))?;
            let dep_ver = select_version(&dep_mod.versions, gd_version, geode_version)
                .cloned()
                .ok_or_else(|| {
                    AppError::msg(format!("no installable version of dependency {}", dep.id))
                })?;
            let dep_result = Box::pin(install_mod_inner(
                game,
                &dep_mod,
                &dep_ver,
                gd_version,
                geode_version,
                loader_state,
                visited,
                depth + 1,
            ))
            .await?;
            // A dependency that was previously disabled must be enabled or the
            // dependent mod will fail to load.
            if let Some(p) = loader_state {
                let _ = geode::set_loader_enabled(p, &dep.id, true);
            }
            let _ = dep_result;
        }
    }

    let dir = mods_dir(&game.game_dir);
    tokio::fs::create_dir_all(&dir).await?;

    let tmp = dir.join(format!(
        ".rg-tmp-{}-{}",
        mod_.id.replace(
            |c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_'),
            "_"
        ),
        crate::util::now_unix()
    ));
    geode::download_mod(version, &tmp).await?;

    let safe_id: String = mod_
        .id
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let dest = dir.join(format!("{safe_id}.geode"));
    // Never silently overwrite: if the file exists and differs, keep a backup.
    if dest.exists() {
        let bak = dest.with_extension("geode.rgbackup");
        let _ = tokio::fs::copy(&dest, &bak).await;
    }
    tokio::fs::rename(&tmp, &dest).await?;

    // Also refresh Geode's extracted cache dir if present.
    let unzipped = game.game_dir.join("geode/unzipped").join(&mod_.id);
    if unzipped.exists() {
        let _ = tokio::fs::remove_dir_all(&unzipped).await;
    }

    let installed = geode::list_installed_mods(&game.game_dir)?
        .into_iter()
        .find(|m| m.id == mod_.id)
        .ok_or_else(|| AppError::msg("installed mod not found after install"))?;
    Ok(installed)
}

/// Uninstall a mod by id (removes the `.geode` file, keeps resources).
pub async fn uninstall_mod(game: &GameInstall, mod_id: &str) -> AppResult<()> {
    ensure_game_closed(&game.game_dir)?;
    let dir = mods_dir(&game.game_dir);
    // Mod ids are `author.name`; reject anything that could escape the dir.
    if mod_id.contains('/') || mod_id.contains('\\') || mod_id.contains("..") {
        return Err(AppError::msg("invalid mod id"));
    }
    for suffix in [".geode", ".geode.disabled"] {
        let p = dir.join(format!("{mod_id}{suffix}"));
        if p.exists() {
            tokio::fs::remove_file(&p).await?;
            return Ok(());
        }
    }
    Err(AppError::NotFound(format!("mod {mod_id}")))
}

/// Newest accepted (installable) version in a mod's version list.
pub fn latest_accepted(versions: &[ModVersion]) -> Option<ModVersion> {
    let mut best: Option<&ModVersion> = None;
    for v in versions {
        if !(v.status == "accepted" || v.status.is_empty()) {
            continue;
        }
        if best.map_or(true, |b| version_newer(&v.version, &b.version)) {
            best = Some(v);
        }
    }
    best.cloned()
}

/// Find the latest accepted index version for a mod id. Uses the cheap mod
/// endpoint first (it embeds the latest version); falls back to the full
/// version history when the embedded list has nothing installable.
pub async fn latest_index_version(mod_id: &str) -> AppResult<Option<ModVersion>> {
    let m = geode::get_mod_meta(mod_id).await?;
    if let Some(v) = latest_accepted(&m.versions) {
        return Ok(Some(v));
    }
    let full = geode::get_mod(mod_id).await?;
    Ok(latest_accepted(&full.versions))
}

/// Check installed mods against the index; returns (mod, latest_version, update_available).
/// Index lookups run concurrently so a page of ~15 mods resolves in one round-trip.
pub async fn check_updates(installed: &[InstalledMod]) -> Vec<(InstalledMod, Option<ModVersion>)> {
    let mut handles = Vec::with_capacity(installed.len());
    for (i, m) in installed.iter().enumerate() {
        let id = m.id.clone();
        handles.push(tokio::spawn(async move {
            (i, latest_index_version(&id).await.ok().flatten())
        }));
    }
    let mut latest: Vec<Option<ModVersion>> = vec![None; installed.len()];
    for h in handles {
        if let Ok((i, v)) = h.await {
            latest[i] = v;
        }
    }
    let mut out = Vec::new();
    for (m, v) in installed.iter().zip(latest) {
        let update = v
            .as_ref()
            .map(|lv| version_newer(&lv.version, &m.version))
            .unwrap_or(false);
        if update {
            out.push((m.clone(), v));
        }
    }
    out
}

/// Rough semver-ish comparison tolerant of "v" prefixes.
pub fn version_newer(a: &str, b: &str) -> bool {
    version_parts(a) > version_parts(b)
}

/// Resolve missing dependencies of a mod version from the index.
pub async fn missing_dependencies(
    version: &ModVersion,
    installed_ids: &std::collections::HashSet<String>,
) -> AppResult<Vec<geode::ModDependency>> {
    let mut missing = Vec::new();
    for dep in &version.dependencies {
        if !installed_ids.contains(&dep.id) {
            missing.push(dep.clone());
        }
    }
    Ok(missing)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gd_version_matching() {
        let req = serde_json::json!("2.2091");
        assert!(gd_version_matches(&req, "win", Some("2.2091")));
        assert!(gd_version_matches(&req, "win", Some("2.2097")));
        assert!(!gd_version_matches(&req, "win", Some("2.2081")));
        assert!(!gd_version_matches(&req, "win", None));
        assert!(gd_version_matches(
            &serde_json::json!("*"),
            "win",
            Some("2.1")
        ));
        let obj = serde_json::json!({"win": "2.2091", "mac": "2.2000"});
        assert!(gd_version_matches(&obj, "win", Some("2.2091")));
        assert!(!gd_version_matches(&obj, "win", Some("2.1999")));
    }

    #[test]
    fn version_compare() {
        assert!(version_newer("1.2.0", "1.1.9"));
        assert!(version_newer("v2.0", "1.9.9"));
        assert!(!version_newer("1.0.0", "1.0.0"));
        assert!(!version_newer("1.0.0", "1.0.1"));
    }

    #[test]
    fn select_version_picks_newest_compatible() {
        let mk = |v: &str, gd: &str, status: &str| {
            serde_json::from_value::<ModVersion>(serde_json::json!({
                "version": v, "download_link": "https://x", "status": status,
                "gd": {"win": gd}, "geode": "6.0.0"
            }))
            .unwrap()
        };
        let versions = vec![
            mk("2.0.0", "2.2091", "accepted"),
            mk("1.5.0", "2.2000", "accepted"),
            mk("1.0.0", "9.9.9", "accepted"),
            mk("0.9.0", "2.2091", "pending"),
        ];
        let sel = select_version(&versions, Some("2.2091"), Some("6.1.0")).unwrap();
        assert_eq!(sel.version, "2.0.0");
        // With an old GD only 1.0.0-era reqs... none compatible -> newest accepted.
        let sel = select_version(&versions, Some("2.1000"), Some("6.1.0")).unwrap();
        assert_eq!(sel.version, "2.0.0");
    }

    #[test]
    fn compat_report() {
        let v: ModVersion = serde_json::json!({
            "version": "1.0.0",
            "download_link": "https://x",
            "gd": {"win": "2.2091"},
            "geode": "6.0.0"
        })
        .pipe(|j| serde_json::from_value(j).unwrap());
        let ok = check_compat(&v, Some("2.2091"), Some("6.1.0"));
        assert!(ok.compatible);
        let bad = check_compat(&v, Some("2.1000"), Some("6.1.0"));
        assert!(!bad.compatible);
        assert!(!bad.gd_ok);
    }

    trait Pipe: Sized {
        fn pipe<R>(self, f: impl FnOnce(Self) -> R) -> R {
            f(self)
        }
    }
    impl<T> Pipe for T {}
}
