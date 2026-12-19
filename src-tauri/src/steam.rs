//! Steam installation, library and process detection.

use crate::error::{AppError, AppResult};
use crate::vdf::{self, VdfValue};
use serde::Serialize;
use std::path::{Path, PathBuf};

pub const GD_APP_ID: u32 = 322170;

#[derive(Debug, Clone, Serialize)]
pub struct SteamInstall {
    pub root: PathBuf,
    pub client_type: String, // "native" | "flatpak" | "unknown"
}

#[derive(Debug, Clone, Serialize)]
pub struct GameInstall {
    pub app_id: u32,
    pub name: String,
    pub installdir: String,
    pub game_dir: PathBuf,
    pub library_path: PathBuf,
    pub build_id: Option<String>,
    pub manifest_id: Option<String>,
    pub size_on_disk: Option<u64>,
    pub last_updated: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct LibraryFolder {
    pub path: PathBuf,
    pub apps: Vec<u32>,
}

fn candidate_steam_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    #[cfg(target_os = "windows")]
    {
        if let Ok(p) = std::env::var("ProgramFiles(x86)") {
            roots.push(PathBuf::from(p).join("Steam"));
        }
        if let Ok(p) = std::env::var("ProgramFiles") {
            roots.push(PathBuf::from(p).join("Steam"));
        }
        if let Some(home) = directories::BaseDirs::new().map(|b| b.home_dir().to_path_buf()) {
            roots.push(home.join("Steam"));
        }
    }
    #[cfg(target_os = "macos")]
    {
        if let Some(home) = directories::BaseDirs::new().map(|b| b.home_dir().to_path_buf()) {
            roots.push(home.join("Library/Application Support/Steam"));
        }
    }
    #[cfg(target_os = "linux")]
    {
        let home = directories::BaseDirs::new().map(|b| b.home_dir().to_path_buf());
        if let Some(home) = &home {
            roots.push(home.join(".steam/steam"));
            roots.push(home.join(".local/share/Steam"));
            roots.push(
                home.join(
                    ".var/app/com.valvesoftware.Steam/.var/app/com.valvesoftware.Steam/steam",
                ),
            );
            if let Ok(xdg) = std::env::var("XDG_DATA_HOME") {
                roots.push(PathBuf::from(xdg).join("Steam"));
            }
        }
        if let Ok(steam_path) = std::env::var("STEAMROOT") {
            roots.push(PathBuf::from(steam_path));
        }
    }
    roots
}

#[cfg(target_os = "windows")]
fn registry_steam_path() -> Option<PathBuf> {
    use winreg::enums::*;
    use winreg::RegKey;
    for (hive, path) in [
        (HKEY_CURRENT_USER, r"Software\Valve\Steam"),
        (HKEY_LOCAL_MACHINE, r"SOFTWARE\WOW6432Node\Valve\Steam"),
        (HKEY_LOCAL_MACHINE, r"SOFTWARE\Valve\Steam"),
    ] {
        let root = RegKey::predef(hive);
        if let Ok(key) = root.open_subkey(path) {
            if let Ok(val) = key.get_value::<String, _>("SteamPath") {
                let p = PathBuf::from(val.replace('/', "\\"));
                if p.join("steam.exe").exists() {
                    return Some(p);
                }
            }
        }
    }
    None
}

pub fn detect_steam() -> Option<SteamInstall> {
    #[cfg(target_os = "windows")]
    if let Some(p) = registry_steam_path() {
        return Some(SteamInstall {
            root: p,
            client_type: "native".into(),
        });
    }

    for root in candidate_steam_roots() {
        let marker = root.join("steam.sh").exists()
            || root.join("steam.exe").exists()
            || root.join("bin/steam.sh").exists()
            || root.join("ubuntu12_32/steam").exists()
            || root.join("steam").exists();
        if marker {
            let client_type = if root.components().any(|c| c.as_os_str() == ".var") {
                "flatpak"
            } else {
                "native"
            };
            return Some(SteamInstall {
                root,
                client_type: client_type.into(),
            });
        }
    }
    None
}

