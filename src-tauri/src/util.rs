use crate::error::{AppError, AppResult};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

pub fn app_data_dir() -> AppResult<PathBuf> {
    directories::ProjectDirs::from("com", "ReverseGeometry", "ReverseGeometry")
        .map(|p| p.data_dir().to_path_buf())
        .ok_or_else(|| AppError::msg("could not determine application data directory"))
}

pub fn app_config_dir() -> AppResult<PathBuf> {
    directories::ProjectDirs::from("com", "ReverseGeometry", "ReverseGeometry")
        .map(|p| p.config_dir().to_path_buf())
        .ok_or_else(|| AppError::msg("could not determine application config directory"))
}

pub fn backups_dir() -> AppResult<PathBuf> {
    Ok(app_data_dir()?.join("backups"))
}

pub fn diagnostics_dir() -> AppResult<PathBuf> {
    Ok(app_data_dir()?.join("diagnostics"))
}

pub fn sha256_file(path: &Path) -> AppResult<String> {
    let data = std::fs::read(path)?;
    Ok(sha256_bytes(&data))
}

pub fn sha256_bytes(data: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(data);
    format!("{:x}", h.finalize())
}

pub fn sanitize_filename(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.' {
                c
            } else {
                '_'
            }
        })
        .collect::<String>()
        .trim_matches('.')
        .chars()
        .take(120)
        .collect()
}

/// Reject paths that escape the intended root when joined.
pub fn safe_join(root: &Path, rel: &str) -> AppResult<PathBuf> {
    let rel_path = Path::new(rel);
    if rel_path.is_absolute()
        || rel_path
            .components()
            .any(|c| matches!(c, std::path::Component::ParentDir))
    {
        return Err(AppError::InvalidInput(format!(
            "unsafe path component: {rel}"
        )));
    }
    Ok(root.join(rel_path))
}

/// Write bytes to a file atomically (temp file + rename in same directory).
pub fn atomic_write(path: &Path, data: &[u8]) -> AppResult<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension(format!(
        "tmp{}",
        std::process::id()
    ));
    std::fs::write(&tmp, data)?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

pub fn atomic_copy(src: &Path, dst: &Path) -> AppResult<()> {
    let data = std::fs::read(src)?;
    atomic_write(dst, &data)
}

pub fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub fn format_rfc3339(unix_secs: i64) -> String {
    time::OffsetDateTime::from_unix_timestamp(unix_secs)
        .map(|t| {
            t.format(&time::format_description::well_known::Rfc3339)
                .unwrap_or_else(|_| unix_secs.to_string())
        })
        .unwrap_or_else(|_| unix_secs.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_known() {
        assert_eq!(
            sha256_bytes(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn sanitize_strips_bad() {
        assert_eq!(sanitize_filename("a/b\\c:d"), "a_b_c_d");
        assert_eq!(sanitize_filename("..."), "");
    }

    #[test]
    fn safe_join_rejects_traversal() {
        let root = Path::new("/tmp/x");
        assert!(safe_join(root, "../etc").is_err());
        assert!(safe_join(root, "/abs").is_err());
        assert_eq!(
            safe_join(root, "a/b.txt").unwrap(),
            Path::new("/tmp/x/a/b.txt")
        );
    }
}
