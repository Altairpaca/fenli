use axum::extract::{Path, Query, State};
use axum::Json;
use chrono::{Datelike, NaiveDate, Utc};
use heliya_core::reports::{account_balances, budget_spent, net_worth, summarize};
use heliya_core::{
    AccountBalance, Category, CategoryKind, LedgerSummary, NetWorth, Posting, Transaction,
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::auth::AuthUser;
use crate::db::{
    audit, get_category, get_ledger, get_membership, list_accounts, list_categories, now_ts,
    require_edit, AppState, BudgetRow, PostingRow, TransactionRow,
};
use crate::error::ApiError;

pub async fn load_summary(
    pool: &sqlx::SqlitePool,
    ledger_id: Uuid,
    base_currency: &str,
    from: NaiveDate,
    to: NaiveDate,
) -> Result<LedgerSummary, ApiError> {
    let txn_rows: Vec<TransactionRow> = sqlx::query_as(
        "SELECT id, ledger_id, kind, occurred_on, payee, note, source, external_id, created_by, created_at, updated_at, voided_at, loan_id, reimbursement_id FROM transactions WHERE ledger_id = ? AND voided_at IS NULL AND occurred_on >= ? AND occurred_on <= ?",
    ).bind(ledger_id.to_string()).bind(from.format("%Y-%m-%d").to_string()).bind(to.format("%Y-%m-%d").to_string()).fetch_all(pool).await?;
    let transactions: Vec<Transaction> = txn_rows
        .into_iter()
        .map(Transaction::try_from)
        .collect::<Result<_, _>>()?;
    let posting_rows: Vec<PostingRow> = sqlx::query_as(
        "SELECT p.id, p.transaction_id, p.account_id, p.category_id, p.amount_minor, p.currency, p.memo FROM postings p JOIN transactions t ON t.id = p.transaction_id WHERE t.ledger_id = ? AND t.voided_at IS NULL AND t.occurred_on >= ? AND t.occurred_on <= ?",
    ).bind(ledger_id.to_string()).bind(from.format("%Y-%m-%d").to_string()).bind(to.format("%Y-%m-%d").to_string()).fetch_all(pool).await?;
    let postings: Vec<Posting> = posting_rows.into_iter().map(Posting::from).collect();
    let categories = list_categories(pool, ledger_id).await?;
    Ok(summarize(
        &transactions,
        &postings,
        &categories,
        from,
        to,
        base_currency,
    ))
}

pub async fn load_balances(
    pool: &sqlx::SqlitePool,
    ledger_id: Uuid,
    base_currency: &str,
) -> Result<(Vec<AccountBalance>, NetWorth), ApiError> {
    let accounts = list_accounts(pool, ledger_id).await?;
    let txn_rows: Vec<TransactionRow> = sqlx::query_as(
        "SELECT id, ledger_id, kind, occurred_on, payee, note, source, external_id, created_by, created_at, updated_at, voided_at, loan_id, reimbursement_id FROM transactions WHERE ledger_id = ?",
    ).bind(ledger_id.to_string()).fetch_all(pool).await?;
    let transactions: Vec<Transaction> = txn_rows
        .into_iter()
        .map(Transaction::try_from)
        .collect::<Result<_, _>>()?;
    let posting_rows: Vec<PostingRow> = sqlx::query_as(
        "SELECT p.id, p.transaction_id, p.account_id, p.category_id, p.amount_minor, p.currency, p.memo FROM postings p JOIN transactions t ON t.id = p.transaction_id WHERE t.ledger_id = ?",
    ).bind(ledger_id.to_string()).fetch_all(pool).await?;
    let postings: Vec<Posting> = posting_rows.into_iter().map(Posting::from).collect();
    let balances = account_balances(&accounts, &transactions, &postings);
    let nw = net_worth(&accounts, &balances, base_currency);
    Ok((balances, nw))
}

#[derive(Debug, Deserialize)]
pub struct RangeQuery {
    pub from: Option<String>,
    pub to: Option<String>,
}

fn month_bounds(month: &str) -> Result<(NaiveDate, NaiveDate), ApiError> {
    let start = NaiveDate::parse_from_str(&format!("{month}-01"), "%Y-%m-%d")
        .map_err(|_| ApiError::invalid_argument("month 格式应为 YYYY-MM"))?;
    let next = if start.month() == 12 {
        NaiveDate::from_ymd_opt(start.year() + 1, 1, 1)
    } else {
        NaiveDate::from_ymd_opt(start.year(), start.month() + 1, 1)
    };
    let end =
        next.ok_or_else(|| ApiError::invalid_argument("month 无效"))? - chrono::Duration::days(1);
    Ok((start, end))
}

fn default_range() -> (NaiveDate, NaiveDate) {
    let today = Utc::now().date_naive();
    let first = NaiveDate::from_ymd_opt(today.year(), today.month(), 1).unwrap_or(today);
    (first, today)
}

#[derive(Debug, Serialize)]
pub struct SummaryResponse {
    pub from: NaiveDate,
    pub to: NaiveDate,
    pub base_currency: String,
    pub summary: LedgerSummary,
    pub balances: Vec<AccountBalance>,
    pub net_worth: NetWorth,
}

pub async fn get_summary(
    State(state): State<AppState>,
    user: AuthUser,
    Path(ledger_id): Path<Uuid>,
    Query(query): Query<RangeQuery>,
) -> Result<Json<SummaryResponse>, ApiError> {
    get_membership(&state.pool, ledger_id, user.id).await?;
    let ledger = get_ledger(&state.pool, ledger_id).await?;
    let (default_from, default_to) = default_range();
    let from = match query.from.as_deref() {
        Some(s) => NaiveDate::parse_from_str(s, "%Y-%m-%d")
            .map_err(|_| ApiError::invalid_argument("from 日期格式应为 YYYY-MM-DD"))?,
        None => default_from,
    };
    let to = match query.to.as_deref() {
        Some(s) => NaiveDate::parse_from_str(s, "%Y-%m-%d")
            .map_err(|_| ApiError::invalid_argument("to 日期格式应为 YYYY-MM-DD"))?,
        None => default_to,
    };
    if from > to {
        return Err(ApiError::invalid_argument("from 不能晚于 to"));
    }
    let summary = load_summary(&state.pool, ledger_id, &ledger.base_currency, from, to).await?;
    let (balances, nw) = load_balances(&state.pool, ledger_id, &ledger.base_currency).await?;
    Ok(Json(SummaryResponse {
        from,
        to,
        base_currency: ledger.base_currency,
        summary,
        balances,
        net_worth: nw,
    }))
}

// ---------------------------------------------------------------------------
// Budgets
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
pub struct BudgetQuery {
    pub month: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct BudgetDto {
    pub id: Uuid,
    pub month: String,
    pub category_id: Option<Uuid>,
    pub category_name: Option<String>,
    pub amount_minor: i64,
    pub spent_minor: i64,
    pub currency: String,
    pub created_at: chrono::DateTime<Utc>,
    pub updated_at: chrono::DateTime<Utc>,
}

fn current_month() -> String {
    Utc::now().format("%Y-%m").to_string()
}

pub async fn list_budgets(
    State(state): State<AppState>,
    user: AuthUser,
    Path(ledger_id): Path<Uuid>,
    Query(query): Query<BudgetQuery>,
) -> Result<Json<Vec<BudgetDto>>, ApiError> {
    get_membership(&state.pool, ledger_id, user.id).await?;
    let ledger = get_ledger(&state.pool, ledger_id).await?;
    let month = query.month.unwrap_or_else(current_month);
    let (from, to) = month_bounds(&month)?;
    let summary = load_summary(&state.pool, ledger_id, &ledger.base_currency, from, to).await?;
    let categories = list_categories(&state.pool, ledger_id).await?;
    let rows: Vec<BudgetRow> = sqlx::query_as("SELECT id, ledger_id, month, category_id, amount_minor, currency, created_at, updated_at FROM budgets WHERE ledger_id = ? AND month = ? ORDER BY CASE WHEN category_id = '' THEN 0 ELSE 1 END, created_at")
        .bind(ledger_id.to_string()).bind(&month).fetch_all(&state.pool).await?;
    let out = rows
        .into_iter()
        .map(|r| {
            let cat_id = if r.category_id.is_empty() {
                None
            } else {
                Uuid::parse_str(&r.category_id).ok()
            };
            let spent = heliya_core::budget_spent(&summary, cat_id);
            let cat_name = cat_id.and_then(|id| {
                categories
                    .iter()
                    .find(|c| c.id == id)
                    .map(|c| c.name.clone())
            });
            BudgetDto {
                id: crate::db::parse_uuid(&r.id),
                month: r.month,
                category_id: cat_id,
                category_name: cat_name,
                amount_minor: r.amount_minor,
                spent_minor: spent,
                currency: r.currency,
                created_at: crate::db::ts_to_dt(r.created_at),
                updated_at: crate::db::ts_to_dt(r.updated_at),
            }
        })
        .collect();
    Ok(Json(out))
}

#[derive(Debug, Deserialize)]
pub struct UpsertBudgetRequest {
    pub month: String,
    pub category_id: Option<Uuid>,
    pub amount_minor: i64,
}

pub async fn upsert_budget(
    State(state): State<AppState>,
    user: AuthUser,
    Path(ledger_id): Path<Uuid>,
    Json(body): Json<UpsertBudgetRequest>,
) -> Result<Json<BudgetDto>, ApiError> {
    require_edit(&state.pool, ledger_id, user.id).await?;
    let ledger = get_ledger(&state.pool, ledger_id).await?;
    if body.amount_minor < 0 {
        return Err(ApiError::invalid_argument("预算金额不能为负数"));
    }
    let (from, to) = month_bounds(&body.month)?;
    if let Some(cat_id) = body.category_id {
        let cat: Category = get_category(&state.pool, ledger_id, cat_id).await?;
        if cat.kind != CategoryKind::Expense {
            return Err(ApiError::invalid_argument("只能为支出分类设置预算"));
        }
        if cat.is_system {
            return Err(ApiError::invalid_argument("系统分类不能设置预算"));
        }
    }
    let cat_key = body.category_id.map(|c| c.to_string()).unwrap_or_default();
    let now = now_ts();
    let id = Uuid::now_v7();
    sqlx::query("INSERT INTO budgets (id, ledger_id, month, category_id, amount_minor, currency, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?) ON CONFLICT(ledger_id, month, category_id) DO UPDATE SET amount_minor = excluded.amount_minor, updated_at = excluded.updated_at")
        .bind(id.to_string()).bind(ledger_id.to_string()).bind(&body.month).bind(&cat_key).bind(body.amount_minor).bind(&ledger.base_currency).bind(now).bind(now).execute(&state.pool).await?;
    let row: BudgetRow = sqlx::query_as("SELECT id, ledger_id, month, category_id, amount_minor, currency, created_at, updated_at FROM budgets WHERE ledger_id = ? AND month = ? AND category_id = ?")
        .bind(ledger_id.to_string()).bind(&body.month).bind(&cat_key).fetch_one(&state.pool).await?;
    audit(&state.pool, ledger_id, Some(user.id), "budget.upserted", "budget", Some(crate::db::parse_uuid(&row.id)), serde_json::json!({ "month": body.month, "category_id": body.category_id, "amount_minor": body.amount_minor })).await?;
    let summary = load_summary(&state.pool, ledger_id, &ledger.base_currency, from, to).await?;
    let categories = list_categories(&state.pool, ledger_id).await?;
    let cat_id = if row.category_id.is_empty() {
        None
    } else {
        Uuid::parse_str(&row.category_id).ok()
    };
    let spent = budget_spent(&summary, cat_id);
    let cat_name = cat_id.and_then(|id| {
        categories
            .iter()
            .find(|c| c.id == id)
            .map(|c| c.name.clone())
    });
    Ok(Json(BudgetDto {
        id: crate::db::parse_uuid(&row.id),
        month: row.month,
        category_id: cat_id,
        category_name: cat_name,
        amount_minor: row.amount_minor,
        spent_minor: spent,
        currency: row.currency,
        created_at: crate::db::ts_to_dt(row.created_at),
        updated_at: crate::db::ts_to_dt(row.updated_at),
    }))
}