/// All Steam library folders (each contains its own `steamapps`).
pub fn library_folders(steam_root: &Path) -> AppResult<Vec<LibraryFolder>> {
    let mut libs = Vec::new();
    // The root library is always present.
    libs.push(scan_library(&steam_root.join("steamapps"))?);

    let vdf_path = steam_root.join("steamapps/libraryfolders.vdf");
    if vdf_path.exists() {
        let text = std::fs::read_to_string(&vdf_path)?;
        if let Ok(root) = vdf::parse(&text) {
            if let Some(folders) = root.get("libraryfolders").and_then(|v| v.as_object()) {
                for (key, val) in folders {
                    let _ = key;
                    if let Some(p) = val.get_str("path") {
                        let expanded = expand_vdf_path(p);
                        let steamapps = expanded.join("steamapps");
                        if steamapps.is_dir() && steamapps != steam_root.join("steamapps") {
                            libs.push(scan_library(&steamapps)?);
                        }
                    }
                }
            }
        }
    }
    Ok(libs)
}

fn expand_vdf_path(p: &str) -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        PathBuf::from(p.replace('/', "\\"))
    }
    #[cfg(not(target_os = "windows"))]
    {
        PathBuf::from(p)
    }
}

fn scan_library(steamapps: &Path) -> AppResult<LibraryFolder> {
    let mut apps = Vec::new();
    if steamapps.is_dir() {
        for entry in std::fs::read_dir(steamapps)? {
            let entry = entry?;
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if let Some(id_str) = name
                .strip_prefix("appmanifest_")
                .and_then(|s| s.strip_suffix(".acf"))
            {
                if let Ok(id) = id_str.parse::<u32>() {
                    apps.push(id);
                }
            }
        }
    }
    apps.sort_unstable();
    Ok(LibraryFolder {
        path: steamapps.parent().unwrap_or(steamapps).to_path_buf(),
        apps,
    })
}

/// Read an appmanifest file for the given app id inside a library's steamapps dir.
pub fn read_appmanifest(steamapps: &Path, app_id: u32) -> Option<GameInstall> {
    let path = steamapps.join(format!("appmanifest_{app_id}.acf"));
    let text = std::fs::read_to_string(path).ok()?;
    let v = vdf::parse_manifest(&text).ok()?;
    let installdir = v.get_str("installdir")?.to_string();
    let game_dir = steamapps.join("common").join(&installdir);
    Some(GameInstall {
        app_id,
        name: v.get_str("name").unwrap_or("Unknown").to_string(),
        installdir,
        game_dir,
        library_path: steamapps.parent().unwrap_or(steamapps).to_path_buf(),
        build_id: v.get_str("buildid").map(String::from),
        manifest_id: v
            .get("InstalledDepots")
            .and_then(|d| d.as_object())
            .and_then(|deps| deps.first())
            .and_then(|(_, d)| d.get_str("manifest"))
            .map(String::from),
        size_on_disk: v.get_str("SizeOnDisk").and_then(|s| s.parse::<u64>().ok()),
        last_updated: v.get_str("LastUpdated").and_then(|s| s.parse::<i64>().ok()),
    })
}

/// Find the Geometry Dash installation across all libraries.
pub fn find_geometry_dash(steam_root: &Path) -> AppResult<Option<GameInstall>> {
    for lib in library_folders(steam_root)? {
        if let Some(install) = read_appmanifest(&lib.path.join("steamapps"), GD_APP_ID) {
            if install.game_dir.is_dir() {
                return Ok(Some(install));
            }
        }
    }
    Ok(None)
}

