use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::post;
use axum::{Json, Router};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::app::AppState;
use crate::extractors::ApiKeyAuth;
use verdikt_core::models::execution::Execution;
use verdikt_core::models::job::Job;
use verdikt_core::models::server::Server;

// ─── Request/Response types ──────────────────────────────────────────────────

#[derive(Debug, Deserialize)]
pub struct HeartbeatRequest {
    pub server_hostname: String,
    pub agent_version: String,
    pub os_info: Option<String>,
    pub ip_address: Option<String>,
    pub job_count: Option<i32>,
}

#[derive(Debug, Serialize)]
pub struct HeartbeatResponse {
    pub server_id: Uuid,
    pub acknowledged: bool,
    pub next_heartbeat_seconds: u64,
}

#[derive(Debug, Deserialize)]
pub struct ExecutionStartRequest {
    pub job_slug: String,
    pub started_at: DateTime<Utc>,
    pub expected_at: Option<DateTime<Utc>>,
    pub triggered_by: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct ExecutionStartResponse {
    pub execution_id: Uuid,
}

#[derive(Debug, Deserialize)]
pub struct ExecutionEndRequest {
    pub execution_id: Uuid,
    pub exit_code: i32,
    pub finished_at: DateTime<Utc>,
    pub duration_seconds: f64,
    pub stdout: Option<String>,
    pub stderr: Option<String>,
    pub log_size_bytes: Option<i32>,
    pub peak_memory_mb: Option<f64>,
    pub cpu_percent: Option<f64>,
}

#[derive(Debug, Serialize)]
pub struct ExecutionEndResponse {
    pub execution_id: Uuid,
    pub status: String,
    pub alerts_triggered: i32,
}

#[derive(Debug, Deserialize)]
pub struct DiscoveredCronJob {
    pub command: String,
    pub schedule: String,
    pub user: Option<String>,
    pub comment: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct DiscoverRequest {
    pub server_hostname: String,
    pub cron_jobs: Vec<DiscoveredCronJob>,
}

#[derive(Debug, Serialize)]
pub struct MessageResponse {
    pub message: String,
}

// ─── Handlers ────────────────────────────────────────────────────────────────

pub async fn heartbeat(
    State(state): State<AppState>,
    ApiKeyAuth(org): ApiKeyAuth,
    Json(payload): Json<HeartbeatRequest>,
) -> Result<Json<HeartbeatResponse>, (StatusCode, &'static str)> {
    // Upsert server
    let server = sqlx::query_as::<_, Server>(
        r#"INSERT INTO servers (id, organization_id, name, hostname, ip_address, os_info, agent_version, status)
           VALUES ($1, $2, $3, $4, $5, $6, $7, 'online')
           ON CONFLICT (organization_id, hostname)
           DO UPDATE SET
               status = 'online',
               agent_version = EXCLUDED.agent_version,
               os_info = EXCLUDED.os_info,
               ip_address = EXCLUDED.ip_address,
               updated_at = NOW()
           RETURNING *"#,
    )
    .bind(Uuid::new_v4())
    .bind(org.id)
    .bind(&payload.server_hostname)
    .bind(&payload.server_hostname)
    .bind(&payload.ip_address)
    .bind(&payload.os_info)
    .bind(&payload.agent_version)
    .fetch_one(&state.db)
    .await
    .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "Server upsert failed"))?;

    Ok(Json(HeartbeatResponse {
        server_id: server.id,
        acknowledged: true,
        next_heartbeat_seconds: state.config.agent.heartbeat_interval_seconds,
    }))
}

pub async fn execution_start(
    State(state): State<AppState>,
    ApiKeyAuth(org): ApiKeyAuth,
    Json(payload): Json<ExecutionStartRequest>,
) -> Result<(StatusCode, Json<ExecutionStartResponse>), (StatusCode, &'static str)> {
    let job = sqlx::query_as::<_, Job>(
        "SELECT * FROM jobs WHERE organization_id = $1 AND slug = $2",
    )
    .bind(org.id)
    .bind(&payload.job_slug)
    .fetch_optional(&state.db)
    .await
    .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "Database error"))?
    .ok_or((StatusCode::NOT_FOUND, "Job not found"))?;

    let execution_id = Uuid::new_v4();
    let triggered_by = payload.triggered_by.as_deref().unwrap_or("schedule");

    sqlx::query(
        r#"INSERT INTO executions (id, job_id, server_id, status, started_at, expected_at, triggered_by)
           VALUES ($1, $2, $3, 'running', $4, $5, $6)"#,
    )
    .bind(execution_id)
    .bind(job.id)
    .bind(job.server_id)
    .bind(payload.started_at)
    .bind(payload.expected_at)
    .bind(triggered_by)
    .execute(&state.db)
    .await
    .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "Execution creation failed"))?;

    // Update job status
    sqlx::query("UPDATE jobs SET status = 'healthy', updated_at = NOW() WHERE id = $1")
        .bind(job.id)
        .execute(&state.db)
        .await
        .ok();

    Ok((
        StatusCode::CREATED,
        Json(ExecutionStartResponse { execution_id }),
    ))
}

