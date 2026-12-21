use axum::body::Bytes;
use axum::extract::{Multipart, Path, Query, State};
use axum::http::header::{CONTENT_DISPOSITION, CONTENT_TYPE};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use chrono::Utc;
use heliya_core::{
    expense_postings, income_postings, refund_postings, CategoryKind, TransactionKind,
};
use heliya_importer::{parse_auto, ImportedKind};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::auth::AuthUser;
use crate::db::{
    audit, get_account, get_ledger, get_membership, insert_transaction, list_accounts,
    list_categories, list_loan_repayments, now_ts, require_audit, require_edit, AppState,
    NewTransaction,
};
use crate::error::ApiError;

const MAX_UPLOAD_BYTES: usize = 20 * 1024 * 1024;

fn dedupe_external_id(source: &str, txn: &heliya_importer::ImportedTransaction) -> String {
    if let Some(id) = txn
        .external_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        return format!("{source}:{id}");
    }
    let mut hasher = Sha256::new();
    hasher.update(source.as_bytes());
    hasher.update(txn.occurred_on.format("%Y-%m-%d").to_string().as_bytes());
    hasher.update(txn.kind.as_str().as_bytes());
    hasher.update(txn.amount_minor.to_le_bytes());
    hasher.update(txn.payee.as_deref().unwrap_or("").as_bytes());
    hasher.update(txn.item.as_deref().unwrap_or("").as_bytes());
    hasher.update(txn.payment_method.as_deref().unwrap_or("").as_bytes());
    format!("{source}:auto:{}", hex::encode(hasher.finalize()))
}

async fn read_upload(
    mut multipart: Multipart,
) -> Result<
    (
        Option<String>,
        Vec<u8>,
        std::collections::HashMap<String, String>,
    ),
    ApiError,
> {
    let mut filename: Option<String> = None;
    let mut file_bytes: Vec<u8> = Vec::new();
    let mut fields: std::collections::HashMap<String, String> = std::collections::HashMap::new();
    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| ApiError::bad_request(format!("上传解析失败: {e}")))?
    {
        let name = field.name().unwrap_or("").to_string();
        if name == "file" {
            filename = field.file_name().map(|s| s.to_string());
            let bytes = field
                .bytes()
                .await
                .map_err(|e| ApiError::bad_request(format!("读取文件失败: {e}")))?;
            if bytes.len() > MAX_UPLOAD_BYTES {
                return Err(ApiError::bad_request("文件过大，最大 20MB"));
            }
            file_bytes = bytes.to_vec();
        } else {
            let value = field
                .text()
                .await
                .map_err(|e| ApiError::bad_request(format!("读取表单字段失败: {e}")))?;
            fields.insert(name, value);
        }
    }
    if file_bytes.is_empty() {
        return Err(ApiError::invalid_argument("缺少上传文件（字段名 file）"));
    }
    Ok((filename, file_bytes, fields))
}

#[derive(Debug, Serialize)]
pub struct PreviewResponse {
    pub source: String,
    pub base_currency: String,
    pub skipped_neutral: usize,
    pub skipped_failed: usize,
    pub warnings: Vec<String>,
    pub rows: Vec<PreviewRow>,
}

#[derive(Debug, Serialize)]
pub struct PreviewRow {
    pub occurred_on: chrono::NaiveDate,
    pub kind: ImportedKind,
    pub amount_minor: i64,
    pub payee: Option<String>,
    pub item: Option<String>,
    pub payment_method: Option<String>,
    pub external_id: Option<String>,
    pub note: Option<String>,
    pub duplicate: bool,
}

