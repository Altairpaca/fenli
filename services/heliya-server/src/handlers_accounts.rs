use axum::extract::{Path, State};
use axum::Json;
use heliya_core::{Account, AccountSubtype, Category};
use serde::Deserialize;
use uuid::Uuid;

use crate::auth::AuthUser;
use crate::db::{
    audit, get_account, get_category, get_ledger, get_membership, list_accounts, list_categories,
    now_ts, require_edit, AppState,
};
use crate::error::ApiError;

#[derive(Debug, Deserialize)]
pub struct CreateAccountRequest {
    pub name: String,
    pub subtype: AccountSubtype,
    pub opening_balance_minor: Option<i64>,
}

pub async fn create_account(
    State(state): State<AppState>,
    user: AuthUser,
    Path(ledger_id): Path<Uuid>,
    Json(body): Json<CreateAccountRequest>,
) -> Result<Json<Account>, ApiError> {
    require_edit(&state.pool, ledger_id, user.id).await?;
    let name = body.name.trim();
    if name.is_empty() || name.chars().count() > 64 {
        return Err(ApiError::invalid_argument("账户名称需为 1-64 个字符"));
    }
    if name.starts_with("__system__") {
        return Err(ApiError::invalid_argument("账户名称不合法"));
    }
    let ledger = get_ledger(&state.pool, ledger_id).await?;
    let kind = body.subtype.default_kind();
    let id = Uuid::now_v7();
    let now = now_ts();
    let opening = body.opening_balance_minor.unwrap_or(0);
    sqlx::query("INSERT INTO accounts (id, ledger_id, name, kind, subtype, currency, opening_balance_minor, is_system, system_key, archived, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?, 0, NULL, 0, ?, ?)")
        .bind(id.to_string()).bind(ledger_id.to_string()).bind(name).bind(kind.as_str()).bind(body.subtype.as_str()).bind(&ledger.base_currency).bind(opening).bind(now).bind(now)
        .execute(&state.pool).await?;
    audit(&state.pool, ledger_id, Some(user.id), "account.created", "account", Some(id), serde_json::json!({ "name": name, "subtype": body.subtype.as_str(), "opening_balance_minor": opening })).await?;
    Ok(Json(get_account(&state.pool, ledger_id, id).await?))
}

pub async fn get_accounts(
    State(state): State<AppState>,
    user: AuthUser,
    Path(ledger_id): Path<Uuid>,
) -> Result<Json<Vec<Account>>, ApiError> {
    get_membership(&state.pool, ledger_id, user.id).await?;
    Ok(Json(list_accounts(&state.pool, ledger_id).await?))
}

#[derive(Debug, Deserialize)]
pub struct UpdateAccountRequest {
    pub name: Option<String>,
    pub subtype: Option<AccountSubtype>,
    pub opening_balance_minor: Option<i64>,
    pub archived: Option<bool>,
}

pub async fn update_account(
    State(state): State<AppState>,
    user: AuthUser,
    Path((ledger_id, account_id)): Path<(Uuid, Uuid)>,
    Json(body): Json<UpdateAccountRequest>,
) -> Result<Json<Account>, ApiError> {
    require_edit(&state.pool, ledger_id, user.id).await?;
    let account = get_account(&state.pool, ledger_id, account_id).await?;
    if account.is_system {
        return Err(ApiError::invalid_argument("系统账户不能直接修改"));
    }
    let name = match &body.name {
        Some(n) if !n.trim().is_empty() && n.chars().count() <= 64 => n.trim().to_string(),
        Some(_) => return Err(ApiError::invalid_argument("账户名称需为 1-64 个字符")),
        None => account.name.clone(),
    };
    let subtype = body.subtype.unwrap_or(account.subtype);
    let kind = subtype.default_kind();
    let opening = body
        .opening_balance_minor
        .unwrap_or(account.opening_balance_minor);
    let archived = body.archived.unwrap_or(account.archived);
    let now = now_ts();
    sqlx::query("UPDATE accounts SET name = ?, kind = ?, subtype = ?, opening_balance_minor = ?, archived = ?, updated_at = ? WHERE ledger_id = ? AND id = ?")
        .bind(&name).bind(kind.as_str()).bind(subtype.as_str()).bind(opening).bind(archived as i64).bind(now).bind(ledger_id.to_string()).bind(account_id.to_string())
        .execute(&state.pool).await?;
    audit(&state.pool, ledger_id, Some(user.id), "account.updated", "account", Some(account_id), serde_json::json!({ "name": name, "subtype": subtype.as_str(), "opening_balance_minor": opening, "archived": archived })).await?;
    Ok(Json(get_account(&state.pool, ledger_id, account_id).await?))
}

// ---------------------------------------------------------------------------
// Categories
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
pub struct CreateCategoryRequest {
    pub name: String,
    pub kind: heliya_core::CategoryKind,
    pub parent_id: Option<Uuid>,
    pub icon: Option<String>,
    pub color: Option<String>,
}

