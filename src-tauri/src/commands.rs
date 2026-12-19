//! Tauri commands exposed to the frontend.

use crate::error::{AppError, AppResult};
use crate::{
    boomlings, db, game, gdsave, geode, mods, proton, saves, security, settings, steam, util,
};
use serde::Serialize;
use sqlx::{Row, SqlitePool};
use std::path::PathBuf;
use std::sync::Arc;
use tauri::{Emitter, State};

pub struct AppState {
    pub pool: SqlitePool,
}

async fn load_settings(state: &AppState) -> AppResult<settings::Settings> {
    settings::load(&state.pool).await
}

async fn resolve_steam(state: &AppState) -> AppResult<steam::SteamInstall> {
    let s = load_settings(state).await?;
    if let Some(p) = &s.steam_path_override {
        let root = PathBuf::from(p);
        if root.is_dir() {
            return Ok(steam::SteamInstall {
                root,
                client_type: "override".into(),
            });
        }
    }
    steam::detect_steam().ok_or_else(|| AppError::msg("Steam installation not found"))
}

async fn resolve_game(state: &AppState) -> AppResult<game::GameInfo> {
    let steam = resolve_steam(state).await?;
    let s = load_settings(state).await?;
    if let Some(p) = &s.game_path_override {
        let dir = PathBuf::from(p);
        if dir.is_dir() {
            let fake = steam::GameInstall {
                app_id: steam::GD_APP_ID,
                name: "Geometry Dash".into(),
                installdir: dir
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_string(),
                game_dir: dir.clone(),
                library_path: dir.parent().unwrap_or(&dir).to_path_buf(),
                build_id: None,
                manifest_id: None,
                size_on_disk: None,
                last_updated: None,
            };
            return game::game_info(&fake, &steam.root);
        }
    }
    match steam::find_geometry_dash(&steam.root)? {
        Some(g) => game::game_info(&g, &steam.root),
        None => Err(AppError::msg("Geometry Dash installation not found")),
    }
}

// ---------- status / detection ----------

#[derive(Debug, Serialize)]
pub struct StatusReport {
    pub steam: Option<steam::SteamInstall>,
    pub steam_running: bool,
    pub game: Option<game::GameInfo>,
    pub installed_mod_count: usize,
    pub update_count: usize,
    pub backup_count: usize,
    pub proton_selected: Option<String>,
    pub app_version: String,
}

#[tauri::command]
pub async fn get_status(state: State<'_, Arc<AppState>>) -> AppResult<StatusReport> {
    let steam_inst = resolve_steam(&state).await.ok();
    let game_info = resolve_game(&state).await.ok();
    let mut installed_mod_count = 0usize;
    let mut update_count = 0usize;
    if let Some(g) = &game_info {
        if let Ok(list) = geode::list_installed_mods(&g.install.game_dir) {
            installed_mod_count = list.len();
            update_count = mods::check_updates(&list).await.len();
        }
    }
    let pool = &state.pool;
    let backup_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM backups")
        .fetch_one(pool)
        .await
        .unwrap_or(0);
    let proton_selected = steam_inst
        .as_ref()
        .and_then(|s| proton::selected_tool(&s.root));
    Ok(StatusReport {
        steam: steam_inst,
        steam_running: steam::steam_running(),
        game: game_info,
        installed_mod_count,
        update_count,
        backup_count: backup_count as usize,
        proton_selected,
        app_version: env!("CARGO_PKG_VERSION").into(),
    })
}

#[tauri::command]
pub async fn rescan(state: State<'_, Arc<AppState>>) -> AppResult<StatusReport> {
    get_status(state).await
}

#[tauri::command]
pub async fn get_game_info(state: State<'_, Arc<AppState>>) -> AppResult<game::GameInfo> {
    resolve_game(&state).await
}

#[tauri::command]
pub async fn get_libraries(
    state: State<'_, Arc<AppState>>,
) -> AppResult<Vec<steam::LibraryFolder>> {
    let steam = resolve_steam(&state).await?;
    steam::library_folders(&steam.root)
}

