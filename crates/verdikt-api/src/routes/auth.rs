use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::post;
use axum::{Json, Router};
use uuid::Uuid;
use validator::Validate;

use crate::app::AppState;
use verdikt_core::models::organization::MemberRole;
use verdikt_core::models::user::{
    CreateUser, LoginRequest, RefreshRequest, TokenResponse, User,
};
use verdikt_core::security;

pub async fn register(
    State(state): State<AppState>,
    Json(payload): Json<CreateUser>,
) -> Result<(StatusCode, Json<TokenResponse>), (StatusCode, &'static str)> {
    payload
        .validate()
        .map_err(|_| (StatusCode::BAD_REQUEST, "Validation failed"))?;

    // Check for existing email
    let existing = sqlx::query_scalar::<_, bool>("SELECT EXISTS(SELECT 1 FROM users WHERE email = $1)")
        .bind(&payload.email)
        .fetch_one(&state.db)
        .await
        .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "Database error"))?;

    if existing {
        return Err((StatusCode::CONFLICT, "Email already registered"));
    }

    let hashed_password = security::hash_password(&payload.password)
        .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "Password hashing failed"))?;

    let user_id = Uuid::new_v4();
    let org_id = Uuid::new_v4();
    let member_id = Uuid::new_v4();
    let slug = payload
        .full_name
        .to_lowercase()
        .replace(' ', "-");

    // Create user, organization, and membership in a transaction
    let mut tx = state
        .db
        .begin()
        .await
        .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "Transaction start failed"))?;

    sqlx::query(
        r#"INSERT INTO users (id, email, hashed_password, full_name, is_active, is_superuser)
           VALUES ($1, $2, $3, $4, true, false)"#,
    )
    .bind(user_id)
    .bind(&payload.email)
    .bind(&hashed_password)
    .bind(&payload.full_name)
    .execute(&mut *tx)
    .await
    .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "User creation failed"))?;

    sqlx::query(
        r#"INSERT INTO organizations (id, name, slug, plan)
           VALUES ($1, $2, $3, 'free')"#,
    )
    .bind(org_id)
    .bind(&payload.full_name)
    .bind(&slug)
    .execute(&mut *tx)
    .await
    .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "Organization creation failed"))?;

    sqlx::query(
        r#"INSERT INTO organization_members (id, organization_id, user_id, role)
           VALUES ($1, $2, $3, $4)"#,
    )
    .bind(member_id)
    .bind(org_id)
    .bind(user_id)
    .bind(MemberRole::Owner.to_string())
    .execute(&mut *tx)
    .await
    .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "Membership creation failed"))?;

    tx.commit()
        .await
        .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "Transaction commit failed"))?;

    let access_token = security::create_access_token(user_id, &state.config.auth)
        .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "Token creation failed"))?;
    let refresh_token = security::create_refresh_token(user_id, &state.config.auth)
        .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "Token creation failed"))?;

    Ok((
        StatusCode::CREATED,
        Json(TokenResponse::new(access_token, refresh_token)),
    ))
}

pub async fn login(
    State(state): State<AppState>,
    Json(payload): Json<LoginRequest>,
) -> Result<Json<TokenResponse>, (StatusCode, &'static str)> {
    payload
        .validate()
        .map_err(|_| (StatusCode::BAD_REQUEST, "Validation failed"))?;

    let user = sqlx::query_as::<_, User>("SELECT * FROM users WHERE email = $1")
        .bind(&payload.email)
        .fetch_optional(&state.db)
        .await
        .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "Database error"))?
        .ok_or((StatusCode::UNAUTHORIZED, "Invalid email or password"))?;

    if !user.is_active {
        return Err((StatusCode::FORBIDDEN, "Account is deactivated"));
    }

    let valid = security::verify_password(&payload.password, &user.hashed_password)
        .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "Password verification failed"))?;

    if !valid {
        return Err((StatusCode::UNAUTHORIZED, "Invalid email or password"));
    }

    let access_token = security::create_access_token(user.id, &state.config.auth)
        .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "Token creation failed"))?;
    let refresh_token = security::create_refresh_token(user.id, &state.config.auth)
        .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "Token creation failed"))?;

    Ok(Json(TokenResponse::new(access_token, refresh_token)))
}

pub async fn refresh(
    State(state): State<AppState>,
    Json(payload): Json<RefreshRequest>,
) -> Result<Json<TokenResponse>, (StatusCode, &'static str)> {
    let claims = security::decode_token(&payload.refresh_token, &state.config.auth.secret_key)
        .map_err(|_| (StatusCode::UNAUTHORIZED, "Invalid or expired refresh token"))?;

    if claims.token_type != security::TokenType::Refresh {
        return Err((StatusCode::UNAUTHORIZED, "Invalid token type"));
    }

    // Verify user still exists and is active
    let user = sqlx::query_as::<_, User>("SELECT * FROM users WHERE id = $1 AND is_active = true")
        .bind(claims.sub)
        .fetch_optional(&state.db)
        .await
        .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "Database error"))?
        .ok_or((StatusCode::UNAUTHORIZED, "User not found or inactive"))?;

    let access_token = security::create_access_token(user.id, &state.config.auth)
        .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "Token creation failed"))?;
    let refresh_token = security::create_refresh_token(user.id, &state.config.auth)
        .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "Token creation failed"))?;

    Ok(Json(TokenResponse::new(access_token, refresh_token)))
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/auth/register", post(register))
        .route("/auth/login", post(login))
        .route("/auth/refresh", post(refresh))
}
