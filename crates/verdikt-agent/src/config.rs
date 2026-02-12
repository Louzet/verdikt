#[derive(Debug, Clone)]
pub struct AgentConfig {
    pub api_url: String,
    pub api_key: String,
    pub heartbeat_interval_seconds: u64,
}
