use config::{Config, Environment, File};
use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
pub struct AppConfig {
    pub app: AppSettings,
    pub database: DatabaseSettings,
    pub redis: RedisSettings,
    pub auth: AuthSettings,
    pub agent: AgentSettings,
    pub alerts: AlertSettings,
    pub metrics: MetricsSettings,
    pub data_consent: DataConsentSettings,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AppSettings {
    pub name: String,
    pub environment: AppEnvironment,
    pub host: String,
    pub port: u16,
    pub api_prefix: String,
    pub allowed_origins: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum AppEnvironment {
    Development,
    Staging,
    Production,
}

impl AppEnvironment {
    pub fn is_production(&self) -> bool {
        *self == Self::Production
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct DatabaseSettings {
    pub url: String,
    pub max_connections: u32,
    pub min_connections: u32,
    pub acquire_timeout_seconds: u64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RedisSettings {
    pub url: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AuthSettings {
    pub secret_key: String,
    pub access_token_expire_minutes: i64,
    pub refresh_token_expire_days: i64,
    pub api_key_prefix: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AgentSettings {
    pub heartbeat_interval_seconds: u64,
    pub heartbeat_timeout_seconds: u64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AlertSettings {
    pub evaluation_interval_seconds: u64,
    pub default_grace_period_seconds: i64,
    pub default_failure_tolerance: i32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct MetricsSettings {
    pub retention_days: i64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct DataConsentSettings {
    pub collection_enabled: bool,
    pub anonymization_salt: String,
}

impl AppConfig {
    /// Load configuration from files and environment variables.
    ///
    /// Priority (highest to lowest):
    /// 1. Environment variables prefixed with `VERDIKT__` (double underscore for nesting)
    /// 2. `config/{environment}.toml`
    /// 3. `config/default.toml`
    pub fn load() -> Result<Self, config::ConfigError> {
        let _ = dotenvy::dotenv();

        let environment = std::env::var("VERDIKT_ENVIRONMENT").unwrap_or_else(|_| "development".into());

        let config = Config::builder()
            .add_source(File::with_name("config/default"))
            .add_source(File::with_name(&format!("config/{environment}")).required(false))
            .add_source(
                Environment::with_prefix("VERDIKT")
                    .prefix_separator("_")
                    .separator("__"),
            )
            .build()?;

        config.try_deserialize()
    }
}