pub async fn preview_import(
    State(state): State<AppState>,
    user: AuthUser,
    Path(ledger_id): Path<Uuid>,
    multipart: Multipart,
) -> Result<Json<PreviewResponse>, ApiError> {
    require_edit(&state.pool, ledger_id, user.id).await?;
    let ledger = get_ledger(&state.pool, ledger_id).await?;
    let (filename, bytes, _fields) = read_upload(multipart).await?;
    let bill = parse_auto(filename.as_deref(), &bytes, &ledger.base_currency)
        .map_err(|e| ApiError::invalid_argument(format!("账单解析失败: {e}")))?;
    let mut rows = Vec::with_capacity(bill.transactions.len());
    for t in &bill.transactions {
        let ext = dedupe_external_id(&bill.source, t);
        let existing: Option<(String,)> = sqlx::query_as("SELECT id FROM transactions WHERE ledger_id = ? AND external_id = ? AND voided_at IS NULL LIMIT 1")
            .bind(ledger_id.to_string()).bind(&ext).fetch_optional(&state.pool).await?;
        rows.push(PreviewRow {
            occurred_on: t.occurred_on,
            kind: t.kind,
            amount_minor: t.amount_minor,
            payee: t.payee.clone(),
            item: t.item.clone(),
            payment_method: t.payment_method.clone(),
            external_id: Some(ext),
            note: t.note.clone(),
            duplicate: existing.is_some(),
        });
    }
    Ok(Json(PreviewResponse {
        source: bill.source,
        base_currency: ledger.base_currency,
        skipped_neutral: bill.skipped_neutral,
        skipped_failed: bill.skipped_failed,
        warnings: bill.warnings,
        rows,
    }))
}

#[derive(Debug, Serialize)]
pub struct ImportResult {
    pub source: String,
    pub imported: usize,
    pub skipped_duplicates: usize,
    pub skipped_neutral: usize,
    pub skipped_failed: usize,
    pub warnings: Vec<String>,
}

fn guess_category_id(
    categories: &[heliya_core::Category],
    kind: CategoryKind,
    payee: Option<&str>,
    item: Option<&str>,
    fallback: Option<Uuid>,
) -> Result<Uuid, ApiError> {
    let text = format!("{} {}", payee.unwrap_or(""), item.unwrap_or(""));
    let candidates: Vec<&heliya_core::Category> = categories
        .iter()
        .filter(|c| c.kind == kind && !c.is_system && !c.archived)
        .collect();
    // 1) direct category name contained in merchant/item text
    for c in &candidates {
        if !c.name.is_empty() && text.contains(&c.name) {
            return Ok(c.id);
        }
    }
    // 2) small keyword map for common categories
    let rules: &[(&str, &[&str])] = &[
        (
            "餐饮",
            &[
                "餐",
                "饭",
                "美团",
                "饿了么",
                "肯德基",
                "麦当劳",
                "星巴克",
                "瑞幸",
                "奶茶",
                "咖啡",
                "烧烤",
                "火锅",
                "面馆",
                "食堂",
                "外卖",
            ],
        ),
        (
            "交通",
            &[
                "滴滴",
                "地铁",
                "公交",
                "高铁",
                "铁路",
                "12306",
                "加油",
                "中石化",
                "中石油",
                "停车",
                "出行",
                "打车",
                "单车",
                "机票",
            ],
        ),
        (
            "购物",
            &[
                "淘宝",
                "天猫",
                "京东",
                "拼多多",
                "超市",
                "便利店",
                "商场",
                "盒马",
                "山姆",
                "唯品会",
                "抖音电商",
            ],
        ),
        (
            "居住",
            &[
                "房租", "物业", "水费", "电费", "燃气", "宽带", "链家", "贝壳",
            ],
        ),
        (
            "娱乐",
            &[
                "电影", "游戏", "会员", "视频", "音乐", "ktv", "旅游", "门票",
            ],
        ),
        ("医疗", &["医院", "药房", "药店", "诊所", "挂号", "体检"]),
        ("学习", &["书店", "课程", "学费", "培训", "考试", "图书"]),
        ("工资", &["工资", "薪资", "薪酬", "发薪"]),
        ("红包", &["红包"]),
        ("投资收益", &["收益", "分红", "利息", "基金", "股票"]),
    ];
    for (cat_name, keywords) in rules {
        if candidates.iter().any(|c| c.name == *cat_name)
            && keywords
                .iter()
                .any(|k| text.to_lowercase().contains(&k.to_lowercase()))
        {
            if let Some(c) = candidates.iter().find(|c| c.name == *cat_name) {
                return Ok(c.id);
            }
        }
    }
    if let Some(id) = fallback {
        if candidates.iter().any(|c| c.id == id) {
            return Ok(id);
        }
    }
    // 3) default "其他"/"其他收入"
    let default_name = match kind {
        CategoryKind::Expense => "其他",
        CategoryKind::Income => "其他收入",
    };
    if let Some(c) = candidates.iter().find(|c| c.name == default_name) {
        return Ok(c.id);
    }
    candidates
        .first()
        .map(|c| c.id)
        .ok_or_else(|| ApiError::invalid_argument("账本缺少可用分类，请先创建分类"))
}

