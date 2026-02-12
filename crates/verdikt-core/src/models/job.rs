use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use utoipa::ToSchema;
use uuid::Uuid;
use validator::Validate;

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::Type, ToSchema, PartialEq, Eq)]
#[sqlx(type_name = "text", rename_all = "lowercase")]
#[serde(rename_all = "lowercase")]
pub enum JobStatus {
    Healthy,
    Failing,
    Late,
    Missing,
    Paused,
    New,
}

impl std::fmt::Display for JobStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Healthy => write!(f, "healthy"),
            Self::Failing => write!(f, "failing"),
            Self::Late => write!(f, "late"),
            Self::Missing => write!(f, "missing"),
            Self::Paused => write!(f, "paused"),
            Self::New => write!(f, "new"),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::Type, ToSchema, PartialEq, Eq)]
#[sqlx(type_name = "text", rename_all = "lowercase")]
#[serde(rename_all = "lowercase")]
pub enum JobType {
    Cron,
    Interval,
    Event,
    Manual,
}

impl std::fmt::Display for JobType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Cron => write!(f, "cron"),
            Self::Interval => write!(f, "interval"),
            Self::Event => write!(f, "event"),
            Self::Manual => write!(f, "manual"),
        }
    }
}

#[derive(Debug, Clone, FromRow, Serialize, Deserialize, ToSchema)]
pub struct Job {
    pub id: Uuid,
    pub organization_id: Uuid,
    pub server_id: Option<Uuid>,
    pub name: String,
    pub slug: String,
    pub command: String,
    pub schedule: String,
    pub timezone: String,
    pub job_type: String,
    pub description: Option<String>,
    pub tags: Option<String>,
    pub working_directory: Option<String>,
    pub run_as_user: Option<String>,
    pub status: String,
    pub is_active: bool,
    pub grace_period_seconds: i32,
    pub failure_tolerance: i32,
    pub schedule_tolerance_seconds: i32,
    pub alert_on_slow: bool,
    pub slow_threshold_seconds: Option<f64>,
    pub consecutive_failures: i32,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize, Validate, ToSchema)]
pub struct CreateJob {
    #[validate(length(min = 1, max = 255))]
    pub name: String,
    #[validate(length(min = 1))]
    pub command: String,
    #[validate(length(min = 1, max = 255))]
    pub schedule: String,
    pub timezone: Option<String>,
    pub job_type: Option<String>,
    pub description: Option<String>,
    pub tags: Option<Vec<String>>,
    pub working_directory: Option<String>,
    pub run_as_user: Option<String>,
    pub server_id: Option<Uuid>,
    pub grace_period_seconds: Option<i32>,
    pub failure_tolerance: Option<i32>,
    pub schedule_tolerance_seconds: Option<i32>,
    pub alert_on_slow: Option<bool>,
    pub slow_threshold_seconds: Option<f64>,
}

#[derive(Debug, Deserialize, Validate, ToSchema)]
pub struct UpdateJob {
    #[validate(length(min = 1, max = 255))]
    pub name: Option<String>,
    pub command: Option<String>,
    pub schedule: Option<String>,
    pub timezone: Option<String>,
    pub description: Option<String>,
    pub tags: Option<Vec<String>>,
    pub is_active: Option<bool>,
    pub grace_period_seconds: Option<i32>,
    pub failure_tolerance: Option<i32>,
    pub schedule_tolerance_seconds: Option<i32>,
    pub alert_on_slow: Option<bool>,
    pub slow_threshold_seconds: Option<f64>,
}