#[tauri::command]
pub async fn launch_game(state: State<'_, Arc<AppState>>) -> AppResult<String> {
    let info = resolve_game(&state).await?;
    if !steam::steam_running() {
        return Err(AppError::msg(
            "Steam is not running. Start Steam and try again.",
        ));
    }
    let steam = resolve_steam(&state).await?;
    steam::launch_game(&steam)?;
    db::log_operation(
        &state.pool,
        "launch_game",
        Some(&info.install.game_dir.display().to_string()),
        "ok",
        None,
    )
    .await?;
    Ok("launch requested".into())
}

/// Locate the Geode loader `saved.json` for this install. Prefers an existing
/// file; falls back to the first save dir so the file can be created on write.
async fn loader_state_path(state: &AppState, info: &game::GameInfo) -> Option<PathBuf> {
    let steam = resolve_steam(state).await.ok()?;
    let dirs = game::save_dir_candidates(&steam.root, &info.install);
    dirs.iter()
        .map(|d| geode::loader_saved_json(d))
        .find(|p| p.is_file())
        .or_else(|| dirs.first().map(|d| geode::loader_saved_json(d)))
}

// ---------- geode index ----------

#[tauri::command]
pub async fn list_index_mods(
    query: Option<String>,
    featured_only: bool,
    page: u32,
) -> AppResult<geode::IndexPage> {
    geode::list_mods(query.as_deref(), featured_only, page.max(1)).await
}

#[tauri::command]
pub async fn get_index_mod(id: String) -> AppResult<geode::GeodeMod> {
    geode::get_mod(&id).await
}

#[tauri::command]
pub async fn list_installed_mods(
    state: State<'_, Arc<AppState>>,
) -> AppResult<Vec<geode::InstalledMod>> {
    let info = resolve_game(&state).await?;
    let enabled = loader_state_path(&state, &info)
        .await
        .map(|p| geode::loader_enabled_map(&p))
        .unwrap_or_default();
    geode::list_installed_mods_with_enabled(&info.install.game_dir, &enabled)
}

#[tauri::command]
pub async fn install_mod(
    state: State<'_, Arc<AppState>>,
    app: tauri::AppHandle,
    mod_id: String,
    version: Option<String>,
) -> AppResult<geode::InstalledMod> {
    let info = resolve_game(&state).await?;
    let index_mod = geode::get_mod(&mod_id).await?;
    let versions = index_mod.versions.clone();
    let ver = match version {
        Some(v) => versions
            .iter()
            .find(|x| x.version == v || x.version == format!("v{v}"))
            .cloned()
            .ok_or_else(|| AppError::msg(format!("version {v} not found")))?,
        None => mods::select_version(
            &versions,
            info.gd_version.as_deref(),
            info.geode_version.as_deref(),
        )
        .cloned()
        .ok_or_else(|| AppError::msg("no installable version found"))?,
    };
    let loader_state = loader_state_path(&state, &info).await;
    let installed = mods::install_mod(
        &info.install,
        &index_mod,
        &ver,
        info.gd_version.as_deref(),
        info.geode_version.as_deref(),
        loader_state.as_deref(),
    )
    .await?;
    db::log_operation(
        &state.pool,
        "install_mod",
        Some(&mod_id),
        "ok",
        Some(&ver.version),
    )
    .await?;
    let _ = app.emit("mods-changed", ());
    Ok(installed)
}

#[tauri::command]
pub async fn uninstall_mod(
    state: State<'_, Arc<AppState>>,
    app: tauri::AppHandle,
    mod_id: String,
) -> AppResult<()> {
    let info = resolve_game(&state).await?;
    mods::uninstall_mod(&info.install, &mod_id).await?;
    if let Some(p) = loader_state_path(&state, &info).await {
        let _ = geode::remove_loader_mod_state(&p, &mod_id);
    }
    db::log_operation(&state.pool, "uninstall_mod", Some(&mod_id), "ok", None).await?;
    let _ = app.emit("mods-changed", ());
    Ok(())
}

