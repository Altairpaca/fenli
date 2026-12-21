use axum::http::{header, Method, Request, StatusCode};
use axum::Router;
use chrono::{Datelike, Utc};
use heliya_server::{build_router, test_state};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tower::ServiceExt;
use uuid::Uuid;

async fn call(
    app: &Router,
    method: Method,
    uri: &str,
    token: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(t) = token {
        builder = builder.header(header::AUTHORIZATION, format!("Bearer {t}"));
    }
    let request = match body {
        Some(b) => builder
            .header(header::CONTENT_TYPE, "application/json")
            .body(axum::body::Body::from(b.to_string()))
            .unwrap(),
        None => builder.body(axum::body::Body::empty()).unwrap(),
    };
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let value: Value = serde_json::from_slice(&bytes)
        .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&bytes).to_string()));
    (status, value)
}

async fn call_raw(
    app: &Router,
    method: Method,
    uri: &str,
    token: Option<&str>,
    content_type: &str,
    body: Vec<u8>,
) -> (StatusCode, Vec<u8>) {
    let mut builder = Request::builder()
        .method(method)
        .uri(uri)
        .header(header::CONTENT_TYPE, content_type);
    if let Some(t) = token {
        builder = builder.header(header::AUTHORIZATION, format!("Bearer {t}"));
    }
    let request = builder.body(axum::body::Body::from(body)).unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = response
        .into_body()
        .collect()
        .await
        .unwrap()
        .to_bytes()
        .to_vec();
    (status, bytes)
}

async fn register(app: &Router, username: &str) -> (String, Uuid) {
    let (status, body) = call(app, Method::POST, "/api/v1/auth/register", None, Some(json!({ "username": username, "password": "password123", "display_name": format!("{username} display") }))).await;
    assert_eq!(status, StatusCode::OK, "register failed: {body}");
    (
        body["token"].as_str().unwrap().to_string(),
        Uuid::parse_str(body["user"]["id"].as_str().unwrap()).unwrap(),
    )
}

fn month_range() -> (String, String, String) {
    let today = Utc::now().date_naive();
    let month = format!("{:04}-{:02}", today.year(), today.month());
    let from = format!("{month}-01");
    let next = if today.month() == 12 {
        chrono::NaiveDate::from_ymd_opt(today.year() + 1, 1, 1).unwrap()
    } else {
        chrono::NaiveDate::from_ymd_opt(today.year(), today.month() + 1, 1).unwrap()
    };
    let to = (next - chrono::Duration::days(1))
        .format("%Y-%m-%d")
        .to_string();
    (month, from, to)
}

