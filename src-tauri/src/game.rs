//! Geometry Dash installation details: version detection, save paths,
//! Geode presence.

use crate::error::{AppError, AppResult};
use crate::steam::GameInstall;
use serde::Serialize;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize)]
pub struct GameInfo {
    pub install: GameInstall,
    /// Detected GD version like "2.2091", when determinable.
    pub gd_version: Option<String>,
    pub version_source: Option<String>,
    pub executable: Option<PathBuf>,
    pub running: bool,
    pub save_dir: Option<PathBuf>,
    pub geode_version: Option<String>,
    pub geode_installed: bool,
}

/// GD's version is not stored in a plain file we can rely on across
/// platforms. When Geode is installed its loader logs the detected GD
/// version ("Running Geode vX in Geometry Dash vY"). We parse the newest
/// log. Without Geode we report `None` and fall back to the Steam build id.
pub fn detect_gd_version(game_dir: &std::path::Path) -> Option<(String, String)> {
    let logs = game_dir.join("geode/logs");
    let mut newest: Option<(std::time::SystemTime, PathBuf)> = None;
    if let Ok(rd) = std::fs::read_dir(&logs) {
        for e in rd.flatten() {
            let p = e.path();
            if p.extension().map(|x| x == "log").unwrap_or(false) {
                if let Ok(meta) = e.metadata() {
                    if let Ok(mtime) = meta.modified() {
                        if newest.as_ref().map(|(t, _)| mtime > *t).unwrap_or(true) {
                            newest = Some((mtime, p));
                        }
                    }
                }
            }
        }
    }
    let path = newest?.1;
    let text = std::fs::read_to_string(path).ok()?;
    // Format: "Running Geode v6.1.0 in Geometry Dash v2.2091 on Windows"
    for line in text.lines().take(50) {
        if let Some(idx) = line.find("Geometry Dash v") {
            let rest = &line[idx + "Geometry Dash v".len()..];
            let ver: String = rest
                .chars()
                .take_while(|c| c.is_ascii_digit() || *c == '.')
                .collect();
            if !ver.is_empty() {
                return Some((ver, "geode-log".to_string()));
            }
        }
    }
    None
}

pub fn detect_geode_version(game_dir: &std::path::Path) -> Option<String> {
    // The loader's mod.json carries the Geode version.
    let loader = game_dir.join("geode/resources/geode.loader/mod.json");
    if let Ok(text) = std::fs::read_to_string(&loader) {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) {
            if let Some(v) = v.get("version").and_then(|v| v.as_str()) {
                return Some(v.trim_start_matches('v').to_string());
            }
            if let Some(v) = v.get("geode").and_then(|v| v.as_str()) {
                return Some(v.trim_start_matches('v').to_string());
            }
        }
    }
    // Fall back to scanning Geode.dll strings for a semver-looking token.
    #[cfg(windows)]
    let dll = game_dir.join("Geode.dll");
    #[cfg(not(windows))]
    let dll = game_dir.join("libGeode.dylib");
    if dll.exists() {
        if let Ok(bytes) = std::fs::read(&dll) {
            // crude scan: find "6.1.0" style tokens
            let mut cur = String::new();
            for &b in bytes.iter() {
                if b.is_ascii_digit() || b == b'.' {
                    cur.push(b as char);
                } else {
                    if cur.matches('.').count() == 2 && cur.len() <= 10 {
                        let parts: Vec<&str> = cur.split('.').collect();
                        if parts.iter().all(|p| !p.is_empty() && p.len() <= 4)
                            && parts[0]
                                .parse::<u32>()
                                .map(|n| (4..=9).contains(&n))
                                .unwrap_or(false)
                        {
                            return Some(cur.trim_end_matches('.').to_string());
                        }
                    }
                    cur.clear();
                }
            }
        }
    }
    None
}

/// Platform-specific GD save directory. On Linux with Proton the game runs
/// inside the compatdata prefix; on Windows/macOS it is a plain directory.
pub fn save_dir_candidates(steam_root: &std::path::Path, game: &GameInstall) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    #[cfg(target_os = "windows")]
    {
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            dirs.push(PathBuf::from(local).join("GeometryDash"));
        }
    }
    #[cfg(target_os = "macos")]
    {
        if let Some(home) = directories::BaseDirs::new().map(|b| b.home_dir().to_path_buf()) {
            dirs.push(home.join("Library/Application Support/GeometryDash"));
        }
    }
    #[cfg(target_os = "linux")]
    {
        // Proton prefix first.
        for lib in crate::steam::library_folders(steam_root).unwrap_or_default() {
            dirs.push(
                lib.path
                    .join("steamapps/compatdata")
                    .join(game.app_id.to_string())
                    .join("pfx/drive_c/users/steamuser/AppData/Local/GeometryDash"),
            );
        }
        // Flatpak Steam has its own compatdata location; also try ~/.local/share path.
        if let Some(home) = directories::BaseDirs::new().map(|b| b.home_dir().to_path_buf()) {
            dirs.push(
                home.join(".var/app/com.valvesoftware.Steam/.var/app/com.valvesoftware.Steam/steam/steamapps/compatdata")
                    .join(game.app_id.to_string())
                    .join("pfx/drive_c/users/steamuser/AppData/Local/GeometryDash"),
            );
        }
    }
    dirs.retain(|d| d.is_dir());
    dirs
}

/// Files considered part of a GD save/profile on disk.
pub const SAVE_FILE_PATTERNS: &[&str] = &[
    "CCGameManager.dat",
    "CCGameManager2.dat",
    "CCLocalLevels.dat",
    "CCLocalLevels2.dat",
    "local.dat",
    "GDSave.dat",
    "CCGameManager.dat.bak",
];

pub fn collect_save_files(save_dir: &std::path::Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for pat in SAVE_FILE_PATTERNS {
        let p = save_dir.join(pat);
        if p.is_file() {
            out.push(p);
        }
    }
    // Also pick up any other top-level *.dat files that look like saves.
    if let Ok(rd) = std::fs::read_dir(save_dir) {
        for e in rd.flatten() {
            let p = e.path();
            if p.is_file()
                && p.extension().map(|x| x == "dat").unwrap_or(false)
                && !out.contains(&p)
            {
                out.push(p);
            }
        }
    }
    out
}

pub fn game_info(game: &GameInstall, steam_root: &std::path::Path) -> AppResult<GameInfo> {
    let executable = {
        #[cfg(windows)]
        {
            let p = game.game_dir.join("GeometryDash.exe");
            p.exists().then_some(p)
        }
        #[cfg(not(windows))]
        {
            // Linux/macOS run the Windows binary through Proton/Wine.
            let p = game.game_dir.join("GeometryDash.exe");
            p.exists().then_some(p)
        }
    };
    let save_dirs = save_dir_candidates(steam_root, game);
    let (gd_version, version_source) = detect_gd_version(&game.game_dir)
        .map(|(v, s)| (Some(v), Some(s)))
        .unwrap_or((None, None));
    Ok(GameInfo {
        install: game.clone(),
        gd_version,
        version_source,
        executable,
        running: crate::steam::game_running(&game.game_dir),
        save_dir: save_dirs.into_iter().next(),
        geode_version: detect_geode_version(&game.game_dir),
        geode_installed: game.game_dir.join("geode/mods").is_dir(),
    })
}

#[allow(dead_code)]
fn _unused(_: AppError) -> AppResult<()> {
    Ok(())
}
