use crate::error::AppResult;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use sqlx::{Row, SqlitePool};
use std::str::FromStr;

pub const SCHEMA_VERSION: i64 = 2;

const MIGRATIONS: &[&str] = &[
    r#"
CREATE TABLE IF NOT EXISTS installations (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    steam_root TEXT NOT NULL,
    library_path TEXT NOT NULL UNIQUE,
    is_default INTEGER NOT NULL DEFAULT 0,
    last_seen INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS geode_installations (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    game_dir TEXT NOT NULL UNIQUE,
    geode_version TEXT,
    gd_version TEXT,
    last_seen INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE IF NOT EXISTS mods (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    version TEXT NOT NULL,
    author TEXT,
    description TEXT,
    enabled INTEGER NOT NULL DEFAULT 1,
    install_path TEXT NOT NULL,
    index_version TEXT,
    gd_compat TEXT,
    geode_compat TEXT,
    source_url TEXT,
    sha256 TEXT,
    size_bytes INTEGER,
    updated_at INTEGER NOT NULL,
    last_checked INTEGER
);
CREATE TABLE IF NOT EXISTS mod_dependencies (
    mod_id TEXT NOT NULL,
    depends_on TEXT NOT NULL,
    PRIMARY KEY (mod_id, depends_on)
);
CREATE TABLE IF NOT EXISTS mod_settings (
    mod_id TEXT NOT NULL,
    key TEXT NOT NULL,
    value TEXT NOT NULL,
    PRIMARY KEY (mod_id, key)
);
CREATE TABLE IF NOT EXISTS backups (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    path TEXT NOT NULL UNIQUE,
    kind TEXT NOT NULL DEFAULT 'manual',
    game_version TEXT,
    file_count INTEGER NOT NULL DEFAULT 0,
    total_bytes INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS backup_files (
    backup_id INTEGER NOT NULL REFERENCES backups(id) ON DELETE CASCADE,
    rel_path TEXT NOT NULL,
    sha256 TEXT NOT NULL,
    size_bytes INTEGER NOT NULL,
    PRIMARY KEY (backup_id, rel_path)
);
CREATE TABLE IF NOT EXISTS accounts (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    provider TEXT NOT NULL,
    username TEXT,
    account_id TEXT,
    secret_ref TEXT,
    created_at INTEGER NOT NULL,
    last_login INTEGER
);
CREATE TABLE IF NOT EXISTS app_settings (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS proton_tools (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL UNIQUE,
    path TEXT NOT NULL,
    version TEXT,
    source TEXT NOT NULL,
    selected INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS operation_history (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    operation TEXT NOT NULL,
    target TEXT,
    status TEXT NOT NULL,
    detail TEXT,
    created_at INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS schema_meta (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
"#,
    // v2: store Boomlings player id alongside account id
    r#"
ALTER TABLE accounts ADD COLUMN player_id TEXT;
"#,
];

pub async fn init_pool(db_path: &std::path::Path) -> AppResult<SqlitePool> {
    if let Some(parent) = db_path.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }
    let opts = SqliteConnectOptions::from_str(&format!("sqlite:{}", db_path.display()))?
        .create_if_missing(true)
        .journal_mode(sqlx::sqlite::SqliteJournalMode::Wal);
    let pool = SqlitePoolOptions::new()
        .max_connections(5)
        .connect_with(opts)
        .await?;

    sqlx::query(
        "CREATE TABLE IF NOT EXISTS schema_meta (key TEXT PRIMARY KEY, value TEXT NOT NULL)",
    )
    .execute(&pool)
    .await?;

    let current: Option<(String,)> =
        sqlx::query_as("SELECT value FROM schema_meta WHERE key = 'version'")
            .fetch_optional(&pool)
            .await?;
    let current_version: i64 = current.and_then(|(v,)| v.parse().ok()).unwrap_or(0);

    for (i, migration) in MIGRATIONS.iter().enumerate() {
        let version = (i + 1) as i64;
        if version > current_version {
            let mut tx = pool.begin().await?;
            for stmt in migration
                .split(';')
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                sqlx::query(stmt).execute(&mut *tx).await?;
            }
            sqlx::query("INSERT OR REPLACE INTO schema_meta (key, value) VALUES ('version', ?)")
                .bind(version.to_string())
                .execute(&mut *tx)
                .await?;
            tx.commit().await?;
            tracing::info!("applied database migration {version}");
        }
    }
    Ok(pool)
}

pub async fn get_setting(pool: &SqlitePool, key: &str) -> AppResult<Option<String>> {
    let row: Option<(String,)> = sqlx::query_as("SELECT value FROM app_settings WHERE key = ?")
        .bind(key)
        .fetch_optional(pool)
        .await?;
    Ok(row.map(|r| r.0))
}

pub async fn set_setting(pool: &SqlitePool, key: &str, value: &str) -> AppResult<()> {
    sqlx::query("INSERT OR REPLACE INTO app_settings (key, value) VALUES (?, ?)")
        .bind(key)
        .bind(value)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn log_operation(
    pool: &SqlitePool,
    operation: &str,
    target: Option<&str>,
    status: &str,
    detail: Option<&str>,
) -> AppResult<()> {
    sqlx::query(
        "INSERT INTO operation_history (operation, target, status, detail, created_at) VALUES (?, ?, ?, ?, ?)",
    )
    .bind(operation)
    .bind(target)
    .bind(status)
    .bind(detail)
    .bind(crate::util::now_unix())
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn query_rows(pool: &SqlitePool, sql: &str) -> AppResult<Vec<sqlx::sqlite::SqliteRow>> {
    Ok(sqlx::query(sql).fetch_all(pool).await?)
}

#[allow(dead_code)]
pub fn row_string(row: &sqlx::sqlite::SqliteRow, idx: usize) -> Option<String> {
    row.try_get::<Option<String>, _>(idx).ok().flatten()
}