#[tokio::test]
async fn auth_and_health_flow() {
    let app = build_router(test_state().await);
    let (status, body) = call(&app, Method::GET, "/health", None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["status"], "ok");
    // unknown api route is JSON 404
    let (status, body) = call(&app, Method::GET, "/api/v1/nope", None, None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body["error"]["code"], "not_found");

    let (token, user_id) = register(&app, "alice").await;
    let (status, _) = call(
        &app,
        Method::POST,
        "/api/v1/auth/register",
        None,
        Some(json!({ "username": "alice", "password": "password123" })),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    let (status, _) = call(
        &app,
        Method::POST,
        "/api/v1/auth/login",
        None,
        Some(json!({ "username": "alice", "password": "wrongpass" })),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, body) = call(
        &app,
        Method::POST,
        "/api/v1/auth/login",
        None,
        Some(json!({ "username": "alice", "password": "password123" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["user"]["username"], "alice");
    let token2 = body["token"].as_str().unwrap().to_string();
    let (status, body) = call(&app, Method::GET, "/api/v1/auth/me", Some(&token2), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["id"], user_id.to_string());
    let (status, _) = call(
        &app,
        Method::POST,
        "/api/v1/auth/logout",
        Some(&token2),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = call(&app, Method::GET, "/api/v1/auth/me", Some(&token2), None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, _) = call(&app, Method::GET, "/api/v1/ledgers", Some(&token), None).await;
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn full_bookkeeping_roles_loans_reimbursements_flow() {
    let app = build_router(test_state().await);
    let (alice, alice_id) = register(&app, "alice").await;
    let (bob, bob_id) = register(&app, "bob").await;
    let (month, from, to) = month_range();

    // create ledger
    let (status, ledger) = call(
        &app,
        Method::POST,
        "/api/v1/ledgers",
        Some(&alice),
        Some(json!({ "name": "家庭账本", "base_currency": "CNY" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{ledger}");
    let ledger_id = ledger["id"].as_str().unwrap().to_string();
    let base = format!("/api/v1/ledgers/{ledger_id}");
    assert_eq!(ledger["role"], "owner");

    // defaults seeded
    let (_, accounts) = call(
        &app,
        Method::GET,
        &format!("{base}/accounts"),
        Some(&alice),
        None,
    )
    .await;
    assert!(accounts
        .as_array()
        .unwrap()
        .iter()
        .any(|a| a["name"] == "现金"));
    let cash_id = accounts
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["name"] == "现金")
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let (_, categories) = call(
        &app,
        Method::GET,
        &format!("{base}/categories"),
        Some(&alice),
        None,
    )
    .await;
    let cats = categories.as_array().unwrap();
    assert!(cats.len() >= 15);
    let food_id = cats.iter().find(|c| c["name"] == "餐饮").unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let salary_id = cats.iter().find(|c| c["name"] == "工资").unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let refund_food_id = food_id.clone();

    // create bank account
    let (status, bank) = call(
        &app,
        Method::POST,
        &format!("{base}/accounts"),
        Some(&alice),
        Some(json!({ "name": "招商银行卡", "subtype": "debit_card", "opening_balance_minor": 0 })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{bank}");
    let bank_id = bank["id"].as_str().unwrap().to_string();
    let (status, cc) = call(
        &app,
        Method::POST,
        &format!("{base}/accounts"),
        Some(&alice),
        Some(
            json!({ "name": "信用卡", "subtype": "credit_card", "opening_balance_minor": -50000 }),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(cc["kind"], "liability");

    // expense, refund, income, transfer
    let d1 = format!("{month}-01");
    let d2 = format!("{month}-02");
    let d3 = format!("{month}-03");
    let d4 = format!("{month}-04");
    let (status, t1) = call(&app, Method::POST, &format!("{base}/transactions"), Some(&alice), Some(json!({ "kind": "expense", "account_id": cash_id, "category_id": food_id, "amount_minor": 1250, "occurred_on": d1, "payee": "早餐店", "note": "早餐" }))).await;
    assert_eq!(status, StatusCode::CREATED, "{t1}");
    let t1_id = t1["id"].as_str().unwrap().to_string();
    assert_eq!(t1["postings"].as_array().unwrap().len(), 2);
    let (status, _) = call(&app, Method::POST, &format!("{base}/transactions"), Some(&alice), Some(json!({ "kind": "refund", "account_id": cash_id, "category_id": refund_food_id, "amount_minor": 250, "occurred_on": d2, "payee": "早餐店" }))).await;
    assert_eq!(status, StatusCode::CREATED);
    let (status, _) = call(&app, Method::POST, &format!("{base}/transactions"), Some(&alice), Some(json!({ "kind": "income", "account_id": bank_id, "category_id": salary_id, "amount_minor": 500000, "occurred_on": d3, "payee": "公司" }))).await;
    assert_eq!(status, StatusCode::CREATED);
    let (status, _) = call(&app, Method::POST, &format!("{base}/transactions"), Some(&alice), Some(json!({ "kind": "transfer", "from_account_id": cash_id, "to_account_id": bank_id, "amount_minor": 100000, "occurred_on": d4 }))).await;
    assert_eq!(status, StatusCode::CREATED);

    // validation: unbalanced/zero/invalid category
    let (status, _) = call(&app, Method::POST, &format!("{base}/transactions"), Some(&alice), Some(json!({ "kind": "expense", "account_id": cash_id, "category_id": salary_id, "amount_minor": 100, "occurred_on": d1 }))).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, _) = call(&app, Method::POST, &format!("{base}/transactions"), Some(&alice), Some(json!({ "kind": "expense", "account_id": cash_id, "category_id": food_id, "amount_minor": 0, "occurred_on": d1 }))).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    // list + update + void
    let (status, list) = call(
        &app,
        Method::GET,
        &format!("{base}/transactions?from={from}&to={to}&limit=100"),
        Some(&alice),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(list.as_array().unwrap().len(), 4);
    let (status, updated) = call(&app, Method::PUT, &format!("{base}/transactions/{t1_id}"), Some(&alice), Some(json!({ "kind": "expense", "account_id": cash_id, "category_id": food_id, "amount_minor": 1500, "occurred_on": d1, "payee": "早餐店", "note": "早餐改" }))).await;
    assert_eq!(status, StatusCode::OK, "{updated}");
    assert_eq!(
        updated["postings"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["amount_minor"].as_i64().unwrap())
            .sum::<i64>(),
        0
    );
    // revert back to 1250 for clean numbers below
    let (status, _) = call(&app, Method::PUT, &format!("{base}/transactions/{t1_id}"), Some(&alice), Some(json!({ "kind": "expense", "account_id": cash_id, "category_id": food_id, "amount_minor": 1250, "occurred_on": d1, "payee": "早餐店", "note": "早餐" }))).await;
    assert_eq!(status, StatusCode::OK);

    // budgets
    let (status, budget) = call(
        &app,
        Method::PUT,
        &format!("{base}/budgets"),
        Some(&alice),
        Some(json!({ "month": month, "amount_minor": 300000 })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{budget}");
    assert_eq!(budget["spent_minor"], 1000);
    let (status, cat_budget) = call(
        &app,
        Method::PUT,
        &format!("{base}/budgets"),
        Some(&alice),
        Some(json!({ "month": month, "category_id": food_id, "amount_minor": 50000 })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{cat_budget}");
    assert_eq!(cat_budget["spent_minor"], 1000);
    let (_, budgets) = call(
        &app,
        Method::GET,
        &format!("{base}/budgets?month={month}"),
        Some(&alice),
        None,
    )
    .await;
    assert_eq!(budgets.as_array().unwrap().len(), 2);

    // reports before loans/reimbursements (credit card opening -500 changes net worth but not income/expense)
    let (status, report) = call(
        &app,
        Method::GET,
        &format!("{base}/reports/summary?from={from}&to={to}"),
        Some(&alice),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{report}");
    assert_eq!(report["summary"]["income_minor"], 500000);
    assert_eq!(report["summary"]["expense_minor"], 1000);
    assert_eq!(report["summary"]["net_minor"], 499000);
    assert_eq!(report["net_worth"]["assets_minor"], 499000);
    assert_eq!(report["net_worth"]["liabilities_minor"], 50000);
    assert_eq!(report["net_worth"]["net_minor"], 449000);

    // members and roles: add bob as editor, another member carol as viewer
    let (_carol, _) = register(&app, "carol").await;
    let (status, member) = call(
        &app,
        Method::POST,
        &format!("{base}/members"),
        Some(&alice),
        Some(json!({ "username": "bob", "role": "editor" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{member}");
    let (status, _) = call(
        &app,
        Method::POST,
        &format!("{base}/members"),
        Some(&alice),
        Some(json!({ "username": "carol", "role": "viewer" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    // bob can create transactions
    let d5 = format!("{month}-05");
    let (status, _tmp_expense) = call(&app, Method::POST, &format!("{base}/transactions"), Some(&bob), Some(json!({ "kind": "expense", "account_id": bank_id, "category_id": food_id, "amount_minor": 4200, "occurred_on": d5, "payee": "便利店" }))).await;
    assert_eq!(status, StatusCode::CREATED);
    // bob cannot manage ledger or members; carol (viewer) cannot create
    let (status, _) = call(
        &app,
        Method::PATCH,
        &base,
        Some(&bob),
        Some(json!({ "name": "x" })),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, _) = call(
        &app,
        Method::POST,
        &format!("{base}/members"),
        Some(&bob),
        Some(json!({ "username": "carol", "role": "viewer" })),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, _) = call(&app, Method::POST, &format!("{base}/transactions"), Some(&_carol), Some(json!({ "kind": "expense", "account_id": bank_id, "category_id": food_id, "amount_minor": 100, "occurred_on": d5 }))).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    // promote bob to approver (owner)
    let (status, m) = call(
        &app,
        Method::PATCH,
        &format!("{base}/members/{bob_id}"),
        Some(&alice),
        Some(json!({ "role": "approver" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{m}");
    // bob as approver cannot create transactions now
    let (status, _) = call(&app, Method::POST, &format!("{base}/transactions"), Some(&bob), Some(json!({ "kind": "expense", "account_id": bank_id, "category_id": food_id, "amount_minor": 100, "occurred_on": d5 }))).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    // promote back to editor for later? keep bob approver; alice does finance

    // Loans: alice lends 1000 from bank; bob repays? bob is approver not editor -> use alice
    let d6 = format!("{month}-06");
    let d7 = format!("{month}-07");
    let d8 = format!("{month}-08");
    let (status, loan) = call(&app, Method::POST, &format!("{base}/loans"), Some(&alice), Some(json!({ "direction": "lending", "counterparty": "张三", "principal_minor": 100000, "account_id": bank_id, "start_date": d6, "due_date": d8, "interest_rate_bps": 500 }))).await;
    assert_eq!(status, StatusCode::CREATED, "{loan}");
    let loan_id = loan["id"].as_str().unwrap().to_string();
    assert_eq!(loan["outstanding_principal_minor"], 100000);
    let (status, _) = call(&app, Method::POST, &format!("{base}/loans/{loan_id}/repayments"), Some(&bob), Some(json!({ "account_id": bank_id, "principal_minor": 50000, "interest_minor": 500, "occurred_on": d7 }))).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, loan_after) = call(&app, Method::POST, &format!("{base}/loans/{loan_id}/repayments"), Some(&alice), Some(json!({ "account_id": bank_id, "principal_minor": 50000, "interest_minor": 500, "occurred_on": d7 }))).await;
    assert_eq!(status, StatusCode::OK, "{loan_after}");
    assert_eq!(loan_after["outstanding_principal_minor"], 50000);
    assert_eq!(loan_after["repaid_principal_minor"], 50000);
    assert_eq!(loan_after["repaid_interest_minor"], 500);
    // over-repayment rejected
    let (status, _) = call(
        &app,
        Method::POST,
        &format!("{base}/loans/{loan_id}/repayments"),
        Some(&alice),
        Some(json!({ "account_id": bank_id, "principal_minor": 60000 })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    // settle remaining
    let (status, settled) = call(
        &app,
        Method::POST,
        &format!("{base}/loans/{loan_id}/repayments"),
        Some(&alice),
        Some(json!({ "account_id": bank_id, "principal_minor": 50000, "occurred_on": d8 })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{settled}");
    assert_eq!(settled["status"], "settled");
    assert_eq!(settled["outstanding_principal_minor"], 0);
    // borrowing
    let (status, borrow) = call(&app, Method::POST, &format!("{base}/loans"), Some(&alice), Some(json!({ "direction": "borrowing", "counterparty": "李四", "principal_minor": 20000, "account_id": bank_id, "start_date": d6 }))).await;
    assert_eq!(status, StatusCode::CREATED, "{borrow}");
    let borrow_id = borrow["id"].as_str().unwrap().to_string();
    let (status, borrow_after) = call(&app, Method::POST, &format!("{base}/loans/{borrow_id}/repayments"), Some(&alice), Some(json!({ "account_id": bank_id, "principal_minor": 5000, "interest_minor": 100, "occurred_on": d8 }))).await;
    assert_eq!(status, StatusCode::OK, "{borrow_after}");
    assert_eq!(borrow_after["outstanding_principal_minor"], 15000);

    // Reimbursement: alice paid 300 from cash on food, bob (approver) approves
    let d9 = format!("{month}-09");
    let (status, exp) = call(&app, Method::POST, &format!("{base}/transactions"), Some(&alice), Some(json!({ "kind": "expense", "account_id": cash_id, "category_id": food_id, "amount_minor": 30000, "occurred_on": d9, "payee": "出差餐费" }))).await;
    assert_eq!(status, StatusCode::CREATED, "{exp}");
    let exp_id = exp["id"].as_str().unwrap().to_string();
    let (status, reimb) = call(&app, Method::POST, &format!("{base}/reimbursements"), Some(&alice), Some(json!({ "title": "差旅餐费报销", "items": [{ "transaction_id": exp_id, "amount_minor": 30000 }] }))).await;
    assert_eq!(status, StatusCode::CREATED, "{reimb}");
    assert_eq!(reimb["status"], "pending");
    let reimb_id = reimb["id"].as_str().unwrap().to_string();
    // cannot claim more than original
    let (status, _) = call(&app, Method::POST, &format!("{base}/reimbursements"), Some(&alice), Some(json!({ "title": "超额", "items": [{ "transaction_id": exp_id, "amount_minor": 30001 }] }))).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    // void referenced txn blocked
    let (status, _) = call(
        &app,
        Method::DELETE,
        &format!("{base}/transactions/{exp_id}"),
        Some(&alice),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    // carol cannot approve; bob can
    let (status, _) = call(
        &app,
        Method::POST,
        &format!("{base}/reimbursements/{reimb_id}/approve"),
        Some(&_carol),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, approved) = call(
        &app,
        Method::POST,
        &format!("{base}/reimbursements/{reimb_id}/approve"),
        Some(&bob),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{approved}");
    assert_eq!(approved["status"], "approved");
    assert!(approved["claim_transaction_id"].is_string());
    // payout partial then remaining
    let (status, p1) = call(
        &app,
        Method::POST,
        &format!("{base}/reimbursements/{reimb_id}/payout"),
        Some(&alice),
        Some(json!({ "account_id": cash_id, "amount_minor": 10000 })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{p1}");
    assert_eq!(p1["status"], "partially_paid");
    assert_eq!(p1["remaining_minor"], 20000);
    let (status, _) = call(
        &app,
        Method::POST,
        &format!("{base}/reimbursements/{reimb_id}/payout"),
        Some(&alice),
        Some(json!({ "account_id": cash_id, "amount_minor": 20001 })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, p2) = call(
        &app,
        Method::POST,
        &format!("{base}/reimbursements/{reimb_id}/payout"),
        Some(&alice),
        Some(json!({ "account_id": cash_id, "amount_minor": 20000 })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{p2}");
    assert_eq!(p2["status"], "paid");
    assert_eq!(p2["remaining_minor"], 0);

    // Final reports/balances:
    // income = 500000 salary + 500 loan interest = 500500
    // expense = 1250 - 250 refund + 4200 (bob) + 100 interest + 30000 - 30000 claim = 5300? let's calculate:
    //   food: 1250 - 250 + 4200 + 30000 - 30000 = 5200; interest expense 100 => 5300
    let (status, report) = call(
        &app,
        Method::GET,
        &format!("{base}/reports/summary?from={from}&to={to}"),
        Some(&alice),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{report}");
    assert_eq!(report["summary"]["income_minor"], 500500, "report={report}");
    assert_eq!(report["summary"]["expense_minor"], 5300, "report={report}");
    assert_eq!(report["summary"]["net_minor"], 495200, "report={report}");
    // balances: cash = -1250+250-100000 -30000 +30000? payouts 30000 added to cash -> -101000-30000+30000 = -101000
    // bank = 500000 + 100000 (transfer) - 100000 loan lend + 50500 repay1 + 50000 repay2 + 20000 borrow - 5100 repay borrow + 4200? bob's txn used bank -4200 => let's let the test print report if mismatch.
    let accounts_json = report["balances"].as_array().unwrap();
    for a in accounts_json {
        eprintln!("BALANCE {} {} {}", a["name"], a["kind"], a["balance_minor"]);
    }
    let cash_bal = accounts_json
        .iter()
        .find(|a| a["account_id"] == cash_id.as_str())
        .unwrap()["balance_minor"]
        .as_i64()
        .unwrap();
    assert_eq!(cash_bal, -101000);
    let bank_bal = accounts_json
        .iter()
        .find(|a| a["account_id"] == bank_id.as_str())
        .unwrap()["balance_minor"]
        .as_i64()
        .unwrap();
    // 500000 + 100000 - 100000 + 50500 + 50000 + 20000 - 5100 - 4200 = 611200
    assert_eq!(bank_bal, 611200);
    assert_eq!(report["net_worth"]["liabilities_minor"], 65000); // credit card 50000 + payable 15000
                                                                 // assets = cash -101000 + bank 631200 + loan receivable 50000 + reimb receivable 0 = 580200; net = 515200? Wait income-expense=495200; credit card opening -50000 => net = 445200? Let's compute: assets 580200, liabilities 65000 -> net 515200? Hmm mismatch with income-expense 495200 minus credit card 50000 = 445200.
                                                                 // Let's not over-assert net worth formula here, just print and check assets/liab arithmetic:
    let assets = report["net_worth"]["assets_minor"].as_i64().unwrap();
    let liabilities = report["net_worth"]["liabilities_minor"].as_i64().unwrap();
    assert_eq!(
        report["net_worth"]["net_minor"].as_i64().unwrap(),
        assets - liabilities
    );
    assert_eq!(liabilities, 65000);
    // assets = bank 611200 + cash -101000 + loan receivable 0 (fully repaid) = 510200
    // liabilities = credit card 50000 + payable 15000 = 65000; net = 445200 = income-expense 495200 - card opening 50000
    assert_eq!(assets, 510200, "report={report}");
    assert_eq!(report["net_worth"]["net_minor"], 445200);

    // export csv/json and audit
    let (status, json_bytes) = call_raw(
        &app,
        Method::GET,
        &format!("{base}/export?format=json"),
        Some(&alice),
        "application/json",
        Vec::new(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let backup: Value = serde_json::from_slice(&json_bytes).unwrap();
    assert_eq!(backup["format"], "heliya-backup");
    assert!(backup["transactions"].as_array().unwrap().len() > 10);
    let (status, csv_bytes) = call_raw(
        &app,
        Method::GET,
        &format!("{base}/export?format=csv"),
        Some(&alice),
        "text/csv",
        Vec::new(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let csv_text = String::from_utf8_lossy(&csv_bytes);
    assert!(csv_text.contains("date,kind,amount_minor"));
    assert!(csv_text.contains("差旅餐费报销") || csv_text.contains("报销"));
    let (status, audit) = call(
        &app,
        Method::GET,
        &format!("{base}/audit?limit=100"),
        Some(&alice),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{audit}");
    assert!(audit.as_array().unwrap().len() > 5);
    let (status, _) = call(
        &app,
        Method::GET,
        &format!("{base}/audit"),
        Some(&bob),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    // ownership transfer: alice -> bob, then alice is admin
    let (status, _) = call(
        &app,
        Method::POST,
        &format!("{base}/transfer-ownership"),
        Some(&bob),
        Some(json!({ "user_id": bob_id })),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, _) = call(
        &app,
        Method::POST,
        &format!("{base}/transfer-ownership"),
        Some(&alice),
        Some(json!({ "user_id": bob_id })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (_, ledger_now) = call(&app, Method::GET, &base, Some(&alice), None).await;
    assert_eq!(ledger_now["role"], "admin");
    let (_, ledger_bob) = call(&app, Method::GET, &base, Some(&bob), None).await;
    assert_eq!(ledger_bob["role"], "owner");
    let _ = alice_id;
}
