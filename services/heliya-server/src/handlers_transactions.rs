use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::Json;
use chrono::NaiveDate;
use heliya_core::{
    adjustment_postings, expense_postings, income_postings, refund_postings, transfer_postings,
    validate_postings_against, Account, Category, CategoryKind, Ledger, Posting, PostingDraft,
    Transaction, TransactionKind,
};
use serde::{Deserialize, Serialize};
use sqlx::{QueryBuilder, Sqlite};
use uuid::Uuid;

use crate::auth::AuthUser;
use crate::db::{
    audit, get_account, get_category, get_ledger, get_transaction, insert_transaction,
    list_accounts, list_categories, now_ts, postings_for_transaction, replace_transaction_postings,
    require_edit, AppState, NewTransaction, TransactionRow,
};
use crate::error::ApiError;

#[derive(Debug, Serialize)]
pub struct TransactionDto {
    #[serde(flatten)]
    pub transaction: Transaction,
    pub postings: Vec<Posting>,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SimpleTxnRequest {
    Expense {
        account_id: Uuid,
        category_id: Uuid,
        amount_minor: i64,
        occurred_on: Option<NaiveDate>,
        payee: Option<String>,
        note: Option<String>,
    },
    Income {
        account_id: Uuid,
        category_id: Uuid,
        amount_minor: i64,
        occurred_on: Option<NaiveDate>,
        payee: Option<String>,
        note: Option<String>,
    },
    Transfer {
        from_account_id: Uuid,
        to_account_id: Uuid,
        amount_minor: i64,
        occurred_on: Option<NaiveDate>,
        note: Option<String>,
    },
    Refund {
        account_id: Uuid,
        category_id: Uuid,
        amount_minor: i64,
        occurred_on: Option<NaiveDate>,
        payee: Option<String>,
        note: Option<String>,
    },
    Adjustment {
        account_id: Uuid,
        category_id: Uuid,
        amount_minor: i64,
        occurred_on: Option<NaiveDate>,
        note: Option<String>,
    },
}

struct SimpleSpec {
    kind: TransactionKind,
    account_id: Uuid,
    second_account_id: Option<Uuid>,
    category_id: Option<Uuid>,
    amount_minor: i64,
    occurred_on: Option<NaiveDate>,
    payee: Option<String>,
    note: Option<String>,
}

impl SimpleTxnRequest {
    fn into_spec(self) -> SimpleSpec {
        match self {
            Self::Expense {
                account_id,
                category_id,
                amount_minor,
                occurred_on,
                payee,
                note,
            } => SimpleSpec {
                kind: TransactionKind::Expense,
                account_id,
                second_account_id: None,
                category_id: Some(category_id),
                amount_minor,
                occurred_on,
                payee,
                note,
            },
            Self::Income {
                account_id,
                category_id,
                amount_minor,
                occurred_on,
                payee,
                note,
            } => SimpleSpec {
                kind: TransactionKind::Income,
                account_id,
                second_account_id: None,
                category_id: Some(category_id),
                amount_minor,
                occurred_on,
                payee,
                note,
            },
            Self::Transfer {
                from_account_id,
                to_account_id,
                amount_minor,
                occurred_on,
                note,
            } => SimpleSpec {
                kind: TransactionKind::Transfer,
                account_id: from_account_id,
                second_account_id: Some(to_account_id),
                category_id: None,
                amount_minor,
                occurred_on,
                payee: None,
                note,
            },
            Self::Refund {
                account_id,
                category_id,
                amount_minor,
                occurred_on,
                payee,
                note,
            } => SimpleSpec {
                kind: TransactionKind::Refund,
                account_id,
                second_account_id: None,
                category_id: Some(category_id),
                amount_minor,
                occurred_on,
                payee,
                note,
            },
            Self::Adjustment {
                account_id,
                category_id,
                amount_minor,
                occurred_on,
                note,
            } => SimpleSpec {
                kind: TransactionKind::Adjustment,
                account_id,
                second_account_id: None,
                category_id: Some(category_id),
                amount_minor,
                occurred_on,
                payee: None,
                note,
            },
        }
    }
}

async fn build_simple_postings(
    state: &AppState,
    ledger: &Ledger,
    spec: &SimpleSpec,
) -> Result<Vec<PostingDraft>, ApiError> {
    let accounts: Vec<Account> = list_accounts(&state.pool, ledger.id).await?;
    let categories: Vec<Category> = list_categories(&state.pool, ledger.id).await?;
    let ensure_usable = |acct: &Account| -> Result<(), ApiError> {
        if acct.is_system {
            return Err(ApiError::invalid_argument("不能直接使用系统账户记账"));
        }
        if acct.archived {
            return Err(ApiError::invalid_argument(format!(
                "账户「{}」已归档",
                acct.name
            )));
        }
        if acct.currency != ledger.base_currency {
            return Err(ApiError::invalid_argument("当前版本仅支持账本本位币账户"));
        }
        Ok(())
    };
    let acct = accounts
        .iter()
        .find(|a| a.id == spec.account_id)
        .ok_or_else(|| ApiError::not_found("账户不存在"))?;
    ensure_usable(acct)?;
    let currency = &ledger.base_currency;
    let postings = match spec.kind {
        TransactionKind::Expense | TransactionKind::Refund | TransactionKind::Income => {
            let cat = categories
                .iter()
                .find(|c| Some(c.id) == spec.category_id)
                .ok_or_else(|| ApiError::not_found("分类不存在"))?;
            if cat.is_system {
                return Err(ApiError::invalid_argument("系统分类不能用于手动记账"));
            }
            if cat.archived {
                return Err(ApiError::invalid_argument(format!(
                    "分类「{}」已归档",
                    cat.name
                )));
            }
            match spec.kind {
                TransactionKind::Expense => {
                    if cat.kind != CategoryKind::Expense {
                        return Err(ApiError::invalid_argument("支出必须选择支出分类"));
                    }
                    expense_postings(acct.id, cat.id, spec.amount_minor, currency)?
                }
                TransactionKind::Refund => {
                    if cat.kind != CategoryKind::Expense {
                        return Err(ApiError::invalid_argument("退款必须选择原支出分类"));
                    }
                    refund_postings(acct.id, cat.id, spec.amount_minor, currency)?
                }
                TransactionKind::Income => {
                    if cat.kind != CategoryKind::Income {
                        return Err(ApiError::invalid_argument("收入必须选择收入分类"));
                    }
                    income_postings(acct.id, cat.id, spec.amount_minor, currency)?
                }
                _ => unreachable!(),
            }
        }
        TransactionKind::Transfer => {
            let to_id = spec
                .second_account_id
                .ok_or_else(|| ApiError::invalid_argument("缺少转入账户"))?;
            let to = accounts
                .iter()
                .find(|a| a.id == to_id)
                .ok_or_else(|| ApiError::not_found("转入账户不存在"))?;
            ensure_usable(to)?;
            transfer_postings(acct.id, to.id, spec.amount_minor, currency)?
        }
        TransactionKind::Adjustment => {
            let cat = categories
                .iter()
                .find(|c| Some(c.id) == spec.category_id)
                .ok_or_else(|| ApiError::not_found("调整分类不存在"))?;
            if cat.is_system {
                return Err(ApiError::invalid_argument("系统分类不能用于余额调整"));
            }
            adjustment_postings(acct.id, cat.id, spec.amount_minor, currency)?
        }
        _ => return Err(ApiError::invalid_argument("不支持的交易类型")),
    };
    validate_postings_against(&postings, &accounts, &categories, currency)?;
    Ok(postings)
}

fn clean_opt(v: Option<String>) -> Option<String> {
    v.map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

pub async fn create_transaction(
    State(state): State<AppState>,
    user: AuthUser,
    Path(ledger_id): Path<Uuid>,
    Json(body): Json<SimpleTxnRequest>,
) -> Result<impl IntoResponse, ApiError> {
    require_edit(&state.pool, ledger_id, user.id).await?;
    let ledger = get_ledger(&state.pool, ledger_id).await?;
    let spec = body.into_spec();
    let postings = build_simple_postings(&state, &ledger, &spec).await?;
    let occurred_on = spec
        .occurred_on
        .unwrap_or_else(|| chrono::Utc::now().date_naive());
    let mut tx = state.pool.begin().await?;
    let txn = insert_transaction(
        &mut tx,
        NewTransaction {
            ledger_id,
            kind: spec.kind,
            occurred_on,
            payee: clean_opt(spec.payee),
            note: clean_opt(spec.note),
            source: "manual".into(),
            external_id: None,
            created_by: Some(user.id),
            loan_id: None,
            reimbursement_id: None,
            postings,
        },
    )
    .await?;
    tx.commit().await?;
    audit(&state.pool, ledger_id, Some(user.id), "transaction.created", "transaction", Some(txn.id), serde_json::json!({ "kind": txn.kind.as_str(), "amount_minor": spec.amount_minor, "occurred_on": txn.occurred_on.to_string() })).await?;
    let postings = postings_for_transaction(&state.pool, txn.id).await?;
    Ok((
        StatusCode::CREATED,
        Json(TransactionDto {
            transaction: txn,
            postings,
        }),
    ))
}

#[derive(Debug, Deserialize)]
pub struct TransactionListQuery {
    pub from: Option<String>,
    pub to: Option<String>,
    pub account_id: Option<Uuid>,
    pub category_id: Option<Uuid>,
    pub kind: Option<String>,
    pub q: Option<String>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
    pub include_voided: Option<bool>,
}

pub async fn list_transactions(
    State(state): State<AppState>,
    user: AuthUser,
    Path(ledger_id): Path<Uuid>,
    Query(query): Query<TransactionListQuery>,
) -> Result<Json<Vec<TransactionDto>>, ApiError> {
    crate::db::get_membership(&state.pool, ledger_id, user.id).await?;
    let mut qb: QueryBuilder<Sqlite> = QueryBuilder::new("SELECT id, ledger_id, kind, occurred_on, payee, note, source, external_id, created_by, created_at, updated_at, voided_at, loan_id, reimbursement_id FROM transactions WHERE ledger_id = ");
    qb.push_bind(ledger_id.to_string());
    if let Some(from) = query.from.as_deref() {
        let d = NaiveDate::parse_from_str(from, "%Y-%m-%d")
            .map_err(|_| ApiError::invalid_argument("from 日期格式应为 YYYY-MM-DD"))?;
        qb.push(" AND occurred_on >= ")
            .push_bind(d.format("%Y-%m-%d").to_string());
    }
    if let Some(to) = query.to.as_deref() {
        let d = NaiveDate::parse_from_str(to, "%Y-%m-%d")
            .map_err(|_| ApiError::invalid_argument("to 日期格式应为 YYYY-MM-DD"))?;
        qb.push(" AND occurred_on <= ")
            .push_bind(d.format("%Y-%m-%d").to_string());
    }
    if let Some(kind) = query.kind.as_deref() {
        let k = TransactionKind::parse(kind)?;
        qb.push(" AND kind = ").push_bind(k.as_str());
    }
    if let Some(account_id) = query.account_id {
        qb.push(" AND EXISTS (SELECT 1 FROM postings p WHERE p.transaction_id = transactions.id AND p.account_id = ").push_bind(account_id.to_string()).push(")");
    }
    if let Some(category_id) = query.category_id {
        qb.push(" AND EXISTS (SELECT 1 FROM postings p WHERE p.transaction_id = transactions.id AND p.category_id = ").push_bind(category_id.to_string()).push(")");
    }
    if let Some(q) = query.q.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        let pattern = format!("%{}%", q.replace('%', "\\%").replace('_', "\\_"));
        qb.push(" AND (COALESCE(payee, '') LIKE ")
            .push_bind(pattern.clone())
            .push(" ESCAPE '\\' OR COALESCE(note, '') LIKE ")
            .push_bind(pattern.clone())
            .push(" ESCAPE '\\')");
    }
    if !query.include_voided.unwrap_or(false) {
        qb.push(" AND voided_at IS NULL");
    }
    let limit = query.limit.unwrap_or(100).clamp(1, 500);
    let offset = query.offset.unwrap_or(0).max(0);
    qb.push(" ORDER BY occurred_on DESC, created_at DESC, id DESC LIMIT ")
        .push_bind(limit)
        .push(" OFFSET ")
        .push_bind(offset);
    let rows: Vec<TransactionRow> = qb.build_query_as().fetch_all(&state.pool).await?;
    let txns: Vec<Transaction> = rows
        .into_iter()
        .map(Transaction::try_from)
        .collect::<Result<_, _>>()?;
    let postings_map =
        fetch_postings_for_txns(&state.pool, &txns.iter().map(|t| t.id).collect::<Vec<_>>())
            .await?;
    let out = txns
        .into_iter()
        .map(|t| {
            let postings = postings_map.get(&t.id).cloned().unwrap_or_default();
            TransactionDto {
                transaction: t,
                postings,
            }
        })
        .collect();
    Ok(Json(out))
}

pub async fn fetch_postings_for_txns(
    pool: &sqlx::SqlitePool,
    txn_ids: &[Uuid],
) -> Result<std::collections::HashMap<Uuid, Vec<Posting>>, ApiError> {
    let mut map: std::collections::HashMap<Uuid, Vec<Posting>> = std::collections::HashMap::new();
    if txn_ids.is_empty() {
        return Ok(map);
    }
    let mut qb: QueryBuilder<Sqlite> = QueryBuilder::new("SELECT id, transaction_id, account_id, category_id, amount_minor, currency, memo FROM postings WHERE transaction_id IN (");
    let mut sep = qb.separated(", ");
    for id in txn_ids {
        sep.push_bind(id.to_string());
    }
    qb.push(") ORDER BY rowid");
    let rows: Vec<crate::db::PostingRow> = qb.build_query_as().fetch_all(pool).await?;
    for row in rows {
        let p = Posting::from(row);
        map.entry(p.transaction_id).or_default().push(p);
    }
    Ok(map)
}

pub async fn get_transaction_detail(
    State(state): State<AppState>,
    user: AuthUser,
    Path((ledger_id, txn_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<TransactionDto>, ApiError> {
    crate::db::get_membership(&state.pool, ledger_id, user.id).await?;
    let txn = get_transaction(&state.pool, ledger_id, txn_id).await?;
    let postings = postings_for_transaction(&state.pool, txn_id).await?;
    Ok(Json(TransactionDto {
        transaction: txn,
        postings,
    }))
}

pub async fn update_transaction(
    State(state): State<AppState>,
    user: AuthUser,
    Path((ledger_id, txn_id)): Path<(Uuid, Uuid)>,
    Json(body): Json<SimpleTxnRequest>,
) -> Result<Json<TransactionDto>, ApiError> {
    require_edit(&state.pool, ledger_id, user.id).await?;
    let existing = get_transaction(&state.pool, ledger_id, txn_id).await?;
    if !existing.kind.is_simple() {
        return Err(ApiError::invalid_argument(
            "借贷/报销生成的系统交易请在对应模块中处理，不能直接编辑",
        ));
    }
    if existing.is_voided() {
        return Err(ApiError::invalid_argument("已作废的交易不能编辑"));
    }
    let ledger = get_ledger(&state.pool, ledger_id).await?;
    let spec = body.into_spec();
    let postings = build_simple_postings(&state, &ledger, &spec).await?;
    let occurred_on = spec.occurred_on.unwrap_or(existing.occurred_on);
    let now = now_ts();
    let mut tx = state.pool.begin().await?;
    sqlx::query("UPDATE transactions SET kind = ?, occurred_on = ?, payee = ?, note = ?, updated_at = ? WHERE ledger_id = ? AND id = ?")
        .bind(spec.kind.as_str()).bind(occurred_on.format("%Y-%m-%d").to_string()).bind(clean_opt(spec.payee)).bind(clean_opt(spec.note)).bind(now)
        .bind(ledger_id.to_string()).bind(txn_id.to_string()).execute(&mut *tx).await?;
    replace_transaction_postings(&mut tx, txn_id, &postings).await?;
    tx.commit().await?;
    audit(
        &state.pool,
        ledger_id,
        Some(user.id),
        "transaction.updated",
        "transaction",
        Some(txn_id),
        serde_json::json!({ "kind": spec.kind.as_str(), "amount_minor": spec.amount_minor }),
    )
    .await?;
    let txn = get_transaction(&state.pool, ledger_id, txn_id).await?;
    let postings = postings_for_transaction(&state.pool, txn_id).await?;
    Ok(Json(TransactionDto {
        transaction: txn,
        postings,
    }))
}

pub async fn void_transaction(
    State(state): State<AppState>,
    user: AuthUser,
    Path((ledger_id, txn_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<TransactionDto>, ApiError> {
    require_edit(&state.pool, ledger_id, user.id).await?;
    let existing = get_transaction(&state.pool, ledger_id, txn_id).await?;
    if !existing.kind.is_simple() {
        return Err(ApiError::invalid_argument(
            "借贷/报销生成的系统交易不能直接删除",
        ));
    }
    let active_claim: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM reimbursement_items ri JOIN reimbursements r ON r.id = ri.reimbursement_id WHERE ri.transaction_id = ? AND r.status IN ('pending', 'approved', 'partially_paid', 'paid')")
        .bind(txn_id.to_string()).fetch_one(&state.pool).await?;
    if active_claim.0 > 0 {
        return Err(ApiError::conflict("该交易已被报销单引用，不能作废"));
    }
    if !existing.is_voided() {
        let now = now_ts();
        sqlx::query(
            "UPDATE transactions SET voided_at = ?, updated_at = ? WHERE ledger_id = ? AND id = ?",
        )
        .bind(now)
        .bind(now)
        .bind(ledger_id.to_string())
        .bind(txn_id.to_string())
        .execute(&state.pool)
        .await?;
        audit(
            &state.pool,
            ledger_id,
            Some(user.id),
            "transaction.voided",
            "transaction",
            Some(txn_id),
            serde_json::json!({ "kind": existing.kind.as_str() }),
        )
        .await?;
    }
    let txn = get_transaction(&state.pool, ledger_id, txn_id).await?;
    let postings = postings_for_transaction(&state.pool, txn_id).await?;
    Ok(Json(TransactionDto {
        transaction: txn,
        postings,
    }))
}

#[allow(dead_code)]
async fn _account_exists(
    state: &AppState,
    ledger_id: Uuid,
    account_id: Uuid,
) -> Result<Account, ApiError> {
    get_account(&state.pool, ledger_id, account_id).await
}

#[allow(dead_code)]
async fn _category_exists(
    state: &AppState,
    ledger_id: Uuid,
    category_id: Uuid,
) -> Result<Category, ApiError> {
    get_category(&state.pool, ledger_id, category_id).await
}
