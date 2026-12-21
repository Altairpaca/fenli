use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::Json;
use chrono::NaiveDate;
use heliya_core::model::system_keys;
use heliya_core::{
    loan_borrow_postings, loan_lend_postings, loan_repayment_postings, AccountKind, Loan,
    LoanDirection, LoanRepayment, LoanStatus, TransactionKind,
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::auth::AuthUser;
use crate::db::{
    audit, ensure_system_account, ensure_system_category, get_account, get_ledger, get_loan,
    get_membership, insert_transaction, list_loan_repayments, now_ts, parse_uuid, require_edit,
    AppState, LoanRepaymentRow, LoanRow, NewTransaction,
};
use crate::error::ApiError;

#[derive(Debug, Serialize)]
pub struct LoanDto {
    #[serde(flatten)]
    pub loan: Loan,
    pub outstanding_principal_minor: i64,
    pub repaid_principal_minor: i64,
    pub repaid_interest_minor: i64,
    pub is_overdue: bool,
    pub repayments: Vec<LoanRepayment>,
}

fn to_dto(loan: Loan, repayments: Vec<LoanRepayment>) -> LoanDto {
    let repaid_principal_minor: i64 = repayments
        .iter()
        .filter(|r| r.loan_id == loan.id)
        .map(|r| r.principal_minor)
        .sum();
    let repaid_interest_minor: i64 = repayments
        .iter()
        .filter(|r| r.loan_id == loan.id)
        .map(|r| r.interest_minor)
        .sum();
    let today = chrono::Utc::now().date_naive();
    let outstanding = loan.outstanding_principal(&repayments);
    let is_overdue = loan.is_overdue(&repayments, today);
    LoanDto {
        loan,
        outstanding_principal_minor: outstanding,
        repaid_principal_minor,
        repaid_interest_minor,
        is_overdue,
        repayments,
    }
}

async fn fetch_loans(state: &AppState, ledger_id: Uuid) -> Result<Vec<Loan>, ApiError> {
    let rows: Vec<LoanRow> = sqlx::query_as("SELECT id, ledger_id, direction, counterparty, principal_minor, currency, account_id, system_account_id, interest_rate_bps, start_date, due_date, note, status, created_by, created_at, updated_at FROM loans WHERE ledger_id = ? ORDER BY CASE status WHEN 'active' THEN 0 ELSE 1 END, created_at DESC")
        .bind(ledger_id.to_string()).fetch_all(&state.pool).await?;
    rows.into_iter().map(Loan::try_from).collect()
}

pub async fn list_loans(
    State(state): State<AppState>,
    user: AuthUser,
    Path(ledger_id): Path<Uuid>,
) -> Result<Json<Vec<LoanDto>>, ApiError> {
    get_membership(&state.pool, ledger_id, user.id).await?;
    let loans = fetch_loans(&state, ledger_id).await?;
    let repayments = list_loan_repayments(&state.pool, ledger_id, None).await?;
    Ok(Json(
        loans
            .into_iter()
            .map(|l| {
                let reps = repayments
                    .iter()
                    .filter(|r| r.loan_id == l.id)
                    .cloned()
                    .collect();
                to_dto(l, reps)
            })
            .collect(),
    ))
}

pub async fn get_loan_detail(
    State(state): State<AppState>,
    user: AuthUser,
    Path((ledger_id, loan_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<LoanDto>, ApiError> {
    get_membership(&state.pool, ledger_id, user.id).await?;
    let loan = get_loan(&state.pool, ledger_id, loan_id).await?;
    let repayments = list_loan_repayments(&state.pool, ledger_id, Some(loan_id)).await?;
    Ok(Json(to_dto(loan, repayments)))
}

#[derive(Debug, Deserialize)]
pub struct CreateLoanRequest {
    pub direction: LoanDirection,
    pub counterparty: String,
    pub principal_minor: i64,
    pub account_id: Uuid,
    pub start_date: Option<NaiveDate>,
    pub due_date: Option<NaiveDate>,
    pub interest_rate_bps: Option<i32>,
    pub note: Option<String>,
}

pub async fn create_loan(
    State(state): State<AppState>,
    user: AuthUser,
    Path(ledger_id): Path<Uuid>,
    Json(body): Json<CreateLoanRequest>,
) -> Result<impl IntoResponse, ApiError> {
    require_edit(&state.pool, ledger_id, user.id).await?;
    let ledger = get_ledger(&state.pool, ledger_id).await?;
    let counterparty = body.counterparty.trim().to_string();
    if counterparty.is_empty() || counterparty.chars().count() > 64 {
        return Err(ApiError::invalid_argument("对方名称需为 1-64 个字符"));
    }
    if body.principal_minor <= 0 {
        return Err(ApiError::invalid_argument("本金必须大于 0"));
    }
    let start_date = body
        .start_date
        .unwrap_or_else(|| chrono::Utc::now().date_naive());
    if let Some(due) = body.due_date {
        if due < start_date {
            return Err(ApiError::invalid_argument("到期日不能早于开始日"));
        }
    }
    let rate = body.interest_rate_bps.unwrap_or(0);
    if !(0..=100_000).contains(&rate) {
        return Err(ApiError::invalid_argument(
            "年利率（基点）应在 0-100000 之间",
        ));
    }
    let account = get_account(&state.pool, ledger_id, body.account_id).await?;
    if account.is_system {
        return Err(ApiError::invalid_argument("不能使用系统账户作为资金账户"));
    }
    if account.archived {
        return Err(ApiError::invalid_argument("资金账户已归档"));
    }
    if account.kind != AccountKind::Asset {
        return Err(ApiError::invalid_argument(
            "借贷资金账户必须是资产账户（现金/银行卡/电子钱包）",
        ));
    }
    if account.currency != ledger.base_currency {
        return Err(ApiError::invalid_argument("当前版本仅支持账本本位币"));
    }
    let (sys_key, kind, postings) = match body.direction {
        LoanDirection::Lending => {
            let sys =
                ensure_system_account(&state.pool, ledger_id, system_keys::LOAN_RECEIVABLE).await?;
            let postings = loan_lend_postings(
                account.id,
                sys.id,
                body.principal_minor,
                &ledger.base_currency,
            )?;
            (sys, TransactionKind::LoanLend, postings)
        }
        LoanDirection::Borrowing => {
            let sys =
                ensure_system_account(&state.pool, ledger_id, system_keys::LOAN_PAYABLE).await?;
            let postings = loan_borrow_postings(
                account.id,
                sys.id,
                body.principal_minor,
                &ledger.base_currency,
            )?;
            (sys, TransactionKind::LoanBorrow, postings)
        }
    };
    let loan_id = Uuid::now_v7();
    let now = now_ts();
    let mut tx = state.pool.begin().await?;
    sqlx::query("INSERT INTO loans (id, ledger_id, direction, counterparty, principal_minor, currency, account_id, system_account_id, interest_rate_bps, start_date, due_date, note, status, created_by, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 'active', ?, ?, ?)")
        .bind(loan_id.to_string()).bind(ledger_id.to_string()).bind(body.direction.as_str()).bind(&counterparty).bind(body.principal_minor).bind(&ledger.base_currency)
        .bind(account.id.to_string()).bind(sys_key.id.to_string()).bind(rate).bind(start_date.format("%Y-%m-%d").to_string()).bind(body.due_date.map(|d| d.format("%Y-%m-%d").to_string())).bind(body.note.as_deref().map(str::trim).filter(|s| !s.is_empty()))
        .bind(user.id.to_string()).bind(now).bind(now).execute(&mut *tx).await?;
    let txn = insert_transaction(
        &mut tx,
        NewTransaction {
            ledger_id,
            kind,
            occurred_on: start_date,
            payee: Some(counterparty.clone()),
            note: body
                .note
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string),
            source: "system".into(),
            external_id: None,
            created_by: Some(user.id),
            loan_id: Some(loan_id),
            reimbursement_id: None,
            postings,
        },
    )
    .await?;
    sqlx::query("UPDATE loans SET updated_at = ?, note = COALESCE(note, '') WHERE id = ?")
        .bind(now)
        .bind(loan_id.to_string())
        .execute(&mut *tx)
        .await?;
    let _ = txn;
    tx.commit().await?;
    audit(&state.pool, ledger_id, Some(user.id), "loan.created", "loan", Some(loan_id), serde_json::json!({ "direction": body.direction.as_str(), "principal_minor": body.principal_minor, "counterparty": counterparty })).await?;
    let loan = get_loan(&state.pool, ledger_id, loan_id).await?;
    Ok((StatusCode::CREATED, Json(to_dto(loan, vec![]))))
}

#[derive(Debug, Deserialize)]
pub struct RepayLoanRequest {
    pub account_id: Uuid,
    pub principal_minor: i64,
    pub interest_minor: Option<i64>,
    pub occurred_on: Option<NaiveDate>,
    pub note: Option<String>,
}

pub async fn repay_loan(
    State(state): State<AppState>,
    user: AuthUser,
    Path((ledger_id, loan_id)): Path<(Uuid, Uuid)>,
    Json(body): Json<RepayLoanRequest>,
) -> Result<Json<LoanDto>, ApiError> {
    require_edit(&state.pool, ledger_id, user.id).await?;
    let ledger = get_ledger(&state.pool, ledger_id).await?;
    let loan = get_loan(&state.pool, ledger_id, loan_id).await?;
    if loan.status != LoanStatus::Active {
        return Err(ApiError::invalid_argument("该借贷已结清或已核销"));
    }
    let repayments_existing = list_loan_repayments(&state.pool, ledger_id, Some(loan_id)).await?;
    let outstanding = loan.outstanding_principal(&repayments_existing);
    let interest = body.interest_minor.unwrap_or(0);
    if body.principal_minor < 0 || interest < 0 {
        return Err(ApiError::invalid_argument("还款金额不能为负数"));
    }
    if body.principal_minor == 0 && interest == 0 {
        return Err(ApiError::invalid_argument("还款本金和利息不能同时为 0"));
    }
    if body.principal_minor > outstanding {
        return Err(ApiError::invalid_argument(format!(
            "偿还本金不能超过剩余本金 {}",
            heliya_core::format_minor(outstanding, &ledger.base_currency)
        )));
    }
    let account = get_account(&state.pool, ledger_id, body.account_id).await?;
    if account.is_system || account.archived {
        return Err(ApiError::invalid_argument("资金账户不可用"));
    }
    if account.kind != AccountKind::Asset {
        return Err(ApiError::invalid_argument("还款资金账户必须是资产账户"));
    }
    if account.currency != ledger.base_currency {
        return Err(ApiError::invalid_argument("当前版本仅支持账本本位币"));
    }
    let interest_key = match loan.direction {
        LoanDirection::Lending => system_keys::INTEREST_INCOME,
        LoanDirection::Borrowing => system_keys::INTEREST_EXPENSE,
    };
    let interest_cat = ensure_system_category(&state.pool, ledger_id, interest_key).await?;
    let postings = loan_repayment_postings(
        loan.direction,
        account.id,
        loan.system_account_id,
        interest_cat.id,
        body.principal_minor,
        interest,
        &ledger.base_currency,
    )?;
    let occurred_on = body
        .occurred_on
        .unwrap_or_else(|| chrono::Utc::now().date_naive());
    let repayment_id = Uuid::now_v7();
    let now = now_ts();
    let mut tx = state.pool.begin().await?;
    let txn = insert_transaction(
        &mut tx,
        NewTransaction {
            ledger_id,
            kind: TransactionKind::LoanRepayment,
            occurred_on,
            payee: Some(loan.counterparty.clone()),
            note: body
                .note
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string),
            source: "system".into(),
            external_id: None,
            created_by: Some(user.id),
            loan_id: Some(loan_id),
            reimbursement_id: None,
            postings,
        },
    )
    .await?;
    sqlx::query("INSERT INTO loan_repayments (id, loan_id, ledger_id, account_id, principal_minor, interest_minor, occurred_on, note, transaction_id, created_by, created_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)")
        .bind(repayment_id.to_string()).bind(loan_id.to_string()).bind(ledger_id.to_string()).bind(account.id.to_string()).bind(body.principal_minor).bind(interest)
        .bind(occurred_on.format("%Y-%m-%d").to_string()).bind(body.note.as_deref().map(str::trim).filter(|s| !s.is_empty())).bind(txn.id.to_string()).bind(user.id.to_string()).bind(now)
        .execute(&mut *tx).await?;
    if outstanding - body.principal_minor == 0 {
        sqlx::query("UPDATE loans SET status = 'settled', updated_at = ? WHERE id = ?")
            .bind(now)
            .bind(loan_id.to_string())
            .execute(&mut *tx)
            .await?;
    } else {
        sqlx::query("UPDATE loans SET updated_at = ? WHERE id = ?")
            .bind(now)
            .bind(loan_id.to_string())
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    audit(&state.pool, ledger_id, Some(user.id), "loan.repaid", "loan", Some(loan_id), serde_json::json!({ "principal_minor": body.principal_minor, "interest_minor": interest, "transaction_id": txn.id })).await?;
    let loan = get_loan(&state.pool, ledger_id, loan_id).await?;
    let repayments = list_loan_repayments(&state.pool, ledger_id, Some(loan_id)).await?;
    Ok(Json(to_dto(loan, repayments)))
}

#[allow(dead_code)]
fn _helper(row: LoanRepaymentRow) -> Result<LoanRepayment, ApiError> {
    LoanRepayment::try_from(row)
}
#[allow(dead_code)]
fn _uuid(s: &str) -> Uuid {
    parse_uuid(s)
}