#[tauri::command]
pub async fn set_mod_enabled(
    state: State<'_, Arc<AppState>>,
    app: tauri::AppHandle,
    mod_id: String,
    enabled: bool,
) -> AppResult<()> {
    let info = resolve_game(&state).await?;
    if info.running {
        return Err(AppError::GameRunning);
    }
    let path = loader_state_path(&state, &info)
        .await
        .ok_or_else(|| AppError::msg("Geode config directory not found"))?;
    // The mod must exist on disk for the toggle to mean anything.
    let exists = geode::list_installed_mods(&info.install.game_dir)?
        .iter()
        .any(|m| m.id == mod_id);
    if !exists {
        return Err(AppError::NotFound(format!("mod {mod_id}")));
    }
    geode::set_loader_enabled(&path, &mod_id, enabled)?;
    db::log_operation(
        &state.pool,
        if enabled { "enable_mod" } else { "disable_mod" },
        Some(&mod_id),
        "ok",
        None,
    )
    .await?;
    let _ = app.emit("mods-changed", ());
    Ok(())
}

#[tauri::command]
pub async fn update_mod(
    state: State<'_, Arc<AppState>>,
    app: tauri::AppHandle,
    mod_id: String,
) -> AppResult<geode::InstalledMod> {
    let info = resolve_game(&state).await?;
    let installed = geode::list_installed_mods(&info.install.game_dir)?
        .into_iter()
        .find(|m| m.id == mod_id)
        .ok_or_else(|| AppError::NotFound(format!("mod {mod_id}")))?;
    let index_mod = geode::get_mod(&mod_id).await?;
    let ver = mods::select_version(
        &index_mod.versions,
        info.gd_version.as_deref(),
        info.geode_version.as_deref(),
    )
    .cloned()
    .ok_or_else(|| AppError::msg("no installable version found"))?;
    if !mods::version_newer(&ver.version, &installed.version) {
        return Ok(installed);
    }
    let loader_state = loader_state_path(&state, &info).await;
    let new_installed = mods::install_mod(
        &info.install,
        &index_mod,
        &ver,
        info.gd_version.as_deref(),
        info.geode_version.as_deref(),
        loader_state.as_deref(),
    )
    .await?;
    db::log_operation(
        &state.pool,
        "update_mod",
        Some(&mod_id),
        "ok",
        Some(&ver.version),
    )
    .await?;
    let _ = app.emit("mods-changed", ());
    Ok(new_installed)
}

#[tauri::command]
pub async fn check_mod_compat(
    state: State<'_, Arc<AppState>>,
    mod_id: String,
) -> AppResult<mods::CompatReport> {
    let info = resolve_game(&state).await?;
    let index_mod = geode::get_mod(&mod_id).await?;
    let ver = mods::select_version(
        &index_mod.versions,
        info.gd_version.as_deref(),
        info.geode_version.as_deref(),
    )
    .cloned()
    .ok_or_else(|| AppError::msg("no installable version"))?;
    Ok(mods::check_compat(
        &ver,
        info.gd_version.as_deref(),
        info.geode_version.as_deref(),
    ))
}

#[tauri::command]
pub async fn list_mod_updates(
    state: State<'_, Arc<AppState>>,
) -> AppResult<Vec<(geode::InstalledMod, Option<geode::ModVersion>)>> {
    let info = resolve_game(&state).await?;
    let list = geode::list_installed_mods(&info.install.game_dir)?;
    Ok(mods::check_updates(&list).await)
}

// ---------- saves / backups ----------

#[tauri::command]
pub async fn list_save_files(state: State<'_, Arc<AppState>>) -> AppResult<Vec<PathBuf>> {
    let info = resolve_game(&state).await?;
    let dirs = game::save_dir_candidates(&resolve_steam(&state).await?.root, &info.install);
    let mut files = Vec::new();
    for d in dirs {
        files.extend(game::collect_save_files(&d));
    }
    Ok(files)
}