pub async fn create_category(
    State(state): State<AppState>,
    user: AuthUser,
    Path(ledger_id): Path<Uuid>,
    Json(body): Json<CreateCategoryRequest>,
) -> Result<Json<Category>, ApiError> {
    require_edit(&state.pool, ledger_id, user.id).await?;
    let name = body.name.trim();
    if name.is_empty() || name.chars().count() > 32 {
        return Err(ApiError::invalid_argument("分类名称需为 1-32 个字符"));
    }
    if let Some(pid) = body.parent_id {
        let parent = get_category(&state.pool, ledger_id, pid).await?;
        if parent.kind != body.kind {
            return Err(ApiError::invalid_argument("父分类的收支类型不一致"));
        }
    }
    let (max_order,): (i32,) =
        sqlx::query_as("SELECT COALESCE(MAX(sort_order), 0) FROM categories WHERE ledger_id = ?")
            .bind(ledger_id.to_string())
            .fetch_one(&state.pool)
            .await?;
    let id = Uuid::now_v7();
    let now = now_ts();
    sqlx::query("INSERT INTO categories (id, ledger_id, name, kind, parent_id, icon, color, sort_order, is_system, system_key, archived, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, 0, NULL, 0, ?, ?)")
        .bind(id.to_string()).bind(ledger_id.to_string()).bind(name).bind(body.kind.as_str()).bind(body.parent_id.map(|p| p.to_string())).bind(&body.icon).bind(&body.color).bind(max_order + 1).bind(now).bind(now)
        .execute(&state.pool).await?;
    audit(
        &state.pool,
        ledger_id,
        Some(user.id),
        "category.created",
        "category",
        Some(id),
        serde_json::json!({ "name": name, "kind": body.kind.as_str() }),
    )
    .await?;
    Ok(Json(get_category(&state.pool, ledger_id, id).await?))
}

pub async fn get_categories(
    State(state): State<AppState>,
    user: AuthUser,
    Path(ledger_id): Path<Uuid>,
) -> Result<Json<Vec<Category>>, ApiError> {
    get_membership(&state.pool, ledger_id, user.id).await?;
    Ok(Json(list_categories(&state.pool, ledger_id).await?))
}

#[derive(Debug, Deserialize)]
pub struct UpdateCategoryRequest {
    pub name: Option<String>,
    pub parent_id: Option<Uuid>,
    pub icon: Option<String>,
    pub color: Option<String>,
    pub sort_order: Option<i32>,
    pub archived: Option<bool>,
}

pub async fn update_category(
    State(state): State<AppState>,
    user: AuthUser,
    Path((ledger_id, category_id)): Path<(Uuid, Uuid)>,
    Json(body): Json<UpdateCategoryRequest>,
) -> Result<Json<Category>, ApiError> {
    require_edit(&state.pool, ledger_id, user.id).await?;
    let category = get_category(&state.pool, ledger_id, category_id).await?;
    if category.is_system {
        return Err(ApiError::invalid_argument("系统分类不能直接修改"));
    }
    let name = match &body.name {
        Some(n) if !n.trim().is_empty() && n.chars().count() <= 32 => n.trim().to_string(),
        Some(_) => return Err(ApiError::invalid_argument("分类名称需为 1-32 个字符")),
        None => category.name.clone(),
    };
    let parent_id = match body.parent_id {
        Some(pid) if pid == category_id => {
            return Err(ApiError::invalid_argument("分类不能以自己为父分类"))
        }
        Some(pid) => {
            let parent = get_category(&state.pool, ledger_id, pid).await?;
            if parent.kind != category.kind {
                return Err(ApiError::invalid_argument("父分类的收支类型不一致"));
            }
            Some(pid)
        }
        None => category.parent_id,
    };
    let icon = body.icon.or(category.icon);
    let color = body.color.or(category.color);
    let sort_order = body.sort_order.unwrap_or(category.sort_order);
    let archived = body.archived.unwrap_or(category.archived);
    let now = now_ts();
    sqlx::query("UPDATE categories SET name = ?, parent_id = ?, icon = ?, color = ?, sort_order = ?, archived = ?, updated_at = ? WHERE ledger_id = ? AND id = ?")
        .bind(&name).bind(parent_id.map(|p| p.to_string())).bind(&icon).bind(&color).bind(sort_order).bind(archived as i64).bind(now).bind(ledger_id.to_string()).bind(category_id.to_string())
        .execute(&state.pool).await?;
    audit(
        &state.pool,
        ledger_id,
        Some(user.id),
        "category.updated",
        "category",
        Some(category_id),
        serde_json::json!({ "name": name, "archived": archived }),
    )
    .await?;
    Ok(Json(
        get_category(&state.pool, ledger_id, category_id).await?,
    ))
}
