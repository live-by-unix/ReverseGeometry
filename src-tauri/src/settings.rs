//! Application settings (appearance, general, backups, updates).

use crate::error::AppResult;
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Settings {
    // appearance
    pub theme: String,          // "dark" | "light" | "system"
    pub accent: String,         // hex color
    pub sidebar_compact: bool,
    pub density: String,        // "comfortable" | "compact"
    pub animations: bool,
    pub reduced_motion: bool,
    pub startup_page: String,
    // general
    pub close_to_tray: bool,
    pub check_updates: bool,
    // backups
    pub auto_backup: bool,
    pub auto_backup_interval_hours: u32,
    pub backup_count_keep: u32,
    // steam
    pub steam_path_override: Option<String>,
    pub game_path_override: Option<String>,
    // logging
    pub log_level: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: "dark".into(),
            accent: "#7c5cff".into(),
            sidebar_compact: false,
            density: "comfortable".into(),
            animations: true,
            reduced_motion: false,
            startup_page: "home".into(),
            close_to_tray: false,
            check_updates: true,
            auto_backup: false,
            auto_backup_interval_hours: 24,
            backup_count_keep: 10,
            steam_path_override: None,
            game_path_override: None,
            log_level: "info".into(),
        }
    }
}

pub async fn load(pool: &SqlitePool) -> AppResult<Settings> {
    match crate::db::get_setting(pool, "settings").await? {
        Some(json) => Ok(serde_json::from_str(&json).unwrap_or_default()),
        None => Ok(Settings::default()),
    }
}

pub async fn save(pool: &SqlitePool, s: &Settings) -> AppResult<()> {
    crate::db::set_setting(pool, "settings", &serde_json::to_string(s)?).await
}
