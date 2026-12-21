use std::sync::Arc;

use chrono::{DateTime, NaiveDate, Utc};
use heliya_core::{
    default_categories, system_keys, validate_postings, Account, AccountKind, AccountSubtype,
    Budget, Category, CategoryKind, Ledger, Loan, LoanDirection, LoanRepayment, LoanStatus,
    Posting, PostingDraft, Reimbursement, ReimbursementItem, ReimbursementPayout,
    ReimbursementStatus, Role, Transaction, TransactionKind,
};
use serde_json::Value;
use sqlx::{FromRow, SqliteConnection, SqlitePool};
use uuid::Uuid;

use crate::config::Config;
use crate::error::ApiError;

#[derive(Clone)]
pub struct AppState {
    pub pool: SqlitePool,
    pub config: Arc<Config>,
}

pub fn now_ts() -> i64 {
    Utc::now().timestamp()
}

pub fn ts_to_dt(ts: i64) -> DateTime<Utc> {
    DateTime::from_timestamp(ts, 0)
        .unwrap_or_else(|| DateTime::<Utc>::from_timestamp(0, 0).expect("epoch"))
}

pub fn parse_uuid(value: &str) -> Uuid {
    Uuid::parse_str(value).unwrap_or_else(|_| Uuid::nil())
}

pub fn opt_uuid(value: &str) -> Option<Uuid> {
    Uuid::parse_str(value).ok()
}

pub async fn init_pool(db_url: &str, max_connections: u32) -> Result<SqlitePool, ApiError> {
    use sqlx::sqlite::SqliteConnectOptions;
    use std::str::FromStr;
    let options = SqliteConnectOptions::from_str(db_url)
        .map_err(|e| ApiError::internal(format!("无效的数据库地址: {e}")))?
        .create_if_missing(true)
        .foreign_keys(true);
    let pool = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(max_connections.max(1))
        .connect_with(options)
        .await?;
    Ok(pool)
}

pub async fn run_migrations(pool: &SqlitePool) -> Result<(), ApiError> {
    sqlx::migrate!("./migrations").run(pool).await.map_err(|e| {
        tracing::error!(error = %e, "migration failed");
        ApiError::internal(format!("数据库迁移失败: {e}"))
    })
}

// ---------------------------------------------------------------------------
// Row types and conversion into heliya-core models
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, FromRow)]
pub struct UserRow {
    pub id: String,
    pub username: String,
    pub display_name: String,
    pub created_at: i64,
}

#[derive(Debug, Clone, FromRow)]
pub struct LedgerRow {
    pub id: String,
    pub name: String,
    pub base_currency: String,
    pub timezone: String,
    pub archived: i64,
    pub created_at: i64,
    pub updated_at: i64,
}

impl From<LedgerRow> for Ledger {
    fn from(r: LedgerRow) -> Self {
        Self {
            id: parse_uuid(&r.id),
            name: r.name,
            base_currency: r.base_currency,
            timezone: r.timezone,
            archived: r.archived != 0,
            created_at: ts_to_dt(r.created_at),
            updated_at: ts_to_dt(r.updated_at),
        }
    }
}

#[derive(Debug, Clone, FromRow)]
pub struct AccountRow {
    pub id: String,
    pub ledger_id: String,
    pub name: String,
    pub kind: String,
    pub subtype: String,
    pub currency: String,
    pub opening_balance_minor: i64,
    pub is_system: i64,
    pub system_key: Option<String>,
    pub archived: i64,
    pub created_at: i64,
    pub updated_at: i64,
}

impl TryFrom<AccountRow> for Account {
    type Error = ApiError;
    fn try_from(r: AccountRow) -> Result<Self, Self::Error> {
        Ok(Self {
            id: parse_uuid(&r.id),
            ledger_id: parse_uuid(&r.ledger_id),
            name: r.name,
            kind: AccountKind::parse(&r.kind)?,
            subtype: AccountSubtype::parse(&r.subtype)?,
            currency: r.currency,
            opening_balance_minor: r.opening_balance_minor,
            is_system: r.is_system != 0,
            system_key: r.system_key,
            archived: r.archived != 0,
            created_at: ts_to_dt(r.created_at),
            updated_at: ts_to_dt(r.updated_at),
        })
    }
}