#[tauri::command]
pub async fn create_backup(
    state: State<'_, Arc<AppState>>,
    name: Option<String>,
) -> AppResult<saves::BackupInfo> {
    let info = resolve_game(&state).await?;
    let steam = resolve_steam(&state).await?;
    let dirs = game::save_dir_candidates(&steam.root, &info.install);
    let save_dir = dirs
        .into_iter()
        .next()
        .ok_or_else(|| AppError::msg("no save directory found"))?;
    let files = game::collect_save_files(&save_dir);
    if files.is_empty() {
        return Err(AppError::msg("no save files found to back up"));
    }
    if info.running {
        return Err(AppError::GameRunning);
    }
    let pairs: Vec<(PathBuf, String)> = files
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
    let fname = format!(
        "{}-{}.rgbackup",
        util::now_unix(),
        util::sanitize_filename(name.as_deref().unwrap_or("backup"))
    );
    let dest = backups_dir.join(fname);
    let manifest = saves::create_backup(&dest, &pairs, info.gd_version.as_deref())?;

    let total: u64 = manifest.files.iter().map(|f| f.size).sum();
    let display_name =
        name.unwrap_or_else(|| format!("Backup {}", util::format_rfc3339(manifest.created_at)));
    let res = sqlx::query(
        "INSERT INTO backups (name, path, kind, game_version, file_count, total_bytes, created_at) VALUES (?, ?, 'manual', ?, ?, ?, ?)",
    )
    .bind(display_name.as_str())
    .bind(dest.display().to_string())
    .bind(&info.gd_version)
    .bind(manifest.files.len() as i64)
    .bind(total as i64)
    .bind(manifest.created_at)
    .execute(&state.pool)
    .await?;
    let id = res.last_insert_rowid();
    for f in &manifest.files {
        sqlx::query("INSERT INTO backup_files (backup_id, rel_path, sha256, size_bytes) VALUES (?, ?, ?, ?)")
            .bind(id)
            .bind(&f.path)
            .bind(&f.sha256)
            .bind(f.size as i64)
            .execute(&state.pool)
            .await?;
    }
    db::log_operation(
        &state.pool,
        "create_backup",
        Some(&dest.display().to_string()),
        "ok",
        None,
    )
    .await?;
    Ok(saves::BackupInfo {
        id,
        name: display_name,
        path: dest,
        kind: "manual".into(),
        game_version: info.gd_version,
        file_count: manifest.files.len() as i64,
        total_bytes: total as i64,
        created_at: manifest.created_at,
    })
}

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct BackupRow {
    pub id: i64,
    pub name: String,
    pub path: String,
    pub kind: String,
    pub game_version: Option<String>,
    pub file_count: i64,
    pub total_bytes: i64,
    pub created_at: i64,
}

#[tauri::command]
pub async fn list_backups(state: State<'_, Arc<AppState>>) -> AppResult<Vec<BackupRow>> {
    let rows: Vec<BackupRow> = sqlx::query_as(
        "SELECT id, name, path, kind, game_version, file_count, total_bytes, created_at FROM backups ORDER BY created_at DESC",
    )
    .fetch_all(&state.pool)
    .await?;
    Ok(rows)
}

#[tauri::command]
pub async fn verify_backup_cmd(
    state: State<'_, Arc<AppState>>,
    id: i64,
) -> AppResult<saves::BackupManifest> {
    let row: Option<(String,)> = sqlx::query_as("SELECT path FROM backups WHERE id = ?")
        .bind(id)
        .fetch_optional(&state.pool)
        .await?;
    let (path,) = row.ok_or_else(|| AppError::NotFound("backup".into()))?;
    saves::verify_backup(&PathBuf::from(path))
}

#[tauri::command]
pub async fn restore_backup(
    state: State<'_, Arc<AppState>>,
    id: i64,
    confirm: bool,
) -> AppResult<Vec<PathBuf>> {
    if !confirm {
        return Err(AppError::InvalidInput(
            "restore requires explicit confirmation".into(),
        ));
    }
    let info = resolve_game(&state).await?;
    if info.running {
        return Err(AppError::GameRunning);
    }
    let row: Option<(String,)> = sqlx::query_as("SELECT path FROM backups WHERE id = ?")
        .bind(id)
        .fetch_optional(&state.pool)
        .await?;
    let (path,) = row.ok_or_else(|| AppError::NotFound("backup".into()))?;
    let backup_path = PathBuf::from(path);
    let manifest = saves::verify_backup(&backup_path)?;

    let steam = resolve_steam(&state).await?;
    let dirs = game::save_dir_candidates(&steam.root, &info.install);
    let save_dir = dirs
        .into_iter()
        .next()
        .ok_or_else(|| AppError::msg("no save directory found"))?;

    // Safety: snapshot current saves into a pre-restore backup first.
    let files = game::collect_save_files(&save_dir);
    if !files.is_empty() {
        let pairs: Vec<(PathBuf, String)> = files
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
        let dest = backups_dir.join(format!("{}-pre-restore.rgbackup", util::now_unix()));
        let _ = saves::create_backup(&dest, &pairs, info.gd_version.as_deref())?;
    }

    let written = saves::restore_backup(&backup_path, &save_dir)?;
    db::log_operation(
        &state.pool,
        "restore_backup",
        Some(&backup_path.display().to_string()),
        "ok",
        Some(&format!("{} files", written.len())),
    )
    .await?;
    let _ = manifest;
    Ok(written)
}