/// Locate a running process by exe path suffix or name.
pub fn game_running(game_dir: &Path) -> bool {
    use sysinfo::System;
    let mut sys = System::new();
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
    let target = game_dir
        .canonicalize()
        .unwrap_or_else(|_| game_dir.to_path_buf());
    for proc in sys.processes().values() {
        let name = proc.name().to_string_lossy().to_lowercase();
        let exe = proc
            .exe()
            .map(|p| p.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        if name.contains("geometrydash") || name.contains("geometry dash") {
            if exe.is_empty() || exe.contains("geometrydash") || exe.contains("geometry dash") {
                return true;
            }
            if let Ok(canon) = std::path::Path::new(&*exe).canonicalize() {
                if canon.starts_with(&target) {
                    return true;
                }
            }
        }
    }
    false
}

pub fn steam_running() -> bool {
    use sysinfo::System;
    let mut sys = System::new();
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
    sys.processes().values().any(|p| {
        let n = p.name().to_string_lossy().to_lowercase();
        n == "steam" || n == "steam.exe" || n.starts_with("steamwebhelper")
    })
}

/// Launch the game through the Steam client URI, using the detected
/// Steam installation so we don't depend on desktop URI-handler registration.
pub fn launch_game(steam: &SteamInstall) -> AppResult<()> {
    let uri = format!("steam://rungameid/{GD_APP_ID}");
    launch_uri_via(&uri, steam)
}

pub fn launch_uri(uri: &str) -> AppResult<()> {
    launch_uri_via(
        uri,
        &detect_steam().unwrap_or(SteamInstall {
            root: PathBuf::new(),
            client_type: "unknown".into(),
        }),
    )
}

fn launch_uri_via(uri: &str, steam: &SteamInstall) -> AppResult<()> {
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("cmd")
            .args(["/C", "start", "", uri])
            .spawn()
            .map_err(|e| AppError::msg(format!("failed to launch Steam URI: {e}")))?;
        Ok(())
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(uri)
            .spawn()
            .map_err(|e| AppError::msg(format!("failed to launch Steam URI: {e}")))?;
        Ok(())
    }
    #[cfg(target_os = "linux")]
    {
        // Steam accepts steam:// URIs as command-line arguments. Prefer the
        // detected installation; fall back to PATH, then xdg-open.
        let mut attempts: Vec<(String, Vec<String>)> = Vec::new();
        if steam.client_type == "flatpak" {
            attempts.push((
                "flatpak".into(),
                vec!["run".into(), "com.valvesoftware.Steam".into(), uri.into()],
            ));
        } else {
            let sh = steam.root.join("steam.sh");
            if sh.is_file() {
                attempts.push((sh.display().to_string(), vec![uri.into()]));
            }
            let bin = steam.root.join("steam");
            if bin.is_file() {
                attempts.push((bin.display().to_string(), vec![uri.into()]));
            }
            attempts.push(("steam".into(), vec![uri.into()]));
        }
        attempts.push(("xdg-open".into(), vec![uri.into()]));
        let mut last_err = None;
        for (prog, args) in attempts {
            match std::process::Command::new(&prog).args(&args).spawn() {
                Ok(_) => return Ok(()),
                Err(e) => last_err = Some(format!("{prog}: {e}")),
            }
        }
        Err(AppError::msg(format!(
            "failed to launch Steam URI: {}",
            last_err.unwrap_or_default()
        )))
    }
}

/// Locate Steam's per-user config (localconfig.vdf) for Proton tool selection.
pub fn find_localconfig(steam_root: &Path) -> Option<PathBuf> {
    let candidates: Vec<PathBuf> = {
        #[cfg(target_os = "linux")]
        {
            let mut v = vec![steam_root.to_path_buf()];
            if let Some(home) = directories::BaseDirs::new().map(|b| b.home_dir().to_path_buf()) {
                v.push(home.join(".steam/steam"));
                v.push(home.join(".local/share/Steam"));
                v.push(home.join(
                    ".var/app/com.valvesoftware.Steam/.var/app/com.valvesoftware.Steam/steam",
                ));
            }
            v
        }
        #[cfg(not(target_os = "linux"))]
        {
            vec![steam_root.to_path_buf()]
        }
    };
    for root in candidates {
        if let Ok(entries) = std::fs::read_dir(root.join("userdata")) {
            for entry in entries.flatten() {
                let p = entry.path().join("config/localconfig.vdf");
                if p.exists() {
                    return Some(p);
                }
            }
        }
    }
    None
}

/// Steam user data dirs (for cloud/save paths).
pub fn userdata_dirs(steam_root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Ok(entries) = std::fs::read_dir(steam_root.join("userdata")) {
        for entry in entries.flatten() {
            if entry
                .file_name()
                .to_string_lossy()
                .chars()
                .all(|c| c.is_ascii_digit())
            {
                out.push(entry.path());
            }
        }
    }
    out
}

#[allow(dead_code)]
fn _unused(_: &VdfValue) {}
