use axum::extract::State;
use axum::http::header::AUTHORIZATION;
use axum::http::HeaderMap;
use axum::Json;
use chrono::{DateTime, Utc};
use heliya_core::money::validate_currency;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::auth::{create_session, hash_password, hash_token, verify_password, AuthUser};
use crate::db::{now_ts, ts_to_dt, AppState, UserRow};
use crate::error::ApiError;

#[derive(Debug, Deserialize)]
pub struct RegisterRequest {
    pub username: String,
    pub password: String,
    pub display_name: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct LoginRequest {
    pub username: String,
    pub password: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct UserDto {
    pub id: Uuid,
    pub username: String,
    pub display_name: String,
    pub created_at: DateTime<Utc>,
}

impl From<UserRow> for UserDto {
    fn from(r: UserRow) -> Self {
        Self {
            id: Uuid::parse_str(&r.id).unwrap_or_else(|_| Uuid::nil()),
            username: r.username,
            display_name: r.display_name,
            created_at: ts_to_dt(r.created_at),
        }
    }
}

#[derive(Debug, Serialize)]
pub struct AuthResponse {
    pub token: String,
    pub expires_at: DateTime<Utc>,
    pub user: UserDto,
}

fn validate_username(username: &str) -> Result<String, ApiError> {
    let u = username.trim();
    if !(3..=32).contains(&u.chars().count())
        || !u
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == '.')
    {
        return Err(ApiError::invalid_argument(
            "用户名需为 3-32 位的字母、数字、下划线、短横线或点",
        ));
    }
    Ok(u.to_string())
}

fn validate_password(password: &str) -> Result<(), ApiError> {
    if !(8..=128).contains(&password.chars().count()) {
        return Err(ApiError::invalid_argument("密码长度需为 8-128 位"));
    }
    Ok(())
}

pub async fn register(
    State(state): State<AppState>,
    Json(body): Json<RegisterRequest>,
) -> Result<Json<AuthResponse>, ApiError> {
    if !state.config.allow_registration {
        return Err(ApiError::forbidden("本实例已关闭注册，请联系管理员"));
    }
    let username = validate_username(&body.username)?;
    validate_password(&body.password)?;
    let display_name = body
        .display_name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(&username)
        .chars()
        .take(64)
        .collect::<String>();
    let existing: Option<(String,)> =
        sqlx::query_as("SELECT id FROM users WHERE username = ? COLLATE NOCASE")
            .bind(&username)
            .fetch_optional(&state.pool)
            .await?;
    if existing.is_some() {
        return Err(ApiError::conflict("用户名已被使用"));
    }
    let id = Uuid::now_v7();
    let now = now_ts();
    let password_hash = hash_password(&body.password)?;
    sqlx::query("INSERT INTO users (id, username, display_name, password_hash, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?)")
        .bind(id.to_string()).bind(&username).bind(&display_name).bind(password_hash).bind(now).bind(now)
        .execute(&state.pool).await?;
    let (token, expires_at) = create_session(&state.pool, id, state.config.session_days).await?;
    Ok(Json(AuthResponse {
        token,
        expires_at: ts_to_dt(expires_at),
        user: UserDto {
            id,
            username,
            display_name,
            created_at: ts_to_dt(now),
        },
    }))
}

pub async fn login(
    State(state): State<AppState>,
    Json(body): Json<LoginRequest>,
) -> Result<Json<AuthResponse>, ApiError> {
    let username = body.username.trim();
    if username.is_empty() || body.password.is_empty() {
        return Err(ApiError::invalid_argument("请输入用户名和密码"));
    }
    let row: Option<(String, String, String, String, i64)> = sqlx::query_as("SELECT id, username, display_name, password_hash, created_at FROM users WHERE username = ? COLLATE NOCASE")
        .bind(username).fetch_optional(&state.pool).await?;
    let (id, username, display_name, password_hash, created_at) =
        row.ok_or_else(|| ApiError::unauthorized("用户名或密码错误"))?;
    if !verify_password(&body.password, &password_hash) {
        return Err(ApiError::unauthorized("用户名或密码错误"));
    }
    let user_id = Uuid::parse_str(&id).map_err(|_| ApiError::internal("用户 ID 损坏"))?;
    let (token, expires_at) =
        create_session(&state.pool, user_id, state.config.session_days).await?;
    Ok(Json(AuthResponse {
        token,
        expires_at: ts_to_dt(expires_at),
        user: UserDto {
            id: user_id,
            username,
            display_name,
            created_at: ts_to_dt(created_at),
        },
    }))
}

pub async fn logout(
    State(state): State<AppState>,
    user: AuthUser,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, ApiError> {
    if let Some(token) = headers
        .get(AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|h| {
            h.strip_prefix("Bearer ")
                .or_else(|| h.strip_prefix("bearer "))
        })
    {
        sqlx::query("DELETE FROM sessions WHERE token_hash = ? AND user_id = ?")
            .bind(hash_token(token.trim()))
            .bind(user.id.to_string())
            .execute(&state.pool)
            .await?;
    }
    Ok(Json(serde_json::json!({ "ok": true })))
}

pub async fn me(State(state): State<AppState>, user: AuthUser) -> Result<Json<UserDto>, ApiError> {
    let row: Option<UserRow> =
        sqlx::query_as("SELECT id, username, display_name, created_at FROM users WHERE id = ?")
            .bind(user.id.to_string())
            .fetch_optional(&state.pool)
            .await?;
    let row = row.ok_or_else(|| ApiError::not_found("用户不存在"))?;
    Ok(Json(row.into()))
}

/// Helper used by startup bootstrap and tests.
pub async fn create_user(
    pool: &sqlx::SqlitePool,
    username: &str,
    password: &str,
    display_name: Option<&str>,
) -> Result<Uuid, ApiError> {
    let username = validate_username(username)?;
    validate_password(password)?;
    let display_name = display_name
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(&username);
    let existing: Option<(String,)> =
        sqlx::query_as("SELECT id FROM users WHERE username = ? COLLATE NOCASE")
            .bind(&username)
            .fetch_optional(pool)
            .await?;
    if existing.is_some() {
        return Err(ApiError::conflict("用户名已被使用"));
    }
    let id = Uuid::now_v7();
    let now = now_ts();
    let hash = hash_password(password)?;
    sqlx::query("INSERT INTO users (id, username, display_name, password_hash, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?)")
        .bind(id.to_string()).bind(&username).bind(display_name).bind(hash).bind(now).bind(now).execute(pool).await?;
    Ok(id)
}

pub fn _currency_helper_check(c: &str) -> Result<(), ApiError> {
    validate_currency(c).map_err(ApiError::from)
}
