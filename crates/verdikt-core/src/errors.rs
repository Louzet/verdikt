use thiserror::Error;

/// Core domain errors shared across the application.
#[derive(Debug, Error)]
pub enum VerdiktError {
    // --- Authentication ---
    #[error("Invalid credentials")]
    InvalidCredentials,

    #[error("Invalid or expired token")]
    InvalidToken,

    #[error("Invalid API key")]
    InvalidApiKey,

    #[error("Account is deactivated")]
    AccountDeactivated,

    // --- Authorization ---
    #[error("Insufficient permissions")]
    Forbidden,

    // --- Resource ---
    #[error("{resource} not found")]
    NotFound { resource: &'static str },

    #[error("{field} already exists")]
    Conflict { field: &'static str },

    // --- Validation ---
    #[error("Validation error: {message}")]
    Validation { message: String },

    #[error("Invalid cron expression: {expression}")]
    InvalidCronExpression { expression: String },

    // --- Infrastructure ---
    #[error("Database error: {0}")]
    Database(#[from] sqlx::Error),

    #[error("Configuration error: {0}")]
    Config(#[from] config::ConfigError),

    #[error(transparent)]
    Unexpected(#[from] anyhow::Error),
}

/// Convenience type alias.
pub type Result<T> = std::result::Result<T, VerdiktError>;