#[tauri::command]
pub async fn delete_backup(
    state: State<'_, Arc<AppState>>,
    id: i64,
    confirm: bool,
) -> AppResult<()> {
    if !confirm {
        return Err(AppError::InvalidInput(
            "delete requires explicit confirmation".into(),
        ));
    }
    let row: Option<(String,)> = sqlx::query_as("SELECT path FROM backups WHERE id = ?")
        .bind(id)
        .fetch_optional(&state.pool)
        .await?;
    let (path,) = row.ok_or_else(|| AppError::NotFound("backup".into()))?;
    saves::delete_backup_file(&PathBuf::from(&path))?;
    sqlx::query("DELETE FROM backup_files WHERE backup_id = ?")
        .bind(id)
        .execute(&state.pool)
        .await?;
    sqlx::query("DELETE FROM backups WHERE id = ?")
        .bind(id)
        .execute(&state.pool)
        .await?;
    Ok(())
}

#[tauri::command]
pub async fn import_backup(state: State<'_, Arc<AppState>>, path: String) -> AppResult<BackupRow> {
    let src = PathBuf::from(&path);
    if !src.is_file() {
        return Err(AppError::NotFound(format!("file {path}")));
    }
    let (dest, manifest) = saves::import_backup(&src, &util::backups_dir()?)?;
    let name = dest
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();
    let total: u64 = manifest.files.iter().map(|f| f.size).sum();
    let res = sqlx::query(
        "INSERT INTO backups (name, path, kind, game_version, file_count, total_bytes, created_at) VALUES (?, ?, 'imported', ?, ?, ?, ?)",
    )
    .bind(&name)
    .bind(dest.display().to_string())
    .bind(&manifest.game_version)
    .bind(manifest.files.len() as i64)
    .bind(total as i64)
    .bind(manifest.created_at)
    .execute(&state.pool)
    .await?;
    let id = res.last_insert_rowid();
    for f in &manifest.files {
        sqlx::query("INSERT INTO backup_files (backup_id, rel_path, sha256, size_bytes) VALUES (?, ?, ?, ?)")
            .bind(id).bind(&f.path).bind(&f.sha256).bind(f.size as i64)
            .execute(&state.pool).await?;
    }
    Ok(BackupRow {
        id,
        name,
        path: dest.display().to_string(),
        kind: "imported".into(),
        game_version: manifest.game_version,
        file_count: manifest.files.len() as i64,
        total_bytes: total as i64,
        created_at: manifest.created_at,
    })
}

#[tauri::command]
pub async fn export_backup(
    state: State<'_, Arc<AppState>>,
    id: i64,
    dest_path: String,
) -> AppResult<String> {
    let row: Option<(String,)> = sqlx::query_as("SELECT path FROM backups WHERE id = ?")
        .bind(id)
        .fetch_optional(&state.pool)
        .await?;
    let (path,) = row.ok_or_else(|| AppError::NotFound("backup".into()))?;
    let src = PathBuf::from(path);
    saves::verify_backup(&src)?;
    let dest = PathBuf::from(dest_path);
    util::atomic_copy(&src, &dest)?;
    Ok(dest.display().to_string())
}

// ---------- achievements ----------

#[tauri::command]
pub async fn get_achievements(
    state: State<'_, Arc<AppState>>,
) -> AppResult<Option<gdsave::GameSaveInfo>> {
    let info = resolve_game(&state).await?;
    let steam = resolve_steam(&state).await?;
    let dirs = game::save_dir_candidates(&steam.root, &info.install);
    for d in dirs {
        let p = d.join("CCGameManager.dat");
        if p.is_file() {
            match gdsave::parse_game_manager(&p) {
                Ok(info) => return Ok(Some(info)),
                Err(e) => {
                    tracing::warn!("failed to parse save: {e}");
                    return Err(e);
                }
            }
        }
    }
    Ok(None)
}