pub async fn commit_import(
    State(state): State<AppState>,
    user: AuthUser,
    Path(ledger_id): Path<Uuid>,
    multipart: Multipart,
) -> Result<Json<ImportResult>, ApiError> {
    require_edit(&state.pool, ledger_id, user.id).await?;
    let ledger = get_ledger(&state.pool, ledger_id).await?;
    let (filename, bytes, fields) = read_upload(multipart).await?;
    let account_id = fields
        .get("account_id")
        .and_then(|s| Uuid::parse_str(s).ok())
        .ok_or_else(|| ApiError::invalid_argument("缺少 account_id（导入到哪个账户）"))?;
    let skip_duplicates = fields
        .get("skip_duplicates")
        .map(|s| s != "false" && s != "0")
        .unwrap_or(true);
    let fallback_expense = fields
        .get("default_expense_category_id")
        .and_then(|s| Uuid::parse_str(s).ok());
    let fallback_income = fields
        .get("default_income_category_id")
        .and_then(|s| Uuid::parse_str(s).ok());
    let account = get_account(&state.pool, ledger_id, account_id).await?;
    if account.is_system || account.archived {
        return Err(ApiError::invalid_argument("导入目标账户不可用"));
    }
    if account.kind != heliya_core::AccountKind::Asset {
        return Err(ApiError::invalid_argument(
            "账单只能导入到资产账户（现金/银行卡/电子钱包）",
        ));
    }
    if account.currency != ledger.base_currency {
        return Err(ApiError::invalid_argument("当前版本仅支持账本本位币"));
    }
    let bill = parse_auto(filename.as_deref(), &bytes, &ledger.base_currency)
        .map_err(|e| ApiError::invalid_argument(format!("账单解析失败: {e}")))?;
    let categories = list_categories(&state.pool, ledger_id).await?;
    let _accounts = list_accounts(&state.pool, ledger_id).await?;
    let now = now_ts();
    let mut imported = 0usize;
    let mut skipped_duplicates = 0usize;
    let mut txns_to_insert: Vec<(
        &heliya_importer::ImportedTransaction,
        Uuid,
        Uuid,
        TransactionKind,
        Vec<heliya_core::PostingDraft>,
    )> = Vec::new();
    for t in &bill.transactions {
        let ext = dedupe_external_id(&bill.source, t);
        if skip_duplicates {
            let existing: Option<(String,)> = sqlx::query_as("SELECT id FROM transactions WHERE ledger_id = ? AND external_id = ? AND voided_at IS NULL LIMIT 1")
                .bind(ledger_id.to_string()).bind(&ext).fetch_optional(&state.pool).await?;
            if existing.is_some() {
                skipped_duplicates += 1;
                continue;
            }
        }
        let kind = match t.kind {
            ImportedKind::Expense => CategoryKind::Expense,
            ImportedKind::Income => CategoryKind::Income,
            ImportedKind::Refund => CategoryKind::Expense,
        };
        let fallback = match kind {
            CategoryKind::Expense => fallback_expense,
            CategoryKind::Income => fallback_income,
        };
        let category_id = guess_category_id(
            &categories,
            kind,
            t.payee.as_deref(),
            t.item.as_deref(),
            fallback,
        )?;
        let postings = match t.kind {
            ImportedKind::Expense => expense_postings(
                account.id,
                category_id,
                t.amount_minor,
                &ledger.base_currency,
            )?,
            ImportedKind::Income => income_postings(
                account.id,
                category_id,
                t.amount_minor,
                &ledger.base_currency,
            )?,
            ImportedKind::Refund => refund_postings(
                account.id,
                category_id,
                t.amount_minor,
                &ledger.base_currency,
            )?,
        };
        let txn_kind = match t.kind {
            ImportedKind::Expense => TransactionKind::Expense,
            ImportedKind::Income => TransactionKind::Income,
            ImportedKind::Refund => TransactionKind::Refund,
        };
        txns_to_insert.push((t, category_id, account.id, txn_kind, postings));
        imported += 1;
        let _ = (now, category_id);
    }
    let mut db_tx = state.pool.begin().await?;
    let mut audit_ids = Vec::new();
    for (t, _cat, _acct, txn_kind, postings) in txns_to_insert {
        let ext = dedupe_external_id(&bill.source, t);
        let note = [t.item.clone(), t.note.clone()]
            .into_iter()
            .flatten()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" · ");
        let txn = insert_transaction(
            &mut db_tx,
            NewTransaction {
                ledger_id,
                kind: txn_kind,
                occurred_on: t.occurred_on,
                payee: t.payee.clone(),
                note: if note.is_empty() { None } else { Some(note) },
                source: format!("import:{}", bill.source),
                external_id: Some(ext),
                created_by: Some(user.id),
                loan_id: None,
                reimbursement_id: None,
                postings,
            },
        )
        .await?;
        audit_ids.push(txn.id);
    }
    db_tx.commit().await?;
    audit(&state.pool, ledger_id, Some(user.id), "import.committed", "ledger", Some(ledger_id), serde_json::json!({ "source": bill.source, "imported": imported, "skipped_duplicates": skipped_duplicates, "transaction_ids": audit_ids })).await?;
    Ok(Json(ImportResult {
        source: bill.source,
        imported,
        skipped_duplicates,
        skipped_neutral: bill.skipped_neutral,
        skipped_failed: bill.skipped_failed,
        warnings: bill.warnings,
    }))
}

