use axum::extract::FromRequestParts;
use axum::http::StatusCode;
use axum::http::request::Parts;
use uuid::Uuid;

use crate::app::AppState;
use verdikt_core::models::organization::Organization;
use verdikt_core::models::user::User;
use verdikt_core::security;

/// Extractor that validates a JWT Bearer token and resolves the current user.
pub struct AuthUser(pub User);

impl FromRequestParts<AppState> for AuthUser {
    type Rejection = (StatusCode, &'static str);

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let auth_header = parts
            .headers
            .get("authorization")
            .and_then(|v| v.to_str().ok())
            .ok_or((StatusCode::UNAUTHORIZED, "Missing authorization header"))?;

        let token = auth_header
            .strip_prefix("Bearer ")
            .ok_or((StatusCode::UNAUTHORIZED, "Invalid authorization format"))?;

        let claims = security::decode_token(token, &state.config.auth.secret_key)
            .map_err(|_| (StatusCode::UNAUTHORIZED, "Invalid or expired token"))?;

        if claims.token_type != security::TokenType::Access {
            return Err((StatusCode::UNAUTHORIZED, "Invalid token type"));
        }

        let user = sqlx::query_as::<_, User>(
            "SELECT * FROM users WHERE id = $1 AND is_active = true",
        )
        .bind(claims.sub)
        .fetch_optional(&state.db)
        .await
        .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "Database error"))?
        .ok_or((StatusCode::UNAUTHORIZED, "User not found or inactive"))?;

        Ok(Self(user))
    }
}

/// Extractor that validates an API key and resolves the organization.
pub struct ApiKeyAuth(pub Organization);

impl FromRequestParts<AppState> for ApiKeyAuth {
    type Rejection = (StatusCode, &'static str);

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let api_key = parts
            .headers
            .get("x-api-key")
            .and_then(|v| v.to_str().ok())
            .ok_or((StatusCode::UNAUTHORIZED, "Missing X-Api-Key header"))?;

        let hashed = security::hash_api_key(api_key, &state.config.auth.secret_key);

        let org = sqlx::query_as::<_, Organization>(
            r#"
            SELECT o.* FROM organizations o
            INNER JOIN api_keys ak ON ak.organization_id = o.id
            WHERE ak.hashed_key = $1 AND ak.is_active = true
            "#,
        )
        .bind(hashed)
        .fetch_optional(&state.db)
        .await
        .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "Database error"))?
        .ok_or((StatusCode::UNAUTHORIZED, "Invalid API key"))?;

        Ok(Self(org))
    }
}

/// Helper to resolve user's organization.
pub async fn get_user_org(user_id: Uuid, db: &sqlx::PgPool) -> Result<Organization, StatusCode> {
    sqlx::query_as::<_, Organization>(
        r#"
        SELECT o.* FROM organizations o
        INNER JOIN organization_members om ON om.organization_id = o.id
        WHERE om.user_id = $1
        LIMIT 1
        "#,
    )
    .bind(user_id)
    .fetch_optional(db)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
    .ok_or(StatusCode::NOT_FOUND)
}