// ---------- boomlings ----------

#[derive(Debug, Serialize)]
pub struct BoomlingsStatus {
    pub logged_in: bool,
    pub username: Option<String>,
    pub account_id: Option<i64>,
    pub player_id: Option<i64>,
    pub credential_backend: String,
}

#[tauri::command]
pub async fn boomlings_status(state: State<'_, Arc<AppState>>) -> AppResult<BoomlingsStatus> {
    let row: Option<(Option<String>, Option<String>, Option<i64>)> = sqlx::query_as(
        "SELECT username, account_id, player_id FROM accounts WHERE provider = 'boomlings' ORDER BY id DESC LIMIT 1",
    )
    .fetch_optional(&state.pool)
    .await?;
    let has_pw = security::get_password()?.is_some();
    Ok(match row {
        Some((username, acc, player)) => BoomlingsStatus {
            logged_in: has_pw,
            username,
            account_id: acc.and_then(|s| s.parse().ok()),
            player_id: player,
            credential_backend: security::status().backend,
        },
        None => BoomlingsStatus {
            logged_in: false,
            username: None,
            account_id: None,
            player_id: None,
            credential_backend: security::status().backend,
        },
    })
}

#[tauri::command]
pub async fn boomlings_login(
    state: State<'_, Arc<AppState>>,
    username: String,
    password: String,
) -> AppResult<BoomlingsStatus> {
    let (account_id, player_id) = boomlings::login(&username, &password).await?;
    security::store_password(&password)?;
    sqlx::query("DELETE FROM accounts WHERE provider = 'boomlings'")
        .execute(&state.pool)
        .await?;
    sqlx::query(
        "INSERT INTO accounts (provider, username, account_id, player_id, secret_ref, created_at, last_login) VALUES ('boomlings', ?, ?, ?, 'keyring', ?, ?)",
    )
    .bind(&username)
    .bind(account_id.to_string())
    .bind(player_id)
    .bind(util::now_unix())
    .bind(util::now_unix())
    .execute(&state.pool)
    .await?;
    db::log_operation(&state.pool, "boomlings_login", Some(&username), "ok", None).await?;
    boomlings_status(state).await
}

#[tauri::command]
pub async fn boomlings_logout(state: State<'_, Arc<AppState>>) -> AppResult<()> {
    security::clear_password()?;
    sqlx::query("DELETE FROM accounts WHERE provider = 'boomlings'")
        .execute(&state.pool)
        .await?;
    Ok(())
}

async fn boomlings_creds(state: &AppState) -> AppResult<(i64, i64, String, String)> {
    let row: Option<(Option<String>, Option<String>, Option<i64>)> = sqlx::query_as(
        "SELECT username, account_id, player_id FROM accounts WHERE provider = 'boomlings' ORDER BY id DESC LIMIT 1",
    )
    .fetch_optional(&state.pool)
    .await?;
    let (username, acc, player) = row.ok_or_else(|| AppError::msg("not logged in"))?;
    let password =
        security::get_password()?.ok_or_else(|| AppError::msg("credentials not stored"))?;
    Ok((
        acc.and_then(|s| s.parse().ok()).unwrap_or(0),
        player.unwrap_or(0),
        username.unwrap_or_default(),
        password,
    ))
}

#[tauri::command]
pub async fn boomlings_download_save(
    state: State<'_, Arc<AppState>>,
) -> AppResult<boomlings::SyncResult> {
    let info = resolve_game(&state).await?;
    if info.running {
        return Err(AppError::GameRunning);
    }
    let (account_id, _player, _user, password) = boomlings_creds(&state).await?;
    let (gm, ll, meta) = boomlings::download_save(account_id, 0, &password).await?;
    let steam = resolve_steam(&state).await?;
    let dirs = game::save_dir_candidates(&steam.root, &info.install);
    let save_dir = dirs
        .into_iter()
        .next()
        .ok_or_else(|| AppError::msg("no save directory found"))?;
    // Write to temp files first, then atomically replace.
    let gm_tmp = save_dir.join(".rg-CCGameManager.dat.tmp");
    let ll_tmp = save_dir.join(".rg-CCLocalLevels.dat.tmp");
    tokio::fs::write(&gm_tmp, &gm).await?;
    tokio::fs::write(&ll_tmp, &ll).await?;
    tokio::fs::rename(&gm_tmp, save_dir.join("CCGameManager.dat")).await?;
    tokio::fs::rename(&ll_tmp, save_dir.join("CCLocalLevels.dat")).await?;
    db::log_operation(
        &state.pool,
        "boomlings_download_save",
        None,
        "ok",
        Some(&meta),
    )
    .await?;
    Ok(boomlings::SyncResult {
        downloaded: true,
        game_version: None,
        binary_version: None,
        message: format!("save downloaded ({meta})"),
    })
}

