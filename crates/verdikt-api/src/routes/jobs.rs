use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::routing::{delete, get, patch, post};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use validator::Validate;

use crate::app::AppState;
use crate::extractors::{AuthUser, get_user_org};
use verdikt_core::models::job::{CreateJob, Job, UpdateJob};

#[derive(Debug, Deserialize)]
pub struct ListParams {
    pub page: Option<i64>,
    pub per_page: Option<i64>,
}

#[derive(Serialize)]
pub struct MessageResponse {
    pub message: String,
    pub success: bool,
}

fn slugify(name: &str) -> String {
    name.to_lowercase()
        .replace(' ', "-")
        .replace('_', "-")
        .chars()
        .filter(|c| c.is_alphanumeric() || *c == '-')
        .collect()
}

pub async fn list_jobs(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Query(params): Query<ListParams>,
) -> Result<Json<Vec<Job>>, (StatusCode, &'static str)> {
    let org = get_user_org(user.id, &state.db)
        .await
        .map_err(|_| (StatusCode::NOT_FOUND, "Organization not found"))?;

    let page = params.page.unwrap_or(1).max(1);
    let per_page = params.per_page.unwrap_or(25).clamp(1, 100);
    let offset = (page - 1) * per_page;

    let jobs = sqlx::query_as::<_, Job>(
        r#"SELECT * FROM jobs
           WHERE organization_id = $1
           ORDER BY created_at DESC
           LIMIT $2 OFFSET $3"#,
    )
    .bind(org.id)
    .bind(per_page)
    .bind(offset)
    .fetch_all(&state.db)
    .await
    .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "Database error"))?;

    Ok(Json(jobs))
}

pub async fn create_job(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Json(payload): Json<CreateJob>,
) -> Result<(StatusCode, Json<Job>), (StatusCode, &'static str)> {
    payload
        .validate()
        .map_err(|_| (StatusCode::BAD_REQUEST, "Validation failed"))?;

    let org = get_user_org(user.id, &state.db)
        .await
        .map_err(|_| (StatusCode::NOT_FOUND, "Organization not found"))?;

    let id = Uuid::new_v4();
    let slug = slugify(&payload.name);
    let timezone = payload.timezone.as_deref().unwrap_or("UTC");
    let job_type = payload.job_type.as_deref().unwrap_or("cron");
    let tags = payload.tags.as_ref().map(|t| t.join(","));

    let job = sqlx::query_as::<_, Job>(
        r#"INSERT INTO jobs (
               id, organization_id, server_id, name, slug, command, schedule,
               timezone, job_type, description, tags, working_directory, run_as_user,
               status, is_active,
               grace_period_seconds, failure_tolerance, schedule_tolerance_seconds,
               alert_on_slow, slow_threshold_seconds, consecutive_failures
           ) VALUES (
               $1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13,
               'new', true,
               $14, $15, $16, $17, $18, 0
           ) RETURNING *"#,
    )
    .bind(id)
    .bind(org.id)
    .bind(payload.server_id)
    .bind(&payload.name)
    .bind(&slug)
    .bind(&payload.command)
    .bind(&payload.schedule)
    .bind(timezone)
    .bind(job_type)
    .bind(&payload.description)
    .bind(&tags)
    .bind(&payload.working_directory)
    .bind(&payload.run_as_user)
    .bind(payload.grace_period_seconds.unwrap_or(300))
    .bind(payload.failure_tolerance.unwrap_or(1))
    .bind(payload.schedule_tolerance_seconds.unwrap_or(60))
    .bind(payload.alert_on_slow.unwrap_or(true))
    .bind(payload.slow_threshold_seconds)
    .fetch_one(&state.db)
    .await
    .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "Job creation failed"))?;

    Ok((StatusCode::CREATED, Json(job)))
}

