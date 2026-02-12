use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Clone, FromRow, Serialize, Deserialize, ToSchema)]
pub struct JobMetric {
    pub id: Uuid,
    pub job_id: Uuid,
    pub recorded_at: DateTime<Utc>,
    pub duration_seconds: Option<f64>,
    pub exit_code: Option<i32>,
    pub success: Option<bool>,
    pub log_size_bytes: Option<i32>,
    pub peak_memory_mb: Option<f64>,
    pub cpu_percent: Option<f64>,
}

#[derive(Debug, Clone, FromRow, Serialize, Deserialize, ToSchema)]
pub struct JobMetricAggregate {
    pub id: Uuid,
    pub job_id: Uuid,
    pub period: String,
    pub period_start: DateTime<Utc>,
    pub total_runs: i32,
    pub successful_runs: i32,
    pub failed_runs: i32,
    pub avg_duration_seconds: Option<f64>,
    pub max_duration_seconds: Option<f64>,
    pub min_duration_seconds: Option<f64>,
    pub p95_duration_seconds: Option<f64>,
    pub avg_memory_mb: Option<f64>,
    pub success_rate: Option<f64>,
}
