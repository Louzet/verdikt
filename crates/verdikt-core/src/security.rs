use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier, password_hash::SaltString};
use chrono::{Duration, Utc};
use hmac::{Hmac, Mac};
use jsonwebtoken::{DecodingKey, EncodingKey, Header, Validation};
use rand::rngs::OsRng;
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use uuid::Uuid;

use crate::config::AuthSettings;
use crate::errors::{Result, VerdiktError};

// ─── Password Hashing (Argon2id) ────────────────────────────────────────────

/// Hash a password with Argon2id.
pub fn hash_password(password: &str) -> Result<String> {
    let salt = SaltString::generate(&mut OsRng);
    let argon2 = Argon2::default();
    let hash = argon2
        .hash_password(password.as_bytes(), &salt)
        .map_err(|e| VerdiktError::Unexpected(anyhow::anyhow!("Password hashing failed: {e}")))?;
    Ok(hash.to_string())
}

/// Verify a password against a stored hash.
pub fn verify_password(password: &str, hash: &str) -> Result<bool> {
    let parsed_hash = PasswordHash::new(hash)
        .map_err(|e| VerdiktError::Unexpected(anyhow::anyhow!("Invalid password hash: {e}")))?;
    Ok(Argon2::default()
        .verify_password(password.as_bytes(), &parsed_hash)
        .is_ok())
}

// ─── JWT Tokens ──────────────────────────────────────────────────────────────

#[derive(Debug, Serialize, Deserialize)]
pub struct TokenClaims {
    pub sub: Uuid,
    pub exp: i64,
    pub iat: i64,
    pub token_type: TokenType,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum TokenType {
    Access,
    Refresh,
}

/// Create a JWT access token.
pub fn create_access_token(user_id: Uuid, settings: &AuthSettings) -> Result<String> {
    create_token(
        user_id,
        TokenType::Access,
        Duration::minutes(settings.access_token_expire_minutes),
        &settings.secret_key,
    )
}

/// Create a JWT refresh token.
pub fn create_refresh_token(user_id: Uuid, settings: &AuthSettings) -> Result<String> {
    create_token(
        user_id,
        TokenType::Refresh,
        Duration::days(settings.refresh_token_expire_days),
        &settings.secret_key,
    )
}

fn create_token(
    user_id: Uuid,
    token_type: TokenType,
    ttl: Duration,
    secret: &str,
) -> Result<String> {
    let now = Utc::now();
    let claims = TokenClaims {
        sub: user_id,
        iat: now.timestamp(),
        exp: (now + ttl).timestamp(),
        token_type,
    };
    jsonwebtoken::encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(secret.as_bytes()),
    )
    .map_err(|e| VerdiktError::Unexpected(anyhow::anyhow!("Token creation failed: {e}")))
}

/// Decode and validate a JWT token.
pub fn decode_token(token: &str, secret: &str) -> Result<TokenClaims> {
    let data = jsonwebtoken::decode::<TokenClaims>(
        token,
        &DecodingKey::from_secret(secret.as_bytes()),
        &Validation::default(),
    )
    .map_err(|_| VerdiktError::InvalidToken)?;
    Ok(data.claims)
}

// ─── API Keys ────────────────────────────────────────────────────────────────

/// Generate an API key pair: `(raw_key, hashed_key)`.
pub fn generate_api_key(prefix: &str, secret: &str) -> (String, String) {
    let random_part = Uuid::new_v4().to_string().replace('-', "");
    let raw_key = format!("{prefix}{random_part}");
    let hashed_key = hash_api_key(&raw_key, secret);
    (raw_key, hashed_key)
}

/// Hash an API key for secure storage.
pub fn hash_api_key(raw_key: &str, secret: &str) -> String {
    let mut mac =
        Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("HMAC accepts any key length");
    mac.update(raw_key.as_bytes());
    hex::encode(mac.finalize().into_bytes())
}

// ─── Data Anonymization ─────────────────────────────────────────────────────

/// One-way hash for anonymized dataset collection.
pub fn anonymize_value(value: &str, salt: &str) -> String {
    use sha2::Digest;
    let mut hasher = Sha256::new();
    hasher.update(format!("{salt}:{value}").as_bytes());
    let result = hasher.finalize();
    hex::encode(&result[..8]) // 16 hex chars
}
