use thiserror::Error;

#[derive(Error, Debug)]
pub enum GitHubError {
    #[error("HTTP error: {0}")]
    Http(#[from] reqwest::Error),

    #[error("JWT error: {0}")]
    Jwt(#[from] jsonwebtoken::errors::Error),

    #[error("Git error: {0}")]
    Git(String),

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("YAML parsing error: {0}")]
    Yaml(#[from] serde_yaml::Error),

    #[error("JSON parsing error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("Invalid webhook signature")]
    InvalidSignature,

    #[error("Unknown webhook event type: {0}")]
    UnknownEventType(String),

    #[error("Configuration error: {0}")]
    Config(String),

    #[error("Token expired or unavailable")]
    TokenExpired,

    #[error("Pattern matching error: {0}")]
    Pattern(#[from] glob::PatternError),

    #[error("Glob error: {0}")]
    GlobError(#[from] glob::GlobError),

    #[error("{0}")]
    Other(String),
}
