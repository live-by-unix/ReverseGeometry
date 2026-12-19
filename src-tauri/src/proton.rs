//! Proton / Steam compatibility tool management (Linux-focused, harmless
//! elsewhere).

use crate::error::{AppError, AppResult};
use crate::vdf::{self, VdfValue};
use serde::Serialize;
use std::path::{Path, PathBuf};

use crate::steam::GD_APP_ID;

#[derive(Debug, Clone, Serialize)]
pub struct ProtonTool {
    pub name: String,
    pub path: PathBuf,
    pub version: Option<String>,
    /// "valve" | "ge-proton" | "other" | "unknown"
    pub source: String,
    pub selected: bool,
}

fn compat_dirs(steam_root: &Path) -> Vec<PathBuf> {
    let mut dirs = vec![steam_root.join("compatibilitytools.d")];
    // Flatpak Steam keeps tools inside its own prefix.
    if let Some(home) = directories::BaseDirs::new().map(|b| b.home_dir().to_path_buf()) {
        dirs.push(
            home.join(".var/app/com.valvesoftware.Steam/.var/app/com.valvesoftware.Steam/steam/compatibilitytools.d"),
        );
        dirs.push(home.join(".var/app/com.valvesoftware.Steam/.var/app/com.valvesoftware.Steam/steam/steamapps/compatibilitytools.d"));
    }
    dirs
}

fn read_version(path: &Path) -> Option<String> {
    // Proton tools ship version info in compatibilitytool.vdf
    let vdf = path.join("compatibilitytool.vdf");
    if let Ok(text) = std::fs::read_to_string(&vdf) {
        if let Ok(v) = vdf::parse(&text) {
            if let Some(ver) = v
                .get("compatibilitytools")
                .and_then(|c| c.as_object())
                .and_then(|e| e.first())
                .and_then(|(_, tool)| tool.get_str("display_name"))
            {
                return Some(ver.to_string());
            }
        }
    }
    // Fall back to the directory name.
    path.file_name()
        .map(|n| n.to_string_lossy().to_string())
        .filter(|n| !n.is_empty())
}

/// Discover installed compatibility tools.
pub fn list_tools(steam_root: &Path, selected_name: Option<&str>) -> Vec<ProtonTool> {
    let mut tools = Vec::new();
    for dir in compat_dirs(steam_root) {
        if !dir.is_dir() {
            continue;
        }
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for e in entries.flatten() {
                let p = e.path();
                if !p.is_dir() {
                    continue;
                }
                let name = p
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default();
                let lower = name.to_lowercase();
                let source = if lower.contains("ge-proton") || lower.contains("glorious") {
                    "ge-proton"
                } else if lower.contains("proton") {
                    if lower.contains("experimental") {
                        "valve-experimental"
                    } else {
                        "valve"
                    }
                } else {
                    "other"
                };
                tools.push(ProtonTool {
                    name: name.clone(),
                    version: read_version(&p).or_else(|| Some(name.clone())),
                    path: p,
                    source: source.to_string(),
                    selected: selected_name.map(|s| s == name).unwrap_or(false),
                });
            }
        }
    }
    // Also detect Proton versions shipped inside steamapps/common (older
    // Steam layout stores them there).
    for lib in crate::steam::library_folders(steam_root).unwrap_or_default() {
        let common = lib.path.join("steamapps/common");
        if let Ok(entries) = std::fs::read_dir(&common) {
            for e in entries.flatten() {
                let p = e.path();
                let name = e.file_name().to_string_lossy().to_string();
                if p.is_dir() && name.to_lowercase().starts_with("proton") {
                    if tools.iter().any(|t| t.name == name) {
                        continue;
                    }
                    let source = if name.to_lowercase().contains("experimental") {
                        "valve-experimental"
                    } else {
                        "valve"
                    };
                    tools.push(ProtonTool {
                        name: name.clone(),
                        version: Some(name.clone()),
                        path: p,
                        source: source.to_string(),
                        selected: selected_name.map(|s| s == name).unwrap_or(false),
                    });
                }
            }
        }
    }
    tools.sort_by(|a, b| a.name.cmp(&b.name));
    tools
}

/// Read the currently selected compat tool for GD from localconfig.vdf.
pub fn selected_tool(steam_root: &Path) -> Option<String> {
    let cfg = crate::steam::find_localconfig(steam_root)?;
    let text = std::fs::read_to_string(cfg).ok()?;
    let v = vdf::parse(&text).ok()?;
    // Path: UserLocalConfig/Software/Valve/Steam/apps/<appid>/CompatToolMapping/0/name
    let cfg = v.get("UserLocalConfig").unwrap_or(&v);
    let apps = cfg
        .get("Software")
        .and_then(|u| u.get("Valve"))
        .and_then(|v| v.get("Steam"))
        .and_then(|s| s.get("apps").or_else(|| s.get("Apps")))?;
    let app = apps.get(&GD_APP_ID.to_string())?;
    let mapping = app.get("CompatToolMapping")?;
    mapping
        .as_object()?
        .iter()
        .filter_map(|(_, entry)| entry.get_str("name"))
        .next()
        .map(String::from)
        .or_else(|| {
            // Some builds store it directly as "compat_tool" string.
            app.get_str("compat_tool").map(String::from)
        })
}