#[derive(Debug, Clone, FromRow)]
pub struct CategoryRow {
    pub id: String,
    pub ledger_id: String,
    pub name: String,
    pub kind: String,
    pub parent_id: Option<String>,
    pub icon: Option<String>,
    pub color: Option<String>,
    pub sort_order: i32,
    pub is_system: i64,
    pub system_key: Option<String>,
    pub archived: i64,
    pub created_at: i64,
    pub updated_at: i64,
}

impl TryFrom<CategoryRow> for Category {
    type Error = ApiError;
    fn try_from(r: CategoryRow) -> Result<Self, Self::Error> {
        Ok(Self {
            id: parse_uuid(&r.id),
            ledger_id: parse_uuid(&r.ledger_id),
            name: r.name,
            kind: CategoryKind::parse(&r.kind)?,
            parent_id: r.parent_id.as_deref().and_then(opt_uuid),
            icon: r.icon,
            color: r.color,
            sort_order: r.sort_order,
            is_system: r.is_system != 0,
            system_key: r.system_key,
            archived: r.archived != 0,
            created_at: ts_to_dt(r.created_at),
            updated_at: ts_to_dt(r.updated_at),
        })
    }
}

#[derive(Debug, Clone, FromRow)]
pub struct TransactionRow {
    pub id: String,
    pub ledger_id: String,
    pub kind: String,
    pub occurred_on: String,
    pub payee: Option<String>,
    pub note: Option<String>,
    pub source: String,
    pub external_id: Option<String>,
    pub created_by: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
    pub voided_at: Option<i64>,
    pub loan_id: Option<String>,
    pub reimbursement_id: Option<String>,
}

impl TryFrom<TransactionRow> for Transaction {
    type Error = ApiError;
    fn try_from(r: TransactionRow) -> Result<Self, Self::Error> {
        Ok(Self {
            id: parse_uuid(&r.id),
            ledger_id: parse_uuid(&r.ledger_id),
            kind: TransactionKind::parse(&r.kind)?,
            occurred_on: NaiveDate::parse_from_str(&r.occurred_on, "%Y-%m-%d").map_err(|_| {
                ApiError::internal(format!("invalid transaction date: {}", r.occurred_on))
            })?,
            payee: r.payee,
            note: r.note,
            source: r.source,
            external_id: r.external_id,
            created_by: r.created_by.as_deref().and_then(opt_uuid),
            created_at: ts_to_dt(r.created_at),
            updated_at: ts_to_dt(r.updated_at),
            voided_at: r.voided_at.map(ts_to_dt),
            loan_id: r.loan_id.as_deref().and_then(opt_uuid),
            reimbursement_id: r.reimbursement_id.as_deref().and_then(opt_uuid),
        })
    }
}

#[derive(Debug, Clone, FromRow)]
pub struct PostingRow {
    pub id: String,
    pub transaction_id: String,
    pub account_id: Option<String>,
    pub category_id: Option<String>,
    pub amount_minor: i64,
    pub currency: String,
    pub memo: Option<String>,
}

impl From<PostingRow> for Posting {
    fn from(r: PostingRow) -> Self {
        Self {
            id: parse_uuid(&r.id),
            transaction_id: parse_uuid(&r.transaction_id),
            account_id: r.account_id.as_deref().and_then(opt_uuid),
            category_id: r.category_id.as_deref().and_then(opt_uuid),
            amount_minor: r.amount_minor,
            currency: r.currency,
            memo: r.memo,
        }
    }
}

#[derive(Debug, Clone, FromRow)]
pub struct BudgetRow {
    pub id: String,
    pub ledger_id: String,
    pub month: String,
    pub category_id: String,
    pub amount_minor: i64,
    pub currency: String,
    pub created_at: i64,
    pub updated_at: i64,
}

impl From<BudgetRow> for Budget {
    fn from(r: BudgetRow) -> Self {
        Self {
            id: parse_uuid(&r.id),
            ledger_id: parse_uuid(&r.ledger_id),
            month: r.month,
            category_id: if r.category_id.is_empty() {
                None
            } else {
                opt_uuid(&r.category_id)
            },
            amount_minor: r.amount_minor,
            currency: r.currency,
            created_at: ts_to_dt(r.created_at),
            updated_at: ts_to_dt(r.updated_at),
        }
    }
}