pub async fn get_job(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(job_id): Path<Uuid>,
) -> Result<Json<Job>, (StatusCode, &'static str)> {
    let org = get_user_org(user.id, &state.db)
        .await
        .map_err(|_| (StatusCode::NOT_FOUND, "Organization not found"))?;

    let job = sqlx::query_as::<_, Job>(
        "SELECT * FROM jobs WHERE id = $1 AND organization_id = $2",
    )
    .bind(job_id)
    .bind(org.id)
    .fetch_optional(&state.db)
    .await
    .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "Database error"))?
    .ok_or((StatusCode::NOT_FOUND, "Job not found"))?;

    Ok(Json(job))
}

pub async fn update_job(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(job_id): Path<Uuid>,
    Json(payload): Json<UpdateJob>,
) -> Result<Json<Job>, (StatusCode, &'static str)> {
    payload
        .validate()
        .map_err(|_| (StatusCode::BAD_REQUEST, "Validation failed"))?;

    let org = get_user_org(user.id, &state.db)
        .await
        .map_err(|_| (StatusCode::NOT_FOUND, "Organization not found"))?;

    // Fetch existing job
    let existing = sqlx::query_as::<_, Job>(
        "SELECT * FROM jobs WHERE id = $1 AND organization_id = $2",
    )
    .bind(job_id)
    .bind(org.id)
    .fetch_optional(&state.db)
    .await
    .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "Database error"))?
    .ok_or((StatusCode::NOT_FOUND, "Job not found"))?;

    let name = payload.name.as_deref().unwrap_or(&existing.name);
    let command = payload.command.as_deref().unwrap_or(&existing.command);
    let schedule = payload.schedule.as_deref().unwrap_or(&existing.schedule);
    let timezone = payload.timezone.as_deref().unwrap_or(&existing.timezone);
    let description = payload.description.as_deref().or(existing.description.as_deref());
    let tags = payload
        .tags
        .as_ref()
        .map(|t| t.join(","))
        .or(existing.tags.clone());
    let is_active = payload.is_active.unwrap_or(existing.is_active);
    let grace = payload.grace_period_seconds.unwrap_or(existing.grace_period_seconds);
    let failure_tol = payload.failure_tolerance.unwrap_or(existing.failure_tolerance);
    let schedule_tol = payload.schedule_tolerance_seconds.unwrap_or(existing.schedule_tolerance_seconds);
    let alert_slow = payload.alert_on_slow.unwrap_or(existing.alert_on_slow);
    let slow_thresh = payload.slow_threshold_seconds.or(existing.slow_threshold_seconds);

    let job = sqlx::query_as::<_, Job>(
        r#"UPDATE jobs SET
               name = $1, command = $2, schedule = $3, timezone = $4,
               description = $5, tags = $6, is_active = $7,
               grace_period_seconds = $8, failure_tolerance = $9,
               schedule_tolerance_seconds = $10, alert_on_slow = $11,
               slow_threshold_seconds = $12, updated_at = NOW()
           WHERE id = $13 AND organization_id = $14
           RETURNING *"#,
    )
    .bind(name)
    .bind(command)
    .bind(schedule)
    .bind(timezone)
    .bind(description)
    .bind(&tags)
    .bind(is_active)
    .bind(grace)
    .bind(failure_tol)
    .bind(schedule_tol)
    .bind(alert_slow)
    .bind(slow_thresh)
    .bind(job_id)
    .bind(org.id)
    .fetch_one(&state.db)
    .await
    .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "Update failed"))?;

    Ok(Json(job))
}

pub async fn delete_job(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(job_id): Path<Uuid>,
) -> Result<Json<MessageResponse>, (StatusCode, &'static str)> {
    let org = get_user_org(user.id, &state.db)
        .await
        .map_err(|_| (StatusCode::NOT_FOUND, "Organization not found"))?;

    let result = sqlx::query("DELETE FROM jobs WHERE id = $1 AND organization_id = $2")
        .bind(job_id)
        .bind(org.id)
        .execute(&state.db)
        .await
        .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "Database error"))?;

    if result.rows_affected() == 0 {
        return Err((StatusCode::NOT_FOUND, "Job not found"));
    }

    Ok(Json(MessageResponse {
        message: "Job deleted".into(),
        success: true,
    }))
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/jobs", get(list_jobs).post(create_job))
        .route("/jobs/{job_id}", get(get_job).patch(update_job).delete(delete_job))
}