#[tauri::command]
pub async fn boomlings_upload_save(state: State<'_, Arc<AppState>>) -> AppResult<String> {
    let info = resolve_game(&state).await?;
    if info.running {
        return Err(AppError::GameRunning);
    }
    let (account_id, _player, _user, password) = boomlings_creds(&state).await?;
    let steam = resolve_steam(&state).await?;
    let dirs = game::save_dir_candidates(&steam.root, &info.install);
    let save_dir = dirs
        .into_iter()
        .next()
        .ok_or_else(|| AppError::msg("no save directory found"))?;
    let gm = tokio::fs::read(save_dir.join("CCGameManager.dat")).await?;
    let ll = tokio::fs::read(save_dir.join("CCLocalLevels.dat")).await?;
    let msg = boomlings::upload_save(account_id, &password, &gm, &ll).await?;
    db::log_operation(&state.pool, "boomlings_upload_save", None, "ok", None).await?;
    Ok(msg)
}

// ---------- proton ----------

#[tauri::command]
pub async fn list_proton_tools(
    state: State<'_, Arc<AppState>>,
) -> AppResult<Vec<proton::ProtonTool>> {
    let steam = resolve_steam(&state).await?;
    let selected = proton::selected_tool(&steam.root);
    Ok(proton::list_tools(&steam.root, selected.as_deref()))
}

#[tauri::command]
pub async fn select_proton_tool(
    state: State<'_, Arc<AppState>>,
    tool_name: Option<String>,
) -> AppResult<()> {
    let steam = resolve_steam(&state).await?;
    proton::select_tool(&steam.root, tool_name.as_deref())?;
    db::log_operation(
        &state.pool,
        "select_proton",
        tool_name.as_deref(),
        "ok",
        None,
    )
    .await?;
    Ok(())
}

