pub mod achievements_data;
pub mod boomlings;
pub mod commands;
pub mod db;
pub mod error;
pub mod game;
pub mod gdsave;
pub mod geode;
pub mod mods;
pub mod proton;
pub mod saves;
pub mod security;
pub mod settings;
pub mod steam;
pub mod util;
pub mod vdf;

use commands::AppState;
use std::sync::Arc;
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .init();

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let pool = tauri::async_runtime::block_on(async {
                let dir = util::app_data_dir()?;
                std::fs::create_dir_all(&dir)?;
                db::init_pool(&dir.join("reversegeometry.db")).await
            })
            .map_err(|e| {
                tracing::error!("failed to init database: {e}");
                e
            })?;
            app.manage(Arc::new(AppState { pool: pool.clone() }));

            // Automatic save backup scheduler.
            let pool2 = pool.clone();
            tauri::async_runtime::spawn(async move {
                let mut tick = tokio::time::interval(std::time::Duration::from_secs(300));
                loop {
                    tick.tick().await;
                    if let Err(e) = maybe_auto_backup(&pool2).await {
                        tracing::warn!("auto-backup check failed: {e}");
                    }
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_status,
            commands::rescan,
            commands::get_game_info,
            commands::get_libraries,
            commands::launch_game,
            commands::list_index_mods,
            commands::get_index_mod,
            commands::list_installed_mods,
            commands::install_mod,
            commands::uninstall_mod,
            commands::set_mod_enabled,
            commands::update_mod,
            commands::check_mod_compat,
            commands::list_mod_updates,
            commands::list_save_files,
            commands::create_backup,
            commands::list_backups,
            commands::verify_backup_cmd,
            commands::restore_backup,
            commands::delete_backup,
            commands::import_backup,
            commands::export_backup,
            commands::get_achievements,
            commands::boomlings_status,
            commands::boomlings_login,
            commands::boomlings_logout,
            commands::boomlings_download_save,
            commands::boomlings_upload_save,
            commands::list_proton_tools,
            commands::select_proton_tool,
            commands::install_ge_proton,
            commands::get_settings,
            commands::save_settings,
            commands::get_operation_history,
            commands::export_diagnostics,
            commands::check_app_update,
        ])
        .run(tauri::generate_context!())
        .expect("error while running ReverseGeometry");
}

async fn maybe_auto_backup(pool: &sqlx::SqlitePool) -> crate::error::AppResult<()> {
    let s = settings::load(pool).await?;
    if !s.auto_backup {
        return Ok(());
    }
    let interval = s.auto_backup_interval_hours.max(1) as i64 * 3600;
    let last: Option<i64> =
        sqlx::query_scalar("SELECT MAX(created_at) FROM backups WHERE kind = 'auto'")
            .fetch_one(pool)
            .await?;
    let now = util::now_unix();
    let due = last
        .and_then(|t| if t == 0 { None } else { Some(t) })
        .map(|t| now - t >= interval)
        .unwrap_or(true);
    if !due {
        return Ok(());
    }
    // Resolve game + save dir, then create an 'auto' backup.
    let state = AppState { pool: pool.clone() };
    let info = commands_game_info(&state).await?;
    if info.running {
        return Ok(());
    }
    let steam_root = commands_steam_root(&state).await?;
    let dirs = game::save_dir_candidates(&steam_root, &info.install);
    let Some(save_dir) = dirs.into_iter().next() else {
        return Ok(());
    };
    let files = game::collect_save_files(&save_dir);
    if files.is_empty() {
        return Ok(());
    }
    let pairs: Vec<(std::path::PathBuf, String)> = files
        .iter()
        .map(|p| {
            (
                p.clone(),
                p.file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_string(),
            )
        })
        .collect();
    let backups_dir = util::backups_dir()?;
    tokio::fs::create_dir_all(&backups_dir).await?;
    let dest = backups_dir.join(format!("{}-auto.rgbackup", now));
    let manifest = saves::create_backup(&dest, &pairs, info.gd_version.as_deref())?;
    let total: u64 = manifest.files.iter().map(|f| f.size).sum();
    let name = format!("Auto backup {}", util::format_rfc3339(now));
    let res = sqlx::query(
        "INSERT INTO backups (name, path, kind, game_version, file_count, total_bytes, created_at) VALUES (?, ?, 'auto', ?, ?, ?, ?)",
    )
    .bind(&name)
    .bind(dest.display().to_string())
    .bind(&info.gd_version)
    .bind(manifest.files.len() as i64)
    .bind(total as i64)
    .bind(now)
    .execute(pool)
    .await?;
    let id = res.last_insert_rowid();
    for f in &manifest.files {
        sqlx::query("INSERT INTO backup_files (backup_id, rel_path, sha256, size_bytes) VALUES (?, ?, ?, ?)")
            .bind(id).bind(&f.path).bind(&f.sha256).bind(f.size as i64)
            .execute(pool).await?;
    }
    // Prune old auto backups beyond keep count.
    let keep = s.backup_count_keep.max(1) as i64;
    let stale: Vec<(i64, String)> =
        sqlx::query_as("SELECT id, path FROM backups WHERE kind = 'auto' ORDER BY created_at DESC")
            .fetch_all(pool)
            .await?;
    for (bid, path) in stale.into_iter().skip(keep as usize) {
        let _ = std::fs::remove_file(&path);
        sqlx::query("DELETE FROM backup_files WHERE backup_id = ?")
            .bind(bid)
            .execute(pool)
            .await?;
        sqlx::query("DELETE FROM backups WHERE id = ?")
            .bind(bid)
            .execute(pool)
            .await?;
    }
    Ok(())
}

// Thin wrappers around command helpers (they take State; these take &AppState).
async fn commands_game_info(state: &AppState) -> crate::error::AppResult<game::GameInfo> {
    let steam = commands_steam(state).await?;
    match steam::find_geometry_dash(&steam.root)? {
        Some(g) => game::game_info(&g, &steam.root),
        None => Err(crate::error::AppError::msg("Geometry Dash not found")),
    }
}

async fn commands_steam_root(state: &AppState) -> crate::error::AppResult<std::path::PathBuf> {
    Ok(commands_steam(state).await?.root)
}

async fn commands_steam(state: &AppState) -> crate::error::AppResult<steam::SteamInstall> {
    let s = settings::load(&state.pool).await?;
    if let Some(p) = &s.steam_path_override {
        let root = std::path::PathBuf::from(p);
        if root.is_dir() {
            return Ok(steam::SteamInstall {
                root,
                client_type: "override".into(),
            });
        }
    }
    steam::detect_steam().ok_or_else(|| crate::error::AppError::msg("Steam installation not found"))
}