/// Set or clear the compat tool for GD by editing localconfig.vdf.
/// `tool_name = None` restores Steam's default selection.
pub fn select_tool(steam_root: &Path, tool_name: Option<&str>) -> AppResult<()> {
    let cfg_path = crate::steam::find_localconfig(steam_root)
        .ok_or_else(|| AppError::msg("could not locate Steam localconfig.vdf"))?;
    let text = std::fs::read_to_string(&cfg_path)?;
    let mut root = vdf::parse(&text).map_err(|e| AppError::msg(format!("VDF parse: {e}")))?;

    fn ensure<'a>(v: &'a mut VdfValue, key: &str) -> &'a mut VdfValue {
        if let VdfValue::Object(entries) = v {
            if !entries.iter().any(|(k, _)| k == key) {
                entries.push((key.to_string(), VdfValue::Object(vec![])));
            }
            let idx = entries.iter().position(|(k, _)| k == key).unwrap();
            &mut entries[idx].1
        } else {
            v
        }
    }

    let root_obj = ensure(&mut root, "UserLocalConfig");
    let software = ensure(root_obj, "Software");
    let valve = ensure(software, "Valve");
    let steam = ensure(valve, "Steam");
    let apps = ensure(steam, "apps");
    let app_key = GD_APP_ID.to_string();
    let app = ensure(apps, &app_key);
    if let VdfValue::Object(entries) = app {
        entries.retain(|(k, _)| k != "CompatToolMapping" && k != "compat_tool");
        if let Some(name) = tool_name {
            entries.push((
                "CompatToolMapping".to_string(),
                VdfValue::Object(vec![(
                    "0".to_string(),
                    VdfValue::Object(vec![
                        ("name".to_string(), VdfValue::String(name.to_string())),
                        ("config".to_string(), VdfValue::String(String::new())),
                        ("priority".to_string(), VdfValue::String("250".to_string())),
                    ]),
                )]),
            ));
        }
    }

    // Backup before modifying.
    let bak = cfg_path.with_extension("vdf.rgbackup");
    let _ = std::fs::copy(&cfg_path, &bak);
    crate::util::atomic_write(&cfg_path, vdf::write(&root).as_bytes())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn fixture_steam(dir: &Path) {
        let compat = dir.join("compatibilitytools.d");
        std::fs::create_dir_all(&compat).unwrap();
        for name in ["Proton - Experimental", "GE-Proton11-1", "Proton 10.0"] {
            let d = compat.join(name);
            std::fs::create_dir_all(&d).unwrap();
            let mut f = std::fs::File::create(d.join("compatibilitytool.vdf")).unwrap();
            writeln!(
                f,
                "\"compatibilitytools\" {{ \"0\" {{ \"display_name\" \"{name}\" }} }}"
            )
            .unwrap();
        }
    }

    #[test]
    fn discovers_tools() {
        let tmp = tempfile::tempdir().unwrap();
        fixture_steam(tmp.path());
        let tools = list_tools(tmp.path(), None);
        assert_eq!(tools.len(), 3);
        assert!(tools.iter().any(|t| t.source == "ge-proton"));
        assert!(tools.iter().any(|t| t.source == "valve-experimental"));
    }

    #[test]
    fn select_and_restore_tool() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let userdata = root.join("userdata/123/config");
        std::fs::create_dir_all(&userdata).unwrap();
        let mut cfg = std::fs::File::create(userdata.join("localconfig.vdf")).unwrap();
        writeln!(
            cfg,
            "\"UserLocalConfig\" {{ \"Software\" {{ \"Valve\" {{ \"Steam\" {{ \"apps\" {{ \"322170\" {{ \"Playtime\" \"1\" }} }} }} }} }} }}"
        )
        .unwrap();

        select_tool(root, Some("GE-Proton11-1")).unwrap();
        assert_eq!(selected_tool(root).as_deref(), Some("GE-Proton11-1"));

        select_tool(root, None).unwrap();
        assert_eq!(selected_tool(root), None);
        // Other app keys must be preserved.
        let text = std::fs::read_to_string(userdata.join("localconfig.vdf")).unwrap();
        assert!(text.contains("322170"));
    }
}