pub async fn execution_end(
    State(state): State<AppState>,
    ApiKeyAuth(_org): ApiKeyAuth,
    Json(payload): Json<ExecutionEndRequest>,
) -> Result<Json<ExecutionEndResponse>, (StatusCode, &'static str)> {
    let status = if payload.exit_code == 0 {
        "success"
    } else {
        "failure"
    };

    // Update execution
    sqlx::query(
        r#"UPDATE executions SET
               status = $1, exit_code = $2, finished_at = $3, duration_seconds = $4,
               stdout = $5, stderr = $6, log_size_bytes = $7,
               peak_memory_mb = $8, cpu_percent = $9, updated_at = NOW()
           WHERE id = $10"#,
    )
    .bind(status)
    .bind(payload.exit_code)
    .bind(payload.finished_at)
    .bind(payload.duration_seconds)
    .bind(&payload.stdout)
    .bind(&payload.stderr)
    .bind(payload.log_size_bytes)
    .bind(payload.peak_memory_mb)
    .bind(payload.cpu_percent)
    .bind(payload.execution_id)
    .execute(&state.db)
    .await
    .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "Execution update failed"))?;

    // Update job consecutive failures
    let execution = sqlx::query_as::<_, Execution>(
        "SELECT * FROM executions WHERE id = $1",
    )
    .bind(payload.execution_id)
    .fetch_optional(&state.db)
    .await
    .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "Database error"))?
    .ok_or((StatusCode::NOT_FOUND, "Execution not found"))?;

    let mut alerts_triggered = 0;

    if payload.exit_code == 0 {
        sqlx::query(
            "UPDATE jobs SET consecutive_failures = 0, status = 'healthy', updated_at = NOW() WHERE id = $1",
        )
        .bind(execution.job_id)
        .execute(&state.db)
        .await
        .ok();
    } else {
        let job = sqlx::query_as::<_, Job>("SELECT * FROM jobs WHERE id = $1")
            .bind(execution.job_id)
            .fetch_optional(&state.db)
            .await
            .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "Database error"))?;

        if let Some(job) = job {
            let new_failures = job.consecutive_failures + 1;
            let new_status = if new_failures >= job.failure_tolerance {
                alerts_triggered = 1;
                "failing"
            } else {
                &job.status
            };

            sqlx::query(
                "UPDATE jobs SET consecutive_failures = $1, status = $2, updated_at = NOW() WHERE id = $3",
            )
            .bind(new_failures)
            .bind(new_status)
            .bind(job.id)
            .execute(&state.db)
            .await
            .ok();
        }
    }

    Ok(Json(ExecutionEndResponse {
        execution_id: payload.execution_id,
        status: status.into(),
        alerts_triggered,
    }))
}

pub async fn discover(
    State(state): State<AppState>,
    ApiKeyAuth(org): ApiKeyAuth,
    Json(payload): Json<DiscoverRequest>,
) -> Result<Json<MessageResponse>, (StatusCode, &'static str)> {
    let server = sqlx::query_as::<_, Server>(
        "SELECT * FROM servers WHERE organization_id = $1 AND hostname = $2",
    )
    .bind(org.id)
    .bind(&payload.server_hostname)
    .fetch_optional(&state.db)
    .await
    .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "Database error"))?
    .ok_or((StatusCode::NOT_FOUND, "Server not registered"))?;

    let mut created = 0i32;
    for cron_job in &payload.cron_jobs {
        // Check if already registered
        let exists = sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS(SELECT 1 FROM jobs WHERE organization_id = $1 AND server_id = $2 AND command = $3)",
        )
        .bind(org.id)
        .bind(server.id)
        .bind(&cron_job.command)
        .fetch_one(&state.db)
        .await
        .unwrap_or(false);

        if exists {
            continue;
        }

        let slug_base = cron_job
            .command
            .split('/')
            .last()
            .unwrap_or(&cron_job.command)
            .split_whitespace()
            .next()
            .unwrap_or("job")
            .to_lowercase()
            .replace('.', "-");

        let slug = format!("{}-{}", slug_base, server.hostname);
        let name = cron_job
            .comment
            .clone()
            .unwrap_or_else(|| format!("{slug_base} ({hostname})", hostname = server.hostname));

        sqlx::query(
            r#"INSERT INTO jobs (id, organization_id, server_id, name, slug, command, schedule, timezone, job_type, run_as_user, description, status, is_active, grace_period_seconds, failure_tolerance, schedule_tolerance_seconds, alert_on_slow, consecutive_failures)
               VALUES ($1, $2, $3, $4, $5, $6, $7, 'UTC', 'cron', $8, $9, 'new', true, 300, 1, 60, true, 0)"#,
        )
        .bind(Uuid::new_v4())
        .bind(org.id)
        .bind(server.id)
        .bind(&name)
        .bind(&slug)
        .bind(&cron_job.command)
        .bind(&cron_job.schedule)
        .bind(&cron_job.user)
        .bind(&cron_job.comment)
        .execute(&state.db)
        .await
        .ok();

        created += 1;
    }

    Ok(Json(MessageResponse {
        message: format!("Discovered {created} new cron jobs"),
    }))
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/agent/heartbeat", post(heartbeat))
        .route("/agent/execution/start", post(execution_start))
        .route("/agent/execution/end", post(execution_end))
        .route("/agent/discover", post(discover))
}
