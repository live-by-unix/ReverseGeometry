//! Save backup management: `.rgbackup` archives with manifest + SHA-256.

use crate::error::{AppError, AppResult};
use crate::util::{self, safe_join};
use serde::{Deserialize, Serialize};
use sha2::Digest;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

pub const RGBACKUP_EXT: &str = "rgbackup";
const MAX_ARCHIVE_BYTES: u64 = 512 * 1024 * 1024; // 512 MiB
const MAX_FILE_BYTES: u64 = 256 * 1024 * 1024;
const MAX_FILES: usize = 4096;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupManifest {
    pub format: String, // "rgbackup/1"
    pub created_at: i64,
    pub app_version: String,
    pub game_version: Option<String>,
    pub os: String,
    pub files: Vec<BackupFileEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupFileEntry {
    /// Path relative to the save directory (forward slashes).
    pub path: String,
    pub size: u64,
    pub sha256: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct BackupInfo {
    pub id: i64,
    pub name: String,
    pub path: PathBuf,
    pub kind: String,
    pub game_version: Option<String>,
    pub file_count: i64,
    pub total_bytes: i64,
    pub created_at: i64,
}

pub fn validate_rel_path(rel: &str) -> AppResult<()> {
    let p = Path::new(rel);
    if p.is_absolute()
        || rel.contains('\\')
        || rel.contains('\0')
        || p.components().any(|c| {
            matches!(
                c,
                std::path::Component::ParentDir
                    | std::path::Component::RootDir
                    | std::path::Component::Prefix(_)
            )
        })
    {
        return Err(AppError::InvalidInput(format!("unsafe backup path: {rel}")));
    }
    Ok(())
}

/// Create a `.rgbackup` archive from `files` (absolute paths). `rel_of`
/// maps each file to its archive-relative path.
pub fn create_backup(
    dest: &Path,
    files: &[(PathBuf, String)],
    game_version: Option<&str>,
) -> AppResult<BackupManifest> {
    if files.len() > MAX_FILES {
        return Err(AppError::InvalidInput("too many files for backup".into()));
    }
    let mut entries = Vec::with_capacity(files.len());
    let mut zip = zip::ZipWriter::new(std::fs::File::create(dest)?);
    let opts =
        zip::write::FileOptions::default().compression_method(zip::CompressionMethod::Deflated);

    for (abs, rel) in files {
        validate_rel_path(rel)?;
        let meta = std::fs::metadata(abs)?;
        if !meta.is_file() {
            continue;
        }
        if meta.len() > MAX_FILE_BYTES {
            return Err(AppError::InvalidInput(format!(
                "file too large to back up: {}",
                abs.display()
            )));
        }
        let data = std::fs::read(abs)?;
        let sha = util::sha256_bytes(&data);
        zip.start_file(format!("files/{rel}"), opts)?;
        zip.write_all(&data)?;
        entries.push(BackupFileEntry {
            path: rel.clone(),
            size: meta.len(),
            sha256: sha,
        });
    }

    let manifest = BackupManifest {
        format: "rgbackup/1".into(),
        created_at: util::now_unix(),
        app_version: env!("CARGO_PKG_VERSION").into(),
        game_version: game_version.map(String::from),
        os: std::env::consts::OS.into(),
        files: entries,
    };
    zip.start_file("manifest.json", opts)?;
    zip.write_all(serde_json::to_string_pretty(&manifest)?.as_bytes())?;
    zip.finish()?;
    Ok(manifest)
}

/// Read and validate the manifest of an existing `.rgbackup`.
pub fn read_manifest(backup: &Path) -> AppResult<BackupManifest> {
    let f = std::fs::File::open(backup)?;
    let mut zip = zip::ZipArchive::new(f)?;
    let mut file = zip.by_name("manifest.json").map_err(|_| {
        AppError::InvalidInput("not an .rgbackup archive (missing manifest.json)".into())
    })?;
    let mut s = String::new();
    file.read_to_string(&mut s)?;
    let m: BackupManifest = serde_json::from_str(&s)?;
    if m.format != "rgbackup/1" {
        return Err(AppError::InvalidInput(format!(
            "unsupported backup format: {}",
            m.format
        )));
    }
    if m.files.len() > MAX_FILES {
        return Err(AppError::InvalidInput(
            "backup contains too many files".into(),
        ));
    }
    for e in &m.files {
        validate_rel_path(&e.path)?;
        if e.size > MAX_FILE_BYTES {
            return Err(AppError::InvalidInput(
                "backup file exceeds size limit".into(),
            ));
        }
    }
    Ok(m)
}

/// Verify all files inside the archive match the manifest checksums.
pub fn verify_backup(backup: &Path) -> AppResult<BackupManifest> {
    let manifest = read_manifest(backup)?;
    let f = std::fs::File::open(backup)?;
    let mut zip = zip::ZipArchive::new(f)?;
    let mut total = 0u64;
    for entry in &manifest.files {
        let name = format!("files/{}", entry.path);
        let mut file = zip
            .by_name(&name)
            .map_err(|_| AppError::InvalidInput(format!("backup missing file: {}", entry.path)))?;
        let mut buf = Vec::with_capacity(entry.size.min(8 * 1024 * 1024) as usize);
        let mut hasher = sha2::Sha256::new();
        let mut tmp = [0u8; 65536];
        loop {
            let n = file.read(&mut tmp)?;
            if n == 0 {
                break;
            }
            total += n as u64;
            if total > MAX_ARCHIVE_BYTES {
                return Err(AppError::InvalidInput("backup archive too large".into()));
            }
            sha2::Digest::update(&mut hasher, &tmp[..n]);
            if buf.len() < 8 * 1024 * 1024 {
                buf.extend_from_slice(&tmp[..n]);
            }
        }
        let digest = format!("{:x}", sha2::Digest::finalize(hasher));
        if digest != entry.sha256 {
            return Err(AppError::InvalidInput(format!(
                "checksum mismatch for {}",
                entry.path
            )));
        }
        let _ = buf;
    }
    Ok(manifest)
}

/// Extract a verified backup into `dest_dir` atomically-ish (per-file
/// temp + rename). Returns the list of written paths.
pub fn restore_backup(backup: &Path, dest_dir: &Path) -> AppResult<Vec<PathBuf>> {
    let manifest = verify_backup(backup)?;
    let f = std::fs::File::open(backup)?;
    let mut zip = zip::ZipArchive::new(f)?;
    let mut written = Vec::new();
    for entry in &manifest.files {
        let target = safe_join(dest_dir, &entry.path)?;
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut file = zip.by_name(&format!("files/{}", entry.path))?;
        let mut data = Vec::with_capacity(entry.size as usize);
        file.read_to_end(&mut data)?;
        let sha = util::sha256_bytes(&data);
        if sha != entry.sha256 || data.len() as u64 != entry.size {
            return Err(AppError::InvalidInput(format!(
                "checksum mismatch during restore: {}",
                entry.path
            )));
        }
        util::atomic_write(&target, &data)?;
        written.push(target);
    }
    Ok(written)
}

/// Import an `.rgbackup` file: validate then record metadata. Returns the
/// manifest for DB insertion.
pub fn import_backup(src: &Path, backups_dir: &Path) -> AppResult<(PathBuf, BackupManifest)> {
    let manifest = verify_backup(src)?;
    std::fs::create_dir_all(backups_dir)?;
    let fname = format!(
        "{}-{}.rgbackup",
        manifest.created_at,
        util::sanitize_filename(&src.file_name().unwrap_or_default().to_string_lossy())
    );
    let dest = backups_dir.join(fname);
    util::atomic_copy(src, &dest)?;
    Ok((dest, manifest))
}

/// Delete a backup file (caller confirms).
pub fn delete_backup_file(path: &Path) -> AppResult<()> {
    if path.extension().map(|e| e == RGBACKUP_EXT).unwrap_or(false) {
        std::fs::remove_file(path)?;
        Ok(())
    } else {
        Err(AppError::InvalidInput("not an .rgbackup file".into()))
    }
}
