//! OS-native credential storage with a documented fallback.

use crate::error::{AppError, AppResult};
use std::path::PathBuf;

const SERVICE: &str = "com.reversegeometry.app";
const ACCOUNT: &str = "boomlings";

#[derive(Debug, Clone, serde::Serialize)]
pub struct CredentialStatus {
    pub backend: String,
    pub available: bool,
}

fn fallback_path() -> AppResult<PathBuf> {
    let dir = crate::util::app_config_dir()?.join("secrets");
    std::fs::create_dir_all(&dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700))?;
    }
    Ok(dir.join("boomlings.bin"))
}

fn keyring_entry() -> Result<keyring::Entry, keyring::Error> {
    keyring::Entry::new(SERVICE, ACCOUNT)
}

pub fn store_password(password: &str) -> AppResult<()> {
    // Prefer the OS keychain; fall back to a 0600 file only when the
    // keychain is unavailable (documented limitation).
    match keyring_entry() {
        Ok(entry) => match entry.set_password(password) {
            Ok(()) => return Ok(()),
            Err(e) => {
                tracing::warn!("keyring write failed ({e}); using file fallback");
            }
        },
        Err(e) => {
            tracing::warn!("keyring unavailable ({e}); using file fallback");
        }
    }
    let path = fallback_path()?;
    std::fs::write(&path, password.as_bytes())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))?;
    }
    Ok(())
}

pub fn get_password() -> AppResult<Option<String>> {
    if let Ok(entry) = keyring_entry() {
        match entry.get_password() {
            Ok(p) => return Ok(Some(p)),
            Err(keyring::Error::NoEntry) => {}
            Err(e) => {
                tracing::warn!("keyring read failed ({e}); trying file fallback");
            }
        }
    }
    let path = fallback_path()?;
    if path.exists() {
        let data = std::fs::read_to_string(&path)?;
        Ok(Some(data))
    } else {
        Ok(None)
    }
}

pub fn clear_password() -> AppResult<()> {
    if let Ok(entry) = keyring_entry() {
        let _ = entry.delete_credential();
    }
    let path = fallback_path()?;
    if path.exists() {
        std::fs::remove_file(&path)?;
    }
    Ok(())
}

pub fn status() -> CredentialStatus {
    let available = keyring_entry().and_then(|e| e.get_password()).is_ok()
        || fallback_path()
            .map(|p| p.parent().map(|d| d.exists()).unwrap_or(false))
            .unwrap_or(false);
    CredentialStatus {
        backend: if cfg!(target_os = "windows") {
            "windows-credential-manager".into()
        } else if cfg!(target_os = "macos") {
            "macos-keychain".into()
        } else {
            "secret-service-or-file-fallback".into()
        },
        available,
    }
}

#[allow(dead_code)]
fn _unused(_: AppError) {}