// ---------------------------------------------------------------------------
// Export
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
pub struct ExportQuery {
    pub format: Option<String>,
}

fn csv_escape(s: &str) -> String {
    if s.contains(',') || s.contains('"') || s.contains('\n') || s.contains('\r') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

pub async fn export_ledger(
    State(state): State<AppState>,
    user: AuthUser,
    Path(ledger_id): Path<Uuid>,
    Query(query): Query<ExportQuery>,
) -> Result<Response, ApiError> {
    get_membership(&state.pool, ledger_id, user.id).await?;
    let ledger = get_ledger(&state.pool, ledger_id).await?;
    let format = query.format.unwrap_or_else(|| "json".to_string());
    if format == "csv" {
        let accounts = list_accounts(&state.pool, ledger_id).await?;
        let categories = list_categories(&state.pool, ledger_id).await?;
        let rows: Vec<crate::db::TransactionRow> = sqlx::query_as("SELECT id, ledger_id, kind, occurred_on, payee, note, source, external_id, created_by, created_at, updated_at, voided_at, loan_id, reimbursement_id FROM transactions WHERE ledger_id = ? AND voided_at IS NULL ORDER BY occurred_on DESC, created_at DESC")
            .bind(ledger_id.to_string()).fetch_all(&state.pool).await?;
        let mut csv = String::from(
            "\u{feff}date,kind,amount_minor,currency,payee,note,accounts,categories,source\n",
        );
        for r in rows {
            let txn: heliya_core::Transaction = r.try_into()?;
            let postings = crate::db::postings_for_transaction(&state.pool, txn.id).await?;
            let mut amount: i64 = 0;
            let mut acct_names = Vec::new();
            let mut cat_names = Vec::new();
            for p in &postings {
                if let Some(aid) = p.account_id {
                    if let Some(a) = accounts.iter().find(|a| a.id == aid) {
                        acct_names.push(a.name.clone());
                    }
                }
                if let Some(cid) = p.category_id {
                    if let Some(c) = categories.iter().find(|c| c.id == cid) {
                        cat_names.push(c.name.clone());
                        amount += match c.kind {
                            CategoryKind::Expense => p.amount_minor,
                            CategoryKind::Income => -p.amount_minor,
                        };
                    }
                }
            }
            if acct_names.len() == 2 && cat_names.is_empty() {
                // transfer: find positive account posting
                if let Some(p) = postings
                    .iter()
                    .find(|p| p.account_id.is_some() && p.amount_minor > 0)
                {
                    amount = p.amount_minor;
                }
            }
            amount = amount.abs();
            let line = format!(
                "{},{},{},{},{},{},{},{},{}\n",
                txn.occurred_on.format("%Y-%m-%d"),
                txn.kind.as_str(),
                amount,
                ledger.base_currency,
                csv_escape(txn.payee.as_deref().unwrap_or("")),
                csv_escape(txn.note.as_deref().unwrap_or("")),
                csv_escape(&acct_names.join(" -> ")),
                csv_escape(&cat_names.join(" / ")),
                csv_escape(&txn.source)
            );
            csv.push_str(&line);
        }
        let disposition = format!("attachment; filename=\"heliya-{}-export.csv\"", ledger_id);
        return Ok((
            StatusCode::OK,
            [
                (CONTENT_TYPE, "text/csv; charset=utf-8"),
                (CONTENT_DISPOSITION, disposition.as_str()),
            ],
            csv,
        )
            .into_response());
    }
    // Full JSON backup
    let accounts = list_accounts(&state.pool, ledger_id).await?;
    let categories = list_categories(&state.pool, ledger_id).await?;
    let txn_rows: Vec<crate::db::TransactionRow> = sqlx::query_as("SELECT id, ledger_id, kind, occurred_on, payee, note, source, external_id, created_by, created_at, updated_at, voided_at, loan_id, reimbursement_id FROM transactions WHERE ledger_id = ? ORDER BY occurred_on, created_at")
        .bind(ledger_id.to_string()).fetch_all(&state.pool).await?;
    let transactions: Vec<heliya_core::Transaction> = txn_rows
        .into_iter()
        .map(heliya_core::Transaction::try_from)
        .collect::<Result<_, _>>()?;
    let p_rows: Vec<crate::db::PostingRow> = sqlx::query_as("SELECT p.id, p.transaction_id, p.account_id, p.category_id, p.amount_minor, p.currency, p.memo FROM postings p JOIN transactions t ON t.id = p.transaction_id WHERE t.ledger_id = ?")
        .bind(ledger_id.to_string()).fetch_all(&state.pool).await?;
    let postings: Vec<heliya_core::Posting> =
        p_rows.into_iter().map(heliya_core::Posting::from).collect();
    let budgets: Vec<crate::db::BudgetRow> = sqlx::query_as("SELECT id, ledger_id, month, category_id, amount_minor, currency, created_at, updated_at FROM budgets WHERE ledger_id = ?")
        .bind(ledger_id.to_string()).fetch_all(&state.pool).await?;
    let budgets: Vec<heliya_core::Budget> =
        budgets.into_iter().map(heliya_core::Budget::from).collect();
    let loan_rows: Vec<crate::db::LoanRow> = sqlx::query_as("SELECT id, ledger_id, direction, counterparty, principal_minor, currency, account_id, system_account_id, interest_rate_bps, start_date, due_date, note, status, created_by, created_at, updated_at FROM loans WHERE ledger_id = ?")
        .bind(ledger_id.to_string()).fetch_all(&state.pool).await?;
    let loans: Vec<heliya_core::Loan> = loan_rows
        .into_iter()
        .map(heliya_core::Loan::try_from)
        .collect::<Result<_, _>>()?;
    let repayments = list_loan_repayments(&state.pool, ledger_id, None).await?;
    let reimb_rows: Vec<crate::db::ReimbursementRow> = sqlx::query_as("SELECT id, ledger_id, title, status, total_minor, currency, note, claim_transaction_id, created_by, approved_by, created_at, updated_at FROM reimbursements WHERE ledger_id = ?")
        .bind(ledger_id.to_string()).fetch_all(&state.pool).await?;
    let mut reimbursements = Vec::new();
    for r in reimb_rows {
        let r: heliya_core::Reimbursement = r.try_into()?;
        let items = crate::db::list_reimbursement_items(&state.pool, r.id).await?;
        let payouts = crate::db::list_reimbursement_payouts(&state.pool, r.id).await?;
        reimbursements
            .push(serde_json::json!({ "reimbursement": r, "items": items, "payouts": payouts }));
    }
    let backup = serde_json::json!({
        "format": "heliya-backup",
        "version": 1,
        "exported_at": Utc::now(),
        "ledger": ledger,
        "accounts": accounts,
        "categories": categories,
        "transactions": transactions,
        "postings": postings,
        "budgets": budgets,
        "loans": loans,
        "loan_repayments": repayments,
        "reimbursements": reimbursements,
        "members": sqlx::query_as::<_, (String, String)>("SELECT u.username, m.role FROM memberships m JOIN users u ON u.id = m.user_id WHERE m.ledger_id = ?").bind(ledger_id.to_string()).fetch_all(&state.pool).await?,
    });
    let filename = format!("heliya-{}-backup.json", ledger_id);
    let disposition = format!("attachment; filename=\"{}\"", filename);
    Ok((
        StatusCode::OK,
        [
            (CONTENT_TYPE, "application/json; charset=utf-8"),
            (CONTENT_DISPOSITION, disposition.as_str()),
        ],
        Json(backup),
    )
        .into_response())
}

// ---------------------------------------------------------------------------
// Audit log
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
pub struct AuditQuery {
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

#[derive(Debug, Serialize)]
pub struct AuditDto {
    pub id: Uuid,
    pub user_id: Option<Uuid>,
    pub action: String,
    pub entity_type: String,
    pub entity_id: Option<Uuid>,
    pub detail: serde_json::Value,
    pub created_at: chrono::DateTime<Utc>,
}

#[allow(clippy::type_complexity)]
pub async fn list_audit(
    State(state): State<AppState>,
    user: AuthUser,
    Path(ledger_id): Path<Uuid>,
    Query(query): Query<AuditQuery>,
) -> Result<Json<Vec<AuditDto>>, ApiError> {
    require_audit(&state.pool, ledger_id, user.id).await?;
    let limit = query.limit.unwrap_or(100).clamp(1, 500);
    let offset = query.offset.unwrap_or(0).max(0);
    let rows: Vec<(String, Option<String>, String, String, Option<String>, Option<String>, i64)> = sqlx::query_as(
        "SELECT id, user_id, action, entity_type, entity_id, detail_json, created_at FROM audit_logs WHERE ledger_id = ? ORDER BY created_at DESC, id DESC LIMIT ? OFFSET ?",
    ).bind(ledger_id.to_string()).bind(limit).bind(offset).fetch_all(&state.pool).await?;
    Ok(Json(
        rows.into_iter()
            .map(
                |(id, user_id, action, entity_type, entity_id, detail, created_at)| AuditDto {
                    id: crate::db::parse_uuid(&id),
                    user_id: user_id.as_deref().and_then(crate::db::opt_uuid),
                    action,
                    entity_type,
                    entity_id: entity_id.as_deref().and_then(crate::db::opt_uuid),
                    detail: detail
                        .and_then(|s| serde_json::from_str(&s).ok())
                        .unwrap_or(serde_json::Value::Null),
                    created_at: crate::db::ts_to_dt(created_at),
                },
            )
            .collect(),
    ))
}

#[allow(dead_code)]
fn _bytes(_b: Bytes) {}
