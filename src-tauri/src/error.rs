use serde::Serialize;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("{0}")]
    Message(String),
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("HTTP error: {0}")]
    Http(#[from] reqwest::Error),
    #[error("database error: {0}")]
    Db(#[from] sqlx::Error),
    #[error("archive error: {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error("{0} not found")]
    NotFound(String),
    #[error("operation not permitted: {0}")]
    Permission(String),
    #[error("invalid input: {0}")]
    InvalidInput(String),
    #[error("Geometry Dash is running; close it before continuing")]
    GameRunning,
    #[error("credential storage unavailable: {0}")]
    CredentialStore(String),
}

impl AppError {
    pub fn msg(s: impl Into<String>) -> Self {
        AppError::Message(s.into())
    }
}

impl Serialize for AppError {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_string())
    }
}

pub type AppResult<T> = Result<T, AppError>;

impl From<keyring::Error> for AppError {
    fn from(e: keyring::Error) -> Self {
        AppError::CredentialStore(e.to_string())
    }
}