#[derive(Debug, Clone, FromRow)]
pub struct LoanRow {
    pub id: String,
    pub ledger_id: String,
    pub direction: String,
    pub counterparty: String,
    pub principal_minor: i64,
    pub currency: String,
    pub account_id: String,
    pub system_account_id: String,
    pub interest_rate_bps: i32,
    pub start_date: String,
    pub due_date: Option<String>,
    pub note: Option<String>,
    pub status: String,
    pub created_by: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

impl TryFrom<LoanRow> for Loan {
    type Error = ApiError;
    fn try_from(r: LoanRow) -> Result<Self, Self::Error> {
        Ok(Self {
            id: parse_uuid(&r.id),
            ledger_id: parse_uuid(&r.ledger_id),
            direction: LoanDirection::parse(&r.direction)?,
            counterparty: r.counterparty,
            principal_minor: r.principal_minor,
            currency: r.currency,
            account_id: parse_uuid(&r.account_id),
            system_account_id: parse_uuid(&r.system_account_id),
            interest_rate_bps: r.interest_rate_bps,
            start_date: NaiveDate::parse_from_str(&r.start_date, "%Y-%m-%d")
                .map_err(|_| ApiError::internal("invalid loan start date"))?,
            due_date: match r.due_date.as_deref() {
                Some(s) => Some(
                    NaiveDate::parse_from_str(s, "%Y-%m-%d")
                        .map_err(|_| ApiError::internal("invalid loan due date"))?,
                ),
                None => None,
            },
            note: r.note,
            status: LoanStatus::parse(&r.status)?,
            created_by: r.created_by.as_deref().and_then(opt_uuid),
            created_at: ts_to_dt(r.created_at),
            updated_at: ts_to_dt(r.updated_at),
        })
    }
}

#[derive(Debug, Clone, FromRow)]
pub struct LoanRepaymentRow {
    pub id: String,
    pub loan_id: String,
    pub ledger_id: String,
    pub account_id: String,
    pub principal_minor: i64,
    pub interest_minor: i64,
    pub occurred_on: String,
    pub note: Option<String>,
    pub transaction_id: String,
    pub created_by: Option<String>,
    pub created_at: i64,
}

impl TryFrom<LoanRepaymentRow> for LoanRepayment {
    type Error = ApiError;
    fn try_from(r: LoanRepaymentRow) -> Result<Self, Self::Error> {
        Ok(Self {
            id: parse_uuid(&r.id),
            loan_id: parse_uuid(&r.loan_id),
            ledger_id: parse_uuid(&r.ledger_id),
            account_id: parse_uuid(&r.account_id),
            principal_minor: r.principal_minor,
            interest_minor: r.interest_minor,
            occurred_on: NaiveDate::parse_from_str(&r.occurred_on, "%Y-%m-%d")
                .map_err(|_| ApiError::internal("invalid repayment date"))?,
            note: r.note,
            transaction_id: parse_uuid(&r.transaction_id),
            created_by: r.created_by.as_deref().and_then(opt_uuid),
            created_at: ts_to_dt(r.created_at),
        })
    }
}

#[derive(Debug, Clone, FromRow)]
pub struct ReimbursementRow {
    pub id: String,
    pub ledger_id: String,
    pub title: String,
    pub status: String,
    pub total_minor: i64,
    pub currency: String,
    pub note: Option<String>,
    pub claim_transaction_id: Option<String>,
    pub created_by: Option<String>,
    pub approved_by: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

impl TryFrom<ReimbursementRow> for Reimbursement {
    type Error = ApiError;
    fn try_from(r: ReimbursementRow) -> Result<Self, Self::Error> {
        Ok(Self {
            id: parse_uuid(&r.id),
            ledger_id: parse_uuid(&r.ledger_id),
            title: r.title,
            status: ReimbursementStatus::parse(&r.status)?,
            total_minor: r.total_minor,
            currency: r.currency,
            note: r.note,
            claim_transaction_id: r.claim_transaction_id.as_deref().and_then(opt_uuid),
            created_by: r.created_by.as_deref().and_then(opt_uuid),
            approved_by: r.approved_by.as_deref().and_then(opt_uuid),
            created_at: ts_to_dt(r.created_at),
            updated_at: ts_to_dt(r.updated_at),
        })
    }
}

#[derive(Debug, Clone, FromRow)]
pub struct ReimbursementItemRow {
    pub id: String,
    pub reimbursement_id: String,
    pub transaction_id: String,
    pub category_id: String,
    pub amount_minor: i64,
}

impl From<ReimbursementItemRow> for ReimbursementItem {
    fn from(r: ReimbursementItemRow) -> Self {
        Self {
            id: parse_uuid(&r.id),
            reimbursement_id: parse_uuid(&r.reimbursement_id),
            transaction_id: parse_uuid(&r.transaction_id),
            category_id: parse_uuid(&r.category_id),
            amount_minor: r.amount_minor,
        }
    }
}

#[derive(Debug, Clone, FromRow)]
pub struct ReimbursementPayoutRow {
    pub id: String,
    pub reimbursement_id: String,
    pub account_id: String,
    pub amount_minor: i64,
    pub occurred_on: String,
    pub note: Option<String>,
    pub transaction_id: String,
    pub created_by: Option<String>,
    pub created_at: i64,
}

impl TryFrom<ReimbursementPayoutRow> for ReimbursementPayout {
    type Error = ApiError;
    fn try_from(r: ReimbursementPayoutRow) -> Result<Self, Self::Error> {
        Ok(Self {
            id: parse_uuid(&r.id),
            reimbursement_id: parse_uuid(&r.reimbursement_id),
            account_id: parse_uuid(&r.account_id),
            amount_minor: r.amount_minor,
            occurred_on: NaiveDate::parse_from_str(&r.occurred_on, "%Y-%m-%d")
                .map_err(|_| ApiError::internal("invalid payout date"))?,
            note: r.note,
            transaction_id: parse_uuid(&r.transaction_id),
            created_by: r.created_by.as_deref().and_then(opt_uuid),
            created_at: ts_to_dt(r.created_at),
        })
    }
}

// ---------------------------------------------------------------------------
// Shared queries and domain helpers
// ---------------------------------------------------------------------------

pub async fn get_ledger(pool: &SqlitePool, ledger_id: Uuid) -> Result<Ledger, ApiError> {
    let row: Option<LedgerRow> = sqlx::query_as("SELECT id, name, base_currency, timezone, archived, created_at, updated_at FROM ledgers WHERE id = ?")
        .bind(ledger_id.to_string()).fetch_optional(pool).await?;
    Ok(row.ok_or_else(|| ApiError::not_found("账本不存在"))?.into())
}

pub async fn get_membership(
    pool: &SqlitePool,
    ledger_id: Uuid,
    user_id: Uuid,
) -> Result<Role, ApiError> {
    let row: Option<(String,)> =
        sqlx::query_as("SELECT role FROM memberships WHERE ledger_id = ? AND user_id = ?")
            .bind(ledger_id.to_string())
            .bind(user_id.to_string())
            .fetch_optional(pool)
            .await?;
    let (role,) = row.ok_or_else(|| ApiError::not_found("账本不存在或你不是该账本成员"))?;
    Role::parse(&role).map_err(ApiError::from)
}

pub async fn require_edit(
    pool: &SqlitePool,
    ledger_id: Uuid,
    user_id: Uuid,
) -> Result<Role, ApiError> {
    let role = get_membership(pool, ledger_id, user_id).await?;
    if !role.can_edit() {
        return Err(ApiError::forbidden("当前角色没有编辑权限"));
    }
    Ok(role)
}

pub async fn require_approve(
    pool: &SqlitePool,
    ledger_id: Uuid,
    user_id: Uuid,
) -> Result<Role, ApiError> {
    let role = get_membership(pool, ledger_id, user_id).await?;
    if !role.can_approve() {
        return Err(ApiError::forbidden("当前角色没有审批权限"));
    }
    Ok(role)
}

pub async fn require_manage_ledger(
    pool: &SqlitePool,
    ledger_id: Uuid,
    user_id: Uuid,
) -> Result<Role, ApiError> {
    let role = get_membership(pool, ledger_id, user_id).await?;
    if !role.can_manage_ledger() {
        return Err(ApiError::forbidden("需要管理员或所有者权限"));
    }
    Ok(role)
}

pub async fn require_audit(
    pool: &SqlitePool,
    ledger_id: Uuid,
    user_id: Uuid,
) -> Result<Role, ApiError> {
    let role = get_membership(pool, ledger_id, user_id).await?;
    if !role.can_audit() {
        return Err(ApiError::forbidden("需要审计权限"));
    }
    Ok(role)
}

pub async fn list_accounts(pool: &SqlitePool, ledger_id: Uuid) -> Result<Vec<Account>, ApiError> {
    let rows: Vec<AccountRow> = sqlx::query_as("SELECT id, ledger_id, name, kind, subtype, currency, opening_balance_minor, is_system, system_key, archived, created_at, updated_at FROM accounts WHERE ledger_id = ? ORDER BY is_system, archived, created_at")
        .bind(ledger_id.to_string()).fetch_all(pool).await?;
    rows.into_iter().map(Account::try_from).collect()
}

pub async fn list_categories(
    pool: &SqlitePool,
    ledger_id: Uuid,
) -> Result<Vec<Category>, ApiError> {
    let rows: Vec<CategoryRow> = sqlx::query_as("SELECT id, ledger_id, name, kind, parent_id, icon, color, sort_order, is_system, system_key, archived, created_at, updated_at FROM categories WHERE ledger_id = ? ORDER BY kind, sort_order, created_at")
        .bind(ledger_id.to_string()).fetch_all(pool).await?;
    rows.into_iter().map(Category::try_from).collect()
}

pub async fn get_account(
    pool: &SqlitePool,
    ledger_id: Uuid,
    account_id: Uuid,
) -> Result<Account, ApiError> {
    let row: Option<AccountRow> = sqlx::query_as("SELECT id, ledger_id, name, kind, subtype, currency, opening_balance_minor, is_system, system_key, archived, created_at, updated_at FROM accounts WHERE ledger_id = ? AND id = ?")
        .bind(ledger_id.to_string()).bind(account_id.to_string()).fetch_optional(pool).await?;
    Account::try_from(row.ok_or_else(|| ApiError::not_found("账户不存在"))?)
}

pub async fn get_category(
    pool: &SqlitePool,
    ledger_id: Uuid,
    category_id: Uuid,
) -> Result<Category, ApiError> {
    let row: Option<CategoryRow> = sqlx::query_as("SELECT id, ledger_id, name, kind, parent_id, icon, color, sort_order, is_system, system_key, archived, created_at, updated_at FROM categories WHERE ledger_id = ? AND id = ?")
        .bind(ledger_id.to_string()).bind(category_id.to_string()).fetch_optional(pool).await?;
    Category::try_from(row.ok_or_else(|| ApiError::not_found("分类不存在"))?)
}

pub async fn get_transaction(
    pool: &SqlitePool,
    ledger_id: Uuid,
    txn_id: Uuid,
) -> Result<Transaction, ApiError> {
    let row: Option<TransactionRow> = sqlx::query_as("SELECT id, ledger_id, kind, occurred_on, payee, note, source, external_id, created_by, created_at, updated_at, voided_at, loan_id, reimbursement_id FROM transactions WHERE ledger_id = ? AND id = ?")
        .bind(ledger_id.to_string()).bind(txn_id.to_string()).fetch_optional(pool).await?;
    Transaction::try_from(row.ok_or_else(|| ApiError::not_found("交易不存在"))?)
}

pub async fn postings_for_transaction(
    pool: &SqlitePool,
    txn_id: Uuid,
) -> Result<Vec<Posting>, ApiError> {
    let rows: Vec<PostingRow> = sqlx::query_as("SELECT id, transaction_id, account_id, category_id, amount_minor, currency, memo FROM postings WHERE transaction_id = ? ORDER BY rowid")
        .bind(txn_id.to_string()).fetch_all(pool).await?;
    Ok(rows.into_iter().map(Posting::from).collect())
}

pub async fn ensure_system_account(
    pool: &SqlitePool,
    ledger_id: Uuid,
    key: &str,
) -> Result<Account, ApiError> {
    let existing: Option<AccountRow> = sqlx::query_as("SELECT id, ledger_id, name, kind, subtype, currency, opening_balance_minor, is_system, system_key, archived, created_at, updated_at FROM accounts WHERE ledger_id = ? AND system_key = ?")
        .bind(ledger_id.to_string()).bind(key).fetch_optional(pool).await?;
    if let Some(row) = existing {
        return Account::try_from(row);
    }
    let ledger = get_ledger(pool, ledger_id).await?;
    let (name, kind, subtype) = match key {
        system_keys::LOAN_RECEIVABLE => {
            ("应收借出款", AccountKind::Asset, AccountSubtype::Receivable)
        }
        system_keys::LOAN_PAYABLE => (
            "应付借入款",
            AccountKind::Liability,
            AccountSubtype::Payable,
        ),
        system_keys::REIMBURSEMENT_RECEIVABLE => {
            ("报销应收款", AccountKind::Asset, AccountSubtype::Receivable)
        }
        _ => return Err(ApiError::invalid_argument(format!("未知系统账户: {key}"))),
    };
    let id = Uuid::now_v7();
    let now = now_ts();
    sqlx::query("INSERT INTO accounts (id, ledger_id, name, kind, subtype, currency, opening_balance_minor, is_system, system_key, archived, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?, 0, 1, ?, 0, ?, ?)")
        .bind(id.to_string()).bind(ledger_id.to_string()).bind(name).bind(kind.as_str()).bind(subtype.as_str()).bind(&ledger.base_currency).bind(key).bind(now).bind(now)
        .execute(pool).await?;
    get_account(pool, ledger_id, id).await
}

pub async fn ensure_system_category(
    pool: &SqlitePool,
    ledger_id: Uuid,
    key: &str,
) -> Result<Category, ApiError> {
    let existing: Option<CategoryRow> = sqlx::query_as("SELECT id, ledger_id, name, kind, parent_id, icon, color, sort_order, is_system, system_key, archived, created_at, updated_at FROM categories WHERE ledger_id = ? AND system_key = ?")
        .bind(ledger_id.to_string()).bind(key).fetch_optional(pool).await?;
    if let Some(row) = existing {
        return Category::try_from(row);
    }
    let (name, kind) = match key {
        system_keys::INTEREST_INCOME => ("利息收入", CategoryKind::Income),
        system_keys::INTEREST_EXPENSE => ("利息支出", CategoryKind::Expense),
        _ => return Err(ApiError::invalid_argument(format!("未知系统分类: {key}"))),
    };
    let id = Uuid::now_v7();
    let now = now_ts();
    sqlx::query("INSERT INTO categories (id, ledger_id, name, kind, parent_id, icon, color, sort_order, is_system, system_key, archived, created_at, updated_at) VALUES (?, ?, ?, ?, NULL, NULL, NULL, 999, 1, ?, 0, ?, ?)")
        .bind(id.to_string()).bind(ledger_id.to_string()).bind(name).bind(kind.as_str()).bind(key).bind(now).bind(now)
        .execute(pool).await?;
    get_category(pool, ledger_id, id).await
}

/// Seed default categories and a cash account for a newly created ledger.
pub async fn seed_ledger_defaults(
    pool: &SqlitePool,
    ledger_id: Uuid,
    creator_id: Uuid,
) -> Result<(), ApiError> {
    let ledger = get_ledger(pool, ledger_id).await?;
    let now = now_ts();
    for (idx, (name, kind)) in default_categories().iter().enumerate() {
        let id = Uuid::now_v7();
        sqlx::query("INSERT INTO categories (id, ledger_id, name, kind, parent_id, icon, color, sort_order, is_system, system_key, archived, created_at, updated_at) VALUES (?, ?, ?, ?, NULL, NULL, NULL, ?, 0, NULL, 0, ?, ?)")
            .bind(id.to_string()).bind(ledger_id.to_string()).bind(*name).bind(kind.as_str()).bind(idx as i32).bind(now).bind(now)
            .execute(pool).await?;
    }
    let cash_id = Uuid::now_v7();
    sqlx::query("INSERT INTO accounts (id, ledger_id, name, kind, subtype, currency, opening_balance_minor, is_system, system_key, archived, created_at, updated_at) VALUES (?, ?, '现金', 'asset', 'cash', ?, 0, 0, NULL, 0, ?, ?)")
        .bind(cash_id.to_string()).bind(ledger_id.to_string()).bind(&ledger.base_currency).bind(now).bind(now)
        .execute(pool).await?;
    audit(
        pool,
        ledger_id,
        Some(creator_id),
        "ledger.seeded",
        "ledger",
        Some(ledger_id),
        serde_json::json!({}),
    )
    .await?;
    Ok(())
}

pub async fn audit(
    pool: &SqlitePool,
    ledger_id: Uuid,
    user_id: Option<Uuid>,
    action: &str,
    entity_type: &str,
    entity_id: Option<Uuid>,
    detail: Value,
) -> Result<(), ApiError> {
    let id = Uuid::now_v7();
    sqlx::query("INSERT INTO audit_logs (id, ledger_id, user_id, action, entity_type, entity_id, detail_json, created_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?)")
        .bind(id.to_string()).bind(ledger_id.to_string()).bind(user_id.map(|u| u.to_string()))
        .bind(action).bind(entity_type).bind(entity_id.map(|e| e.to_string()))
        .bind(detail.to_string()).bind(now_ts()).execute(pool).await?;
    Ok(())
}

pub struct NewTransaction {
    pub ledger_id: Uuid,
    pub kind: TransactionKind,
    pub occurred_on: NaiveDate,
    pub payee: Option<String>,
    pub note: Option<String>,
    pub source: String,
    pub external_id: Option<String>,
    pub created_by: Option<Uuid>,
    pub loan_id: Option<Uuid>,
    pub reimbursement_id: Option<Uuid>,
    pub postings: Vec<PostingDraft>,
}

pub async fn insert_transaction(
    conn: &mut SqliteConnection,
    new: NewTransaction,
) -> Result<Transaction, ApiError> {
    validate_postings(&new.postings)?;
    let id = Uuid::now_v7();
    let now = now_ts();
    sqlx::query("INSERT INTO transactions (id, ledger_id, kind, occurred_on, payee, note, source, external_id, created_by, created_at, updated_at, voided_at, loan_id, reimbursement_id) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, NULL, ?, ?)")
        .bind(id.to_string()).bind(new.ledger_id.to_string()).bind(new.kind.as_str()).bind(new.occurred_on.format("%Y-%m-%d").to_string())
        .bind(&new.payee).bind(&new.note).bind(&new.source).bind(&new.external_id).bind(new.created_by.map(|u| u.to_string()))
        .bind(now).bind(now).bind(new.loan_id.map(|u| u.to_string())).bind(new.reimbursement_id.map(|u| u.to_string()))
        .execute(&mut *conn).await?;
    for p in &new.postings {
        let pid = Uuid::now_v7();
        sqlx::query("INSERT INTO postings (id, transaction_id, account_id, category_id, amount_minor, currency, memo) VALUES (?, ?, ?, ?, ?, ?, ?)")
            .bind(pid.to_string()).bind(id.to_string()).bind(p.account_id.map(|a| a.to_string())).bind(p.category_id.map(|c| c.to_string()))
            .bind(p.amount_minor).bind(&p.currency).bind(&p.memo).execute(&mut *conn).await?;
    }
    let row: TransactionRow = sqlx::query_as("SELECT id, ledger_id, kind, occurred_on, payee, note, source, external_id, created_by, created_at, updated_at, voided_at, loan_id, reimbursement_id FROM transactions WHERE id = ?")
        .bind(id.to_string()).fetch_one(&mut *conn).await?;
    Transaction::try_from(row)
}

pub async fn replace_transaction_postings(
    conn: &mut SqliteConnection,
    txn_id: Uuid,
    postings: &[PostingDraft],
) -> Result<(), ApiError> {
    validate_postings(postings)?;
    sqlx::query("DELETE FROM postings WHERE transaction_id = ?")
        .bind(txn_id.to_string())
        .execute(&mut *conn)
        .await?;
    for p in postings {
        let pid = Uuid::now_v7();
        sqlx::query("INSERT INTO postings (id, transaction_id, account_id, category_id, amount_minor, currency, memo) VALUES (?, ?, ?, ?, ?, ?, ?)")
            .bind(pid.to_string()).bind(txn_id.to_string()).bind(p.account_id.map(|a| a.to_string())).bind(p.category_id.map(|c| c.to_string()))
            .bind(p.amount_minor).bind(&p.currency).bind(&p.memo).execute(&mut *conn).await?;
    }
    Ok(())
}

pub async fn get_loan(pool: &SqlitePool, ledger_id: Uuid, loan_id: Uuid) -> Result<Loan, ApiError> {
    let row: Option<LoanRow> = sqlx::query_as("SELECT id, ledger_id, direction, counterparty, principal_minor, currency, account_id, system_account_id, interest_rate_bps, start_date, due_date, note, status, created_by, created_at, updated_at FROM loans WHERE ledger_id = ? AND id = ?")
        .bind(ledger_id.to_string()).bind(loan_id.to_string()).fetch_optional(pool).await?;
    Loan::try_from(row.ok_or_else(|| ApiError::not_found("借贷记录不存在"))?)
}

pub async fn list_loan_repayments(
    pool: &SqlitePool,
    ledger_id: Uuid,
    loan_id: Option<Uuid>,
) -> Result<Vec<LoanRepayment>, ApiError> {
    let rows: Vec<LoanRepaymentRow> = match loan_id {
        Some(lid) => sqlx::query_as("SELECT id, loan_id, ledger_id, account_id, principal_minor, interest_minor, occurred_on, note, transaction_id, created_by, created_at FROM loan_repayments WHERE ledger_id = ? AND loan_id = ? ORDER BY occurred_on, created_at")
            .bind(ledger_id.to_string()).bind(lid.to_string()).fetch_all(pool).await?,
        None => sqlx::query_as("SELECT id, loan_id, ledger_id, account_id, principal_minor, interest_minor, occurred_on, note, transaction_id, created_by, created_at FROM loan_repayments WHERE ledger_id = ? ORDER BY occurred_on, created_at")
            .bind(ledger_id.to_string()).fetch_all(pool).await?,
    };
    rows.into_iter().map(LoanRepayment::try_from).collect()
}

pub async fn get_reimbursement(
    pool: &SqlitePool,
    ledger_id: Uuid,
    id: Uuid,
) -> Result<Reimbursement, ApiError> {
    let row: Option<ReimbursementRow> = sqlx::query_as("SELECT id, ledger_id, title, status, total_minor, currency, note, claim_transaction_id, created_by, approved_by, created_at, updated_at FROM reimbursements WHERE ledger_id = ? AND id = ?")
        .bind(ledger_id.to_string()).bind(id.to_string()).fetch_optional(pool).await?;
    Reimbursement::try_from(row.ok_or_else(|| ApiError::not_found("报销单不存在"))?)
}

pub async fn list_reimbursement_items(
    pool: &SqlitePool,
    reimbursement_id: Uuid,
) -> Result<Vec<ReimbursementItem>, ApiError> {
    let rows: Vec<ReimbursementItemRow> = sqlx::query_as("SELECT id, reimbursement_id, transaction_id, category_id, amount_minor FROM reimbursement_items WHERE reimbursement_id = ? ORDER BY id")
        .bind(reimbursement_id.to_string()).fetch_all(pool).await?;
    Ok(rows.into_iter().map(ReimbursementItem::from).collect())
}

pub async fn list_reimbursement_payouts(
    pool: &SqlitePool,
    reimbursement_id: Uuid,
) -> Result<Vec<ReimbursementPayout>, ApiError> {
    let rows: Vec<ReimbursementPayoutRow> = sqlx::query_as("SELECT id, reimbursement_id, account_id, amount_minor, occurred_on, note, transaction_id, created_by, created_at FROM reimbursement_payouts WHERE reimbursement_id = ? ORDER BY occurred_on, created_at")
        .bind(reimbursement_id.to_string()).fetch_all(pool).await?;
    rows.into_iter()
        .map(ReimbursementPayout::try_from)
        .collect()
}
