use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use utoipa::ToSchema;
use uuid::Uuid;
use validator::Validate;

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::Type, ToSchema, PartialEq, Eq)]
#[sqlx(type_name = "text", rename_all = "lowercase")]
#[serde(rename_all = "lowercase")]
pub enum ConsentLevel {
    None,
    Anonymous,
    Patterns,
    Full,
}

impl std::fmt::Display for ConsentLevel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::None => write!(f, "none"),
            Self::Anonymous => write!(f, "anonymous"),
            Self::Patterns => write!(f, "patterns"),
            Self::Full => write!(f, "full"),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::Type, ToSchema, PartialEq, Eq)]
#[sqlx(type_name = "text", rename_all = "snake_case")]
#[serde(rename_all = "snake_case")]
pub enum DataCategory {
    ExecutionPatterns,
    FailurePatterns,
    PerformanceTrends,
    SchedulePatterns,
}

#[derive(Debug, Clone, FromRow, Serialize, Deserialize, ToSchema)]
pub struct DataConsent {
    pub id: Uuid,
    pub organization_id: Uuid,
    pub granted_by_user_id: Uuid,
    pub consent_level: String,
    pub consent_execution_patterns: bool,
    pub consent_failure_patterns: bool,
    pub consent_performance_trends: bool,
    pub consent_schedule_patterns: bool,
    pub consent_version: String,
    pub ip_address: Option<String>,
    pub user_agent: Option<String>,
    pub is_active: bool,
    pub revoked_at: Option<DateTime<Utc>>,
    pub data_deletion_requested_at: Option<DateTime<Utc>>,
    pub data_deleted_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize, Validate, ToSchema)]
pub struct UpdateConsent {
    pub consent_level: String,
    pub consent_execution_patterns: Option<bool>,
    pub consent_failure_patterns: Option<bool>,
    pub consent_performance_trends: Option<bool>,
    pub consent_schedule_patterns: Option<bool>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ConsentSummary {
    pub current_level: String,
    pub categories_shared: Vec<String>,
    pub data_points_contributed: i64,
    pub last_export_date: Option<String>,
    pub can_request_deletion: bool,
}

#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct AnonymizedDataExport {
    pub id: Uuid,
    pub organization_id: Uuid,
    pub consent_id: Uuid,
    pub data_category: String,
    pub record_count: i32,
    pub export_hash: String,
    pub exported_at: DateTime<Utc>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}
