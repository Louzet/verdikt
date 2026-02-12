use std::time::Duration;

use serde::{Deserialize, Serialize};
use tracing::{debug, info, warn};
use uuid::Uuid;

use crate::config::AgentConfig;

#[derive(Debug, Serialize)]
struct HeartbeatPayload {
    server_hostname: String,
    agent_version: String,
    os_info: Option<String>,
    ip_address: Option<String>,
    job_count: Option<i32>,
}

#[derive(Debug, Deserialize)]
struct HeartbeatResponse {
    server_id: Uuid,
    acknowledged: bool,
    next_heartbeat_seconds: u64,
}

pub struct HeartbeatService {
    config: AgentConfig,
    client: reqwest::Client,
}

impl HeartbeatService {
    pub fn new(config: AgentConfig) -> Self {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .build()
            .expect("Failed to create HTTP client");

        Self { config, client }
    }

    fn hostname() -> String {
        hostname::get()
            .map(|h| h.to_string_lossy().into_owned())
            .unwrap_or_else(|_| "unknown".into())
    }

    fn os_info() -> String {
        let info = sysinfo::System::new();
        format!(
            "{} {} ({})",
            sysinfo::System::name().unwrap_or_else(|| "Unknown".into()),
            sysinfo::System::os_version().unwrap_or_else(|| "".into()),
            sysinfo::System::cpu_arch(),
        )
    }

    async fn send_heartbeat(&self) -> anyhow::Result<HeartbeatResponse> {
        let url = format!("{}/api/v1/agent/heartbeat", self.config.api_url);

        let payload = HeartbeatPayload {
            server_hostname: Self::hostname(),
            agent_version: env!("CARGO_PKG_VERSION").into(),
            os_info: Some(Self::os_info()),
            ip_address: None,
            job_count: None,
        };

        let response = self
            .client
            .post(&url)
            .header("X-Api-Key", &self.config.api_key)
            .json(&payload)
            .send()
            .await?;

        if !response.status().is_success() {
            anyhow::bail!("Heartbeat failed with status: {}", response.status());
        }

        let body = response.json::<HeartbeatResponse>().await?;
        debug!(server_id = %body.server_id, "Heartbeat acknowledged");
        Ok(body)
    }

    pub async fn run(&self) -> anyhow::Result<()> {
        info!(
            hostname = %Self::hostname(),
            interval_seconds = self.config.heartbeat_interval_seconds,
            "Heartbeat service starting"
        );

        loop {
            match self.send_heartbeat().await {
                Ok(_) => debug!("Heartbeat sent"),
                Err(e) => warn!(error = %e, "Heartbeat failed"),
            }

            tokio::time::sleep(Duration::from_secs(self.config.heartbeat_interval_seconds)).await;
        }
    }
}