/// Install the latest GE-Proton release from GitHub into
/// compatibilitytools.d. Emits `proton-progress` events.
#[tauri::command]
pub async fn install_ge_proton(
    state: State<'_, Arc<AppState>>,
    app: tauri::AppHandle,
) -> AppResult<String> {
    let steam = resolve_steam(&state).await?;
    let client = reqwest::Client::builder()
        .user_agent("ReverseGeometry/1.0")
        .build()?;
    let _ = app.emit(
        "proton-progress",
        serde_json::json!({"stage":"fetching-release"}),
    );
    let rel: serde_json::Value = client
        .get("https://api.github.com/repos/GloriousEggroll/proton-ge-custom/releases/latest")
        .send()
        .await?
        .json()
        .await?;
    let tag = rel["tag_name"].as_str().unwrap_or_default().to_string();
    let asset = rel["assets"]
        .as_array()
        .and_then(|a| {
            a.iter().find(|x| {
                x["name"]
                    .as_str()
                    .map(|n| n.ends_with(".tar.gz") && n.contains("GE-Proton"))
                    .unwrap_or(false)
            })
        })
        .cloned()
        .ok_or_else(|| AppError::msg("no GE-Proton tarball in latest release"))?;
    let url = asset["browser_download_url"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    let name = asset["name"].as_str().unwrap_or("GE-Proton").to_string();

    let tmp = std::env::temp_dir().join(format!("rg-geproton-{}.tar.gz", util::now_unix()));
    {
        let resp = client.get(&url).send().await?;
        let mut file = tokio::fs::File::create(&tmp).await?;
        use tokio::io::AsyncWriteExt;
        let mut stream = resp.bytes_stream();
        while let Some(chunk) = futures_util::StreamExt::next(&mut stream).await {
            let chunk = chunk?;
            file.write_all(&chunk).await?;
        }
    }
    let _ = app.emit("proton-progress", serde_json::json!({"stage":"extracting"}));

    // compatibilitytools.d lives in the steam root.
    let compat = steam.root.join("compatibilitytools.d");
    tokio::fs::create_dir_all(&compat).await?;
    let staging = compat.join(format!(".rg-staging-{}", util::now_unix()));
    tokio::fs::create_dir_all(&staging).await?;
    let status = tokio::process::Command::new("tar")
        .args(["-xzf"])
        .arg(&tmp)
        .arg("-C")
        .arg(&staging)
        .status()
        .await?;
    let _ = tokio::fs::remove_file(&tmp).await;
    if !status.success() {
        let _ = tokio::fs::remove_dir_all(&staging).await;
        return Err(AppError::msg("failed to extract GE-Proton archive"));
    }
    // tarball extracts to a single top dir; move it into place.
    let mut entries = tokio::fs::read_dir(&staging).await?;
    let inner = entries
        .next_entry()
        .await?
        .ok_or_else(|| AppError::msg("empty archive"))?
        .path();
    let tool_name = inner
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();
    let dest = compat.join(&tool_name);
    if dest.exists() {
        let _ = tokio::fs::remove_dir_all(&dest).await;
    }
    tokio::fs::rename(&inner, &dest).await?;
    let _ = tokio::fs::remove_dir_all(&staging).await;
    db::log_operation(
        &state.pool,
        "install_ge_proton",
        Some(&tag),
        "ok",
        Some(&name),
    )
    .await?;
    let _ = app.emit("proton-progress", serde_json::json!({"stage":"done"}));
    Ok(tool_name)
}

// ---------- settings ----------

#[tauri::command]
pub async fn get_settings(state: State<'_, Arc<AppState>>) -> AppResult<settings::Settings> {
    settings::load(&state.pool).await
}

#[tauri::command]
pub async fn save_settings(
    state: State<'_, Arc<AppState>>,
    settings: settings::Settings,
) -> AppResult<()> {
    settings::save(&state.pool, &settings).await
}

// ---------- misc ----------

#[tauri::command]
pub async fn get_operation_history(
    state: State<'_, Arc<AppState>>,
    limit: i64,
) -> AppResult<Vec<serde_json::Value>> {
    let rows = sqlx::query(
        "SELECT operation, target, status, detail, created_at FROM operation_history ORDER BY id DESC LIMIT ?",
    )
    .bind(limit.clamp(1, 500))
    .fetch_all(&state.pool)
    .await?;
    Ok(rows
        .iter()
        .map(|r| {
            serde_json::json!({
                "operation": r.get::<String, _>("operation"),
                "target": r.get::<Option<String>, _>("target"),
                "status": r.get::<String, _>("status"),
                "detail": r.get::<Option<String>, _>("detail"),
                "created_at": r.get::<i64, _>("created_at"),
            })
        })
        .collect())
}

#[tauri::command]
pub async fn export_diagnostics(state: State<'_, Arc<AppState>>) -> AppResult<String> {
    let dir = util::diagnostics_dir()?;
    tokio::fs::create_dir_all(&dir).await?;
    let path = dir.join(format!("diagnostics-{}.json", util::now_unix()));
    let status = get_status(state.clone()).await.ok();
    let settings = settings::load(&state.pool).await.ok();
    // Never include credentials or tokens.
    let payload = serde_json::json!({
        "app_version": env!("CARGO_PKG_VERSION"),
        "os": std::env::consts::OS,
        "arch": std::env::consts::ARCH,
        "generated_at": util::now_unix(),
        "status": status,
        "settings": settings,
    });
    tokio::fs::write(&path, serde_json::to_string_pretty(&payload)?).await?;
    Ok(path.display().to_string())
}

#[tauri::command]
pub async fn check_app_update() -> AppResult<serde_json::Value> {
    let client = reqwest::Client::builder()
        .user_agent("ReverseGeometry/1.0")
        .build()?;
    let rel: serde_json::Value = client
        .get("https://api.github.com/repos/live-by-unix/ReverseGeometry/releases/latest")
        .send()
        .await?
        .json()
        .await?;
    Ok(serde_json::json!({
        "tag": rel["tag_name"],
        "name": rel["name"],
        "body": rel["body"],
        "html_url": rel["html_url"],
        "published_at": rel["published_at"],
    }))
}
