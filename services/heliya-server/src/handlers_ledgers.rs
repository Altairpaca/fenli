use axum::extract::{Path, State};
use axum::Json;
use chrono::{DateTime, Utc};
use heliya_core::money::validate_currency;
use heliya_core::{Ledger, Role};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::auth::AuthUser;
use crate::db::{
    audit, get_ledger, get_membership, now_ts, parse_uuid, seed_ledger_defaults, ts_to_dt, AppState,
};
use crate::error::ApiError;

#[derive(Debug, Serialize)]
pub struct LedgerDto {
    pub id: Uuid,
    pub name: String,
    pub base_currency: String,
    pub timezone: String,
    pub archived: bool,
    pub role: Role,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl LedgerDto {
    fn from_ledger(ledger: Ledger, role: Role) -> Self {
        Self {
            id: ledger.id,
            name: ledger.name,
            base_currency: ledger.base_currency,
            timezone: ledger.timezone,
            archived: ledger.archived,
            role,
            created_at: ledger.created_at,
            updated_at: ledger.updated_at,
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct CreateLedgerRequest {
    pub name: String,
    pub base_currency: Option<String>,
    pub timezone: Option<String>,
}

pub async fn create_ledger(
    State(state): State<AppState>,
    user: AuthUser,
    Json(body): Json<CreateLedgerRequest>,
) -> Result<Json<LedgerDto>, ApiError> {
    let name = body.name.trim();
    if name.is_empty() || name.chars().count() > 64 {
        return Err(ApiError::invalid_argument("账本名称需为 1-64 个字符"));
    }
    let base_currency = body
        .base_currency
        .unwrap_or_else(|| "CNY".to_string())
        .to_uppercase();
    validate_currency(&base_currency)?;
    let timezone = body.timezone.unwrap_or_else(|| "Asia/Shanghai".to_string());
    if timezone.trim().is_empty() || timezone.len() > 64 {
        return Err(ApiError::invalid_argument("时区无效"));
    }
    let id = Uuid::now_v7();
    let now = now_ts();
    let mut tx = state.pool.begin().await?;
    sqlx::query("INSERT INTO ledgers (id, name, base_currency, timezone, archived, created_at, updated_at) VALUES (?, ?, ?, ?, 0, ?, ?)")
        .bind(id.to_string()).bind(name).bind(&base_currency).bind(&timezone).bind(now).bind(now)
        .execute(&mut *tx).await?;
    sqlx::query(
        "INSERT INTO memberships (ledger_id, user_id, role, joined_at) VALUES (?, ?, 'owner', ?)",
    )
    .bind(id.to_string())
    .bind(user.id.to_string())
    .bind(now)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    seed_ledger_defaults(&state.pool, id, user.id).await?;
    let ledger = get_ledger(&state.pool, id).await?;
    Ok(Json(LedgerDto::from_ledger(ledger, Role::Owner)))
}

#[allow(clippy::type_complexity)]
pub async fn list_ledgers(
    State(state): State<AppState>,
    user: AuthUser,
) -> Result<Json<Vec<LedgerDto>>, ApiError> {
    let rows: Vec<(String, String, String, String, i64, i64, i64, String)> = sqlx::query_as(
        "SELECT l.id, l.name, l.base_currency, l.timezone, l.archived, l.created_at, l.updated_at, m.role FROM ledgers l JOIN memberships m ON m.ledger_id = l.id WHERE m.user_id = ? AND l.archived = 0 ORDER BY l.created_at DESC",
    )
    .bind(user.id.to_string()).fetch_all(&state.pool).await?;
    let mut out = Vec::with_capacity(rows.len());
    for (id, name, base_currency, timezone, archived, created_at, updated_at, role) in rows {
        out.push(LedgerDto {
            id: parse_uuid(&id),
            name,
            base_currency,
            timezone,
            archived: archived != 0,
            role: Role::parse(&role)?,
            created_at: ts_to_dt(created_at),
            updated_at: ts_to_dt(updated_at),
        });
    }
    Ok(Json(out))
}

pub async fn get_ledger_detail(
    State(state): State<AppState>,
    user: AuthUser,
    Path(ledger_id): Path<Uuid>,
) -> Result<Json<LedgerDto>, ApiError> {
    let role = get_membership(&state.pool, ledger_id, user.id).await?;
    let ledger = get_ledger(&state.pool, ledger_id).await?;
    Ok(Json(LedgerDto::from_ledger(ledger, role)))
}

#[derive(Debug, Deserialize)]
pub struct UpdateLedgerRequest {
    pub name: Option<String>,
    pub timezone: Option<String>,
    pub archived: Option<bool>,
    pub base_currency: Option<String>,
}

pub async fn update_ledger(
    State(state): State<AppState>,
    user: AuthUser,
    Path(ledger_id): Path<Uuid>,
    Json(body): Json<UpdateLedgerRequest>,
) -> Result<Json<LedgerDto>, ApiError> {
    let role = crate::db::require_manage_ledger(&state.pool, ledger_id, user.id).await?;
    let ledger = get_ledger(&state.pool, ledger_id).await?;
    if let Some(cur) = &body.base_currency {
        if !cur.eq_ignore_ascii_case(&ledger.base_currency) {
            return Err(ApiError::invalid_argument("暂不支持修改已创建账本的本位币"));
        }
    }
    let name = match &body.name {
        Some(n) if !n.trim().is_empty() && n.chars().count() <= 64 => n.trim().to_string(),
        Some(_) => return Err(ApiError::invalid_argument("账本名称需为 1-64 个字符")),
        None => ledger.name.clone(),
    };
    let timezone = match &body.timezone {
        Some(tz) if !tz.trim().is_empty() && tz.len() <= 64 => tz.trim().to_string(),
        Some(_) => return Err(ApiError::invalid_argument("时区无效")),
        None => ledger.timezone.clone(),
    };
    let archived = body.archived.unwrap_or(ledger.archived);
    let now = now_ts();
    sqlx::query(
        "UPDATE ledgers SET name = ?, timezone = ?, archived = ?, updated_at = ? WHERE id = ?",
    )
    .bind(&name)
    .bind(&timezone)
    .bind(archived as i64)
    .bind(now)
    .bind(ledger_id.to_string())
    .execute(&state.pool)
    .await?;
    audit(
        &state.pool,
        ledger_id,
        Some(user.id),
        "ledger.updated",
        "ledger",
        Some(ledger_id),
        serde_json::json!({ "name": name, "timezone": timezone, "archived": archived }),
    )
    .await?;
    let ledger = get_ledger(&state.pool, ledger_id).await?;
    Ok(Json(LedgerDto::from_ledger(ledger, role)))
}

// ---------------------------------------------------------------------------
// Members and roles
// ---------------------------------------------------------------------------

#[derive(Debug, Serialize)]
pub struct MemberDto {
    pub user_id: Uuid,
    pub username: String,
    pub display_name: String,
    pub role: Role,
    pub joined_at: DateTime<Utc>,
}

pub async fn list_members(
    State(state): State<AppState>,
    user: AuthUser,
    Path(ledger_id): Path<Uuid>,
) -> Result<Json<Vec<MemberDto>>, ApiError> {
    get_membership(&state.pool, ledger_id, user.id).await?;
    let rows: Vec<(String, String, String, String, i64)> = sqlx::query_as(
        "SELECT u.id, u.username, u.display_name, m.role, m.joined_at FROM memberships m JOIN users u ON u.id = m.user_id WHERE m.ledger_id = ? ORDER BY CASE m.role WHEN 'owner' THEN 0 WHEN 'admin' THEN 1 WHEN 'editor' THEN 2 WHEN 'approver' THEN 3 WHEN 'auditor' THEN 4 ELSE 5 END, u.username",
    ).bind(ledger_id.to_string()).fetch_all(&state.pool).await?;
    let out = rows
        .into_iter()
        .map(|(id, username, display_name, role, joined_at)| MemberDto {
            user_id: parse_uuid(&id),
            username,
            display_name,
            role: Role::parse(&role).unwrap_or(Role::Viewer),
            joined_at: ts_to_dt(joined_at),
        })
        .collect();
    Ok(Json(out))
}

#[derive(Debug, Deserialize)]
pub struct AddMemberRequest {
    pub username: String,
    pub role: Role,
}

pub async fn add_member(
    State(state): State<AppState>,
    user: AuthUser,
    Path(ledger_id): Path<Uuid>,
    Json(body): Json<AddMemberRequest>,
) -> Result<Json<MemberDto>, ApiError> {
    let actor_role = get_membership(&state.pool, ledger_id, user.id).await?;
    if !actor_role.can_manage_members() {
        return Err(ApiError::forbidden("需要管理员或所有者权限"));
    }
    if matches!(body.role, Role::Owner) {
        return Err(ApiError::invalid_argument(
            "不能直接添加所有者为成员，请使用所有权转移",
        ));
    }
    if !actor_role.can_assign_role(body.role) {
        return Err(ApiError::forbidden("当前角色不能分配该角色"));
    }
    let username = body.username.trim();
    let row: Option<(String, String, String, i64)> = sqlx::query_as("SELECT id, username, display_name, created_at FROM users WHERE username = ? COLLATE NOCASE").bind(username).fetch_optional(&state.pool).await?;
    let (target_id_s, target_username, target_display, _) =
        row.ok_or_else(|| ApiError::not_found("用户不存在，请先让对方在本实例注册"))?;
    let target_id = parse_uuid(&target_id_s);
    let existing: Option<(String,)> =
        sqlx::query_as("SELECT role FROM memberships WHERE ledger_id = ? AND user_id = ?")
            .bind(ledger_id.to_string())
            .bind(target_id.to_string())
            .fetch_optional(&state.pool)
            .await?;
    if existing.is_some() {
        return Err(ApiError::conflict("该用户已经是账本成员"));
    }
    let now = now_ts();
    sqlx::query(
        "INSERT INTO memberships (ledger_id, user_id, role, joined_at) VALUES (?, ?, ?, ?)",
    )
    .bind(ledger_id.to_string())
    .bind(target_id.to_string())
    .bind(body.role.as_str())
    .bind(now)
    .execute(&state.pool)
    .await?;
    audit(
        &state.pool,
        ledger_id,
        Some(user.id),
        "member.added",
        "member",
        Some(target_id),
        serde_json::json!({ "username": target_username, "role": body.role.as_str() }),
    )
    .await?;
    Ok(Json(MemberDto {
        user_id: target_id,
        username: target_username,
        display_name: target_display,
        role: body.role,
        joined_at: ts_to_dt(now),
    }))
}

#[derive(Debug, Deserialize)]
pub struct UpdateMemberRequest {
    pub role: Role,
}

pub async fn update_member(
    State(state): State<AppState>,
    user: AuthUser,
    Path((ledger_id, target_id)): Path<(Uuid, Uuid)>,
    Json(body): Json<UpdateMemberRequest>,
) -> Result<Json<MemberDto>, ApiError> {
    let actor_role = get_membership(&state.pool, ledger_id, user.id).await?;
    if !actor_role.can_manage_members() {
        return Err(ApiError::forbidden("需要管理员或所有者权限"));
    }
    if matches!(body.role, Role::Owner) {
        return Err(ApiError::invalid_argument("请使用所有权转移接口"));
    }
    if !actor_role.can_assign_role(body.role) {
        return Err(ApiError::forbidden("当前角色不能分配该角色"));
    }
    let current: Option<(String,)> =
        sqlx::query_as("SELECT role FROM memberships WHERE ledger_id = ? AND user_id = ?")
            .bind(ledger_id.to_string())
            .bind(target_id.to_string())
            .fetch_optional(&state.pool)
            .await?;
    let (current_role,) = current.ok_or_else(|| ApiError::not_found("成员不存在"))?;
    let current_role = Role::parse(&current_role)?;
    if current_role == Role::Owner {
        return Err(ApiError::invalid_argument(
            "不能在此修改所有者角色，请使用所有权转移",
        ));
    }
    if !actor_role.can_assign_role(current_role) {
        return Err(ApiError::forbidden("不能修改同级或更高级别的成员"));
    }
    sqlx::query("UPDATE memberships SET role = ? WHERE ledger_id = ? AND user_id = ?")
        .bind(body.role.as_str())
        .bind(ledger_id.to_string())
        .bind(target_id.to_string())
        .execute(&state.pool)
        .await?;
    audit(
        &state.pool,
        ledger_id,
        Some(user.id),
        "member.role_updated",
        "member",
        Some(target_id),
        serde_json::json!({ "from": current_role.as_str(), "to": body.role.as_str() }),
    )
    .await?;
    let row: (String, String, String, i64) = sqlx::query_as("SELECT u.username, u.display_name, m.role, m.joined_at FROM memberships m JOIN users u ON u.id = m.user_id WHERE m.ledger_id = ? AND m.user_id = ?").bind(ledger_id.to_string()).bind(target_id.to_string()).fetch_one(&state.pool).await?;
    Ok(Json(MemberDto {
        user_id: target_id,
        username: row.0,
        display_name: row.1,
        role: Role::parse(&row.2)?,
        joined_at: ts_to_dt(row.3),
    }))
}

pub async fn remove_member(
    State(state): State<AppState>,
    user: AuthUser,
    Path((ledger_id, target_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let actor_role = get_membership(&state.pool, ledger_id, user.id).await?;
    if !actor_role.can_manage_members() {
        return Err(ApiError::forbidden("需要管理员或所有者权限"));
    }
    let current: Option<(String,)> =
        sqlx::query_as("SELECT role FROM memberships WHERE ledger_id = ? AND user_id = ?")
            .bind(ledger_id.to_string())
            .bind(target_id.to_string())
            .fetch_optional(&state.pool)
            .await?;
    let (current_role,) = current.ok_or_else(|| ApiError::not_found("成员不存在"))?;
    let current_role = Role::parse(&current_role)?;
    if current_role == Role::Owner {
        return Err(ApiError::invalid_argument("不能移除账本所有者"));
    }
    if !actor_role.can_assign_role(current_role) {
        return Err(ApiError::forbidden("不能移除同级或更高级别的成员"));
    }
    sqlx::query("DELETE FROM memberships WHERE ledger_id = ? AND user_id = ?")
        .bind(ledger_id.to_string())
        .bind(target_id.to_string())
        .execute(&state.pool)
        .await?;
    audit(
        &state.pool,
        ledger_id,
        Some(user.id),
        "member.removed",
        "member",
        Some(target_id),
        serde_json::json!({ "role": current_role.as_str() }),
    )
    .await?;
    Ok(Json(serde_json::json!({ "ok": true })))
}

#[derive(Debug, Deserialize)]
pub struct TransferOwnershipRequest {
    pub user_id: Uuid,
}

pub async fn transfer_ownership(
    State(state): State<AppState>,
    user: AuthUser,
    Path(ledger_id): Path<Uuid>,
    Json(body): Json<TransferOwnershipRequest>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let actor_role = get_membership(&state.pool, ledger_id, user.id).await?;
    if !actor_role.can_transfer_ownership() {
        return Err(ApiError::forbidden("只有所有者可以转移所有权"));
    }
    if body.user_id == user.id {
        return Err(ApiError::invalid_argument("不能转移给自己"));
    }
    let target: Option<(String,)> =
        sqlx::query_as("SELECT role FROM memberships WHERE ledger_id = ? AND user_id = ?")
            .bind(ledger_id.to_string())
            .bind(body.user_id.to_string())
            .fetch_optional(&state.pool)
            .await?;
    if target.is_none() {
        return Err(ApiError::not_found("目标用户不是账本成员"));
    }
    let mut tx = state.pool.begin().await?;
    sqlx::query("UPDATE memberships SET role = 'admin' WHERE ledger_id = ? AND user_id = ?")
        .bind(ledger_id.to_string())
        .bind(user.id.to_string())
        .execute(&mut *tx)
        .await?;
    sqlx::query("UPDATE memberships SET role = 'owner' WHERE ledger_id = ? AND user_id = ?")
        .bind(ledger_id.to_string())
        .bind(body.user_id.to_string())
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    audit(
        &state.pool,
        ledger_id,
        Some(user.id),
        "ownership.transferred",
        "ledger",
        Some(ledger_id),
        serde_json::json!({ "from": user.id, "to": body.user_id }),
    )
    .await?;
    Ok(Json(serde_json::json!({ "ok": true })))
}
