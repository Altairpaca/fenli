use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::Json;
use chrono::{NaiveDate, Utc};
use heliya_core::model::system_keys;
use heliya_core::{
    reimbursement_claim_postings, reimbursement_payout_postings, Category, CategoryKind, Posting,
    Reimbursement, ReimbursementItem, ReimbursementPayout, ReimbursementStatus, TransactionKind,
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::auth::AuthUser;
use crate::db::{
    audit, ensure_system_account, get_account, get_ledger, get_membership, get_reimbursement,
    get_transaction, insert_transaction, list_categories, list_reimbursement_items,
    list_reimbursement_payouts, now_ts, parse_uuid, postings_for_transaction, require_approve,
    require_edit, ts_to_dt, AppState, NewTransaction, ReimbursementRow,
};
use crate::error::ApiError;

#[derive(Debug, Serialize)]
pub struct ReimbursementItemDto {
    pub id: Uuid,
    pub transaction_id: Uuid,
    pub category_id: Uuid,
    pub category_name: Option<String>,
    pub amount_minor: i64,
    pub payee: Option<String>,
    pub note: Option<String>,
    pub occurred_on: Option<NaiveDate>,
}

#[derive(Debug, Serialize)]
pub struct ReimbursementDto {
    #[serde(flatten)]
    pub reimbursement: Reimbursement,
    pub paid_minor: i64,
    pub remaining_minor: i64,
    pub items: Vec<ReimbursementItemDto>,
    pub payouts: Vec<ReimbursementPayout>,
}

async fn build_dto(
    state: &AppState,
    ledger_id: Uuid,
    reimb: Reimbursement,
) -> Result<ReimbursementDto, ApiError> {
    let items = list_reimbursement_items(&state.pool, reimb.id).await?;
    let payouts = list_reimbursement_payouts(&state.pool, reimb.id).await?;
    let categories = list_categories(&state.pool, ledger_id).await?;
    let paid: i64 = payouts.iter().map(|p| p.amount_minor).sum();
    let mut item_dtos = Vec::with_capacity(items.len());
    for item in items {
        let (payee, note, occurred_on) =
            match get_transaction(&state.pool, ledger_id, item.transaction_id).await {
                Ok(t) => (t.payee, t.note, Some(t.occurred_on)),
                Err(_) => (None, None, None),
            };
        let category_name = categories
            .iter()
            .find(|c| c.id == item.category_id)
            .map(|c| c.name.clone());
        item_dtos.push(ReimbursementItemDto {
            id: item.id,
            transaction_id: item.transaction_id,
            category_id: item.category_id,
            category_name,
            amount_minor: item.amount_minor,
            payee,
            note,
            occurred_on,
        });
    }
    let remaining = (reimb.total_minor - paid).max(0);
    Ok(ReimbursementDto {
        reimbursement: reimb,
        paid_minor: paid,
        remaining_minor: remaining,
        items: item_dtos,
        payouts,
    })
}

async fn fetch_reimbursements(
    state: &AppState,
    ledger_id: Uuid,
) -> Result<Vec<Reimbursement>, ApiError> {
    let rows: Vec<ReimbursementRow> = sqlx::query_as("SELECT id, ledger_id, title, status, total_minor, currency, note, claim_transaction_id, created_by, approved_by, created_at, updated_at FROM reimbursements WHERE ledger_id = ? ORDER BY created_at DESC")
        .bind(ledger_id.to_string()).fetch_all(&state.pool).await?;
    rows.into_iter().map(Reimbursement::try_from).collect()
}

pub async fn list_reimbursements(
    State(state): State<AppState>,
    user: AuthUser,
    Path(ledger_id): Path<Uuid>,
) -> Result<Json<Vec<ReimbursementDto>>, ApiError> {
    get_membership(&state.pool, ledger_id, user.id).await?;
    let list = fetch_reimbursements(&state, ledger_id).await?;
    let mut out = Vec::with_capacity(list.len());
    for r in list {
        out.push(build_dto(&state, ledger_id, r).await?);
    }
    Ok(Json(out))
}

pub async fn get_reimbursement_detail(
    State(state): State<AppState>,
    user: AuthUser,
    Path((ledger_id, reimb_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<ReimbursementDto>, ApiError> {
    get_membership(&state.pool, ledger_id, user.id).await?;
    let reimb = get_reimbursement(&state.pool, ledger_id, reimb_id).await?;
    Ok(Json(build_dto(&state, ledger_id, reimb).await?))
}

#[derive(Debug, Deserialize)]
pub struct ReimbursementItemRequest {
    pub transaction_id: Uuid,
    pub amount_minor: i64,
}

#[derive(Debug, Deserialize)]
pub struct CreateReimbursementRequest {
    pub title: String,
    pub items: Vec<ReimbursementItemRequest>,
    pub note: Option<String>,
}

struct ResolvedItem {
    transaction_id: Uuid,
    category_id: Uuid,
    amount_minor: i64,
}

async fn resolve_items(
    state: &AppState,
    ledger_id: Uuid,
    items: &[ReimbursementItemRequest],
) -> Result<Vec<ResolvedItem>, ApiError> {
    if items.is_empty() {
        return Err(ApiError::invalid_argument("报销单至少需要一条明细"));
    }
    if items.len() > 200 {
        return Err(ApiError::invalid_argument("报销单明细过多"));
    }
    let categories: Vec<Category> = list_categories(&state.pool, ledger_id).await?;
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        if item.amount_minor <= 0 {
            return Err(ApiError::invalid_argument("报销金额必须大于 0"));
        }
        if !seen.insert(item.transaction_id) {
            return Err(ApiError::invalid_argument(
                "同一笔交易不能在一张报销单中重复出现",
            ));
        }
        let txn = get_transaction(&state.pool, ledger_id, item.transaction_id).await?;
        if txn.is_voided() {
            return Err(ApiError::invalid_argument("已作废的交易不能报销"));
        }
        if txn.kind != TransactionKind::Expense {
            return Err(ApiError::invalid_argument("只有支出交易可以申请报销"));
        }
        let postings: Vec<Posting> = postings_for_transaction(&state.pool, txn.id).await?;
        let mut expense_cat_posts: Vec<(Uuid, i64)> = Vec::new();
        for p in &postings {
            if let Some(cid) = p.category_id {
                if let Some(cat) = categories.iter().find(|c| c.id == cid) {
                    if cat.kind == CategoryKind::Expense && !cat.is_system && p.amount_minor > 0 {
                        expense_cat_posts.push((cid, p.amount_minor));
                    }
                }
            }
        }
        if expense_cat_posts.len() != 1 {
            return Err(ApiError::invalid_argument(
                "暂不支持对拆分/多分类支出交易报销，请先合并为一笔支出",
            ));
        }
        let (category_id, original_amount) = expense_cat_posts[0];
        let (claimed,): (i64,) = sqlx::query_as("SELECT COALESCE(SUM(ri.amount_minor), 0) FROM reimbursement_items ri JOIN reimbursements r ON r.id = ri.reimbursement_id WHERE ri.transaction_id = ? AND r.status IN ('pending', 'approved', 'partially_paid', 'paid')")
            .bind(txn.id.to_string()).fetch_one(&state.pool).await?;
        if claimed + item.amount_minor > original_amount {
            return Err(ApiError::invalid_argument(
                "报销金额超过该笔支出的可报销余额（原支出金额 - 已申请报销金额）",
            ));
        }
        out.push(ResolvedItem {
            transaction_id: txn.id,
            category_id,
            amount_minor: item.amount_minor,
        });
    }
    Ok(out)
}

async fn create_claim_transaction(
    state: &AppState,
    ledger_id: Uuid,
    reimb_id: Uuid,
    title: &str,
    items: &[ResolvedItem],
    user_id: Option<Uuid>,
) -> Result<Uuid, ApiError> {
    let ledger = get_ledger(&state.pool, ledger_id).await?;
    let recv = ensure_system_account(
        &state.pool,
        ledger_id,
        system_keys::REIMBURSEMENT_RECEIVABLE,
    )
    .await?;
    let claims: Vec<(Uuid, i64)> = items
        .iter()
        .map(|i| (i.category_id, i.amount_minor))
        .collect();
    let postings = reimbursement_claim_postings(recv.id, &claims, &ledger.base_currency)?;
    let today = Utc::now().date_naive();
    let mut tx = state.pool.begin().await?;
    let txn = insert_transaction(
        &mut tx,
        NewTransaction {
            ledger_id,
            kind: TransactionKind::ReimbursementClaim,
            occurred_on: today,
            payee: Some(title.to_string()),
            note: Some("报销确认".into()),
            source: "system".into(),
            external_id: None,
            created_by: user_id,
            loan_id: None,
            reimbursement_id: Some(reimb_id),
            postings,
        },
    )
    .await?;
    tx.commit().await?;
    Ok(txn.id)
}

pub async fn create_reimbursement(
    State(state): State<AppState>,
    user: AuthUser,
    Path(ledger_id): Path<Uuid>,
    Json(body): Json<CreateReimbursementRequest>,
) -> Result<impl IntoResponse, ApiError> {
    require_edit(&state.pool, ledger_id, user.id).await?;
    let ledger = get_ledger(&state.pool, ledger_id).await?;
    let title = body.title.trim();
    if title.is_empty() || title.chars().count() > 100 {
        return Err(ApiError::invalid_argument("报销单标题需为 1-100 个字符"));
    }
    let resolved = resolve_items(&state, ledger_id, &body.items).await?;
    let total: i64 = resolved
        .iter()
        .try_fold(0i64, |acc, i| acc.checked_add(i.amount_minor))
        .ok_or_else(|| ApiError::invalid_argument("报销总额溢出"))?;
    let reimb_id = Uuid::now_v7();
    let now = now_ts();
    let member_count: (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM memberships WHERE ledger_id = ?")
            .bind(ledger_id.to_string())
            .fetch_one(&state.pool)
            .await?;
    let auto_approve = member_count.0 == 1;
    let insert_id = reimb_id;
    let mut tx = state.pool.begin().await?;
    sqlx::query("INSERT INTO reimbursements (id, ledger_id, title, status, total_minor, currency, note, created_by, created_at, updated_at) VALUES (?, ?, ?, 'pending', ?, ?, ?, ?, ?, ?)")
        .bind(insert_id.to_string()).bind(ledger_id.to_string()).bind(title).bind(total).bind(&ledger.base_currency).bind(body.note.as_deref().map(str::trim).filter(|s| !s.is_empty()))
        .bind(user.id.to_string()).bind(now).bind(now).execute(&mut *tx).await?;
    for item in &resolved {
        let iid = Uuid::now_v7();
        sqlx::query("INSERT INTO reimbursement_items (id, reimbursement_id, transaction_id, category_id, amount_minor) VALUES (?, ?, ?, ?, ?)")
            .bind(iid.to_string()).bind(reimb_id.to_string()).bind(item.transaction_id.to_string()).bind(item.category_id.to_string()).bind(item.amount_minor)
            .execute(&mut *tx).await?;
    }
    tx.commit().await?;

    if auto_approve {
        let claim_txn_id =
            create_claim_transaction(&state, ledger_id, reimb_id, title, &resolved, Some(user.id))
                .await?;
        sqlx::query("UPDATE reimbursements SET status = 'approved', approved_by = ?, claim_transaction_id = ?, updated_at = ? WHERE id = ?")
            .bind(user.id.to_string()).bind(claim_txn_id.to_string()).bind(now_ts()).bind(reimb_id.to_string()).execute(&state.pool).await?;
    }
    audit(
        &state.pool,
        ledger_id,
        Some(user.id),
        "reimbursement.created",
        "reimbursement",
        Some(reimb_id),
        serde_json::json!({ "title": title, "total_minor": total, "auto_approved": auto_approve }),
    )
    .await?;
    let reimb = get_reimbursement(&state.pool, ledger_id, reimb_id).await?;
    let dto = build_dto(&state, ledger_id, reimb).await?;
    Ok((StatusCode::CREATED, Json(dto)))
}

pub async fn approve_reimbursement(
    State(state): State<AppState>,
    user: AuthUser,
    Path((ledger_id, reimb_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<ReimbursementDto>, ApiError> {
    require_approve(&state.pool, ledger_id, user.id).await?;
    let reimb = get_reimbursement(&state.pool, ledger_id, reimb_id).await?;
    match reimb.status {
        ReimbursementStatus::Approved
        | ReimbursementStatus::PartiallyPaid
        | ReimbursementStatus::Paid => {
            return Ok(Json(build_dto(&state, ledger_id, reimb).await?));
        }
        ReimbursementStatus::Rejected | ReimbursementStatus::Cancelled => {
            return Err(ApiError::conflict("该报销单已驳回或取消，不能再审批"))
        }
        ReimbursementStatus::Pending => {}
    }
    let items = list_reimbursement_items(&state.pool, reimb_id).await?;
    let resolved: Vec<ResolvedItem> = items
        .iter()
        .map(|i| ResolvedItem {
            transaction_id: i.transaction_id,
            category_id: i.category_id,
            amount_minor: i.amount_minor,
        })
        .collect();
    let claim_txn_id = create_claim_transaction(
        &state,
        ledger_id,
        reimb_id,
        &reimb.title,
        &resolved,
        Some(user.id),
    )
    .await?;
    let now = now_ts();
    sqlx::query("UPDATE reimbursements SET status = 'approved', approved_by = ?, claim_transaction_id = ?, updated_at = ? WHERE ledger_id = ? AND id = ?")
        .bind(user.id.to_string()).bind(claim_txn_id.to_string()).bind(now).bind(ledger_id.to_string()).bind(reimb_id.to_string()).execute(&state.pool).await?;
    audit(
        &state.pool,
        ledger_id,
        Some(user.id),
        "reimbursement.approved",
        "reimbursement",
        Some(reimb_id),
        serde_json::json!({ "claim_transaction_id": claim_txn_id }),
    )
    .await?;
    let reimb = get_reimbursement(&state.pool, ledger_id, reimb_id).await?;
    Ok(Json(build_dto(&state, ledger_id, reimb).await?))
}

pub async fn reject_reimbursement(
    State(state): State<AppState>,
    user: AuthUser,
    Path((ledger_id, reimb_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<ReimbursementDto>, ApiError> {
    require_approve(&state.pool, ledger_id, user.id).await?;
    let reimb = get_reimbursement(&state.pool, ledger_id, reimb_id).await?;
    if reimb.status != ReimbursementStatus::Pending {
        return Err(ApiError::conflict("只有待审批的报销单可以驳回"));
    }
    sqlx::query("UPDATE reimbursements SET status = 'rejected', updated_at = ? WHERE ledger_id = ? AND id = ?")
        .bind(now_ts()).bind(ledger_id.to_string()).bind(reimb_id.to_string()).execute(&state.pool).await?;
    audit(
        &state.pool,
        ledger_id,
        Some(user.id),
        "reimbursement.rejected",
        "reimbursement",
        Some(reimb_id),
        serde_json::json!({}),
    )
    .await?;
    let reimb = get_reimbursement(&state.pool, ledger_id, reimb_id).await?;
    Ok(Json(build_dto(&state, ledger_id, reimb).await?))
}

#[derive(Debug, Deserialize)]
pub struct PayoutRequest {
    pub account_id: Uuid,
    pub amount_minor: i64,
    pub occurred_on: Option<NaiveDate>,
    pub note: Option<String>,
}

pub async fn payout_reimbursement(
    State(state): State<AppState>,
    user: AuthUser,
    Path((ledger_id, reimb_id)): Path<(Uuid, Uuid)>,
    Json(body): Json<PayoutRequest>,
) -> Result<Json<ReimbursementDto>, ApiError> {
    require_edit(&state.pool, ledger_id, user.id).await?;
    let ledger = get_ledger(&state.pool, ledger_id).await?;
    let reimb = get_reimbursement(&state.pool, ledger_id, reimb_id).await?;
    if !matches!(
        reimb.status,
        ReimbursementStatus::Approved | ReimbursementStatus::PartiallyPaid
    ) {
        return Err(ApiError::invalid_argument(
            "只有已批准且未结清的报销单可以登记到账",
        ));
    }
    let payouts = list_reimbursement_payouts(&state.pool, reimb_id).await?;
    let paid: i64 = payouts.iter().map(|p| p.amount_minor).sum();
    let remaining = reimb.total_minor - paid;
    if body.amount_minor <= 0 {
        return Err(ApiError::invalid_argument("到账金额必须大于 0"));
    }
    if body.amount_minor > remaining {
        return Err(ApiError::invalid_argument(format!(
            "到账金额不能超过剩余未报销金额 {}",
            heliya_core::format_minor(remaining, &ledger.base_currency)
        )));
    }
    let account = get_account(&state.pool, ledger_id, body.account_id).await?;
    if account.is_system || account.archived {
        return Err(ApiError::invalid_argument("收款账户不可用"));
    }
    if account.kind != heliya_core::AccountKind::Asset {
        return Err(ApiError::invalid_argument(
            "到账账户必须是资产账户（现金/银行卡/电子钱包）",
        ));
    }
    if account.currency != ledger.base_currency {
        return Err(ApiError::invalid_argument("当前版本仅支持账本本位币"));
    }
    let recv = ensure_system_account(
        &state.pool,
        ledger_id,
        system_keys::REIMBURSEMENT_RECEIVABLE,
    )
    .await?;
    let postings = reimbursement_payout_postings(
        account.id,
        recv.id,
        body.amount_minor,
        &ledger.base_currency,
    )?;
    let occurred_on = body.occurred_on.unwrap_or_else(|| Utc::now().date_naive());
    let now = now_ts();
    let payout_id = Uuid::now_v7();
    let new_paid = paid + body.amount_minor;
    let new_status = if new_paid >= reimb.total_minor {
        ReimbursementStatus::Paid
    } else {
        ReimbursementStatus::PartiallyPaid
    };
    let mut tx = state.pool.begin().await?;
    let txn = insert_transaction(
        &mut tx,
        NewTransaction {
            ledger_id,
            kind: TransactionKind::ReimbursementPayout,
            occurred_on,
            payee: Some(reimb.title.clone()),
            note: body
                .note
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string),
            source: "system".into(),
            external_id: None,
            created_by: Some(user.id),
            loan_id: None,
            reimbursement_id: Some(reimb_id),
            postings,
        },
    )
    .await?;
    sqlx::query("INSERT INTO reimbursement_payouts (id, reimbursement_id, account_id, amount_minor, occurred_on, note, transaction_id, created_by, created_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)")
        .bind(payout_id.to_string()).bind(reimb_id.to_string()).bind(account.id.to_string()).bind(body.amount_minor)
        .bind(occurred_on.format("%Y-%m-%d").to_string()).bind(body.note.as_deref().map(str::trim).filter(|s| !s.is_empty()))
        .bind(txn.id.to_string()).bind(user.id.to_string()).bind(now).execute(&mut *tx).await?;
    sqlx::query(
        "UPDATE reimbursements SET status = ?, updated_at = ? WHERE ledger_id = ? AND id = ?",
    )
    .bind(new_status.as_str())
    .bind(now)
    .bind(ledger_id.to_string())
    .bind(reimb_id.to_string())
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    audit(&state.pool, ledger_id, Some(user.id), "reimbursement.payout", "reimbursement", Some(reimb_id), serde_json::json!({ "amount_minor": body.amount_minor, "transaction_id": txn.id, "status": new_status.as_str() })).await?;
    let reimb = get_reimbursement(&state.pool, ledger_id, reimb_id).await?;
    Ok(Json(build_dto(&state, ledger_id, reimb).await?))
}

#[allow(dead_code)]
fn _item(item: ReimbursementItem) -> (Uuid, Uuid, i64) {
    (item.transaction_id, item.category_id, item.amount_minor)
}
#[allow(dead_code)]
fn _uuid(s: &str) -> Uuid {
    parse_uuid(s)
}
#[allow(dead_code)]
fn _dt(ts: i64) -> chrono::DateTime<Utc> {
    ts_to_dt(ts)
}
