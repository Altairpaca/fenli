//! Heliya server library: router, handlers and database helpers.

pub mod auth;
pub mod config;
pub mod db;
pub mod error;
pub mod handlers_accounts;
pub mod handlers_auth;
pub mod handlers_imports;
pub mod handlers_ledgers;
pub mod handlers_loans;
pub mod handlers_reimbursements;
pub mod handlers_reports;
pub mod handlers_transactions;

use axum::http::{header, HeaderValue, Method, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{any, get, patch, post};
use axum::{Json, Router};
use serde_json::json;
use tower_http::cors::{AllowOrigin, Any, CorsLayer};
use tower_http::services::{ServeDir, ServeFile};
use tower_http::trace::TraceLayer;

use crate::db::AppState;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

async fn health() -> Json<serde_json::Value> {
    Json(json!({ "status": "ok", "service": "heliya-server", "version": VERSION }))
}

async fn api_not_found() -> Response {
    (
        StatusCode::NOT_FOUND,
        Json(json!({ "error": { "code": "not_found", "message": "接口不存在" } })),
    )
        .into_response()
}

async fn no_web() -> Response {
    let html = format!(
        "<!doctype html><html lang=\"zh-CN\"><head><meta charset=\"utf-8\"><title>合厘 Heliya</title></head><body style=\"font-family:system-ui;max-width:720px;margin:48px auto;line-height:1.7\"><h1>合厘 Heliya 服务已启动</h1><p>版本 {VERSION}</p><p>当前未找到 Web 客户端静态文件。请设置环境变量 <code>HELIYA_WEB_DIR</code> 指向 Flutter Web 构建产物目录（包含 index.html）。</p><p>API 基础路径：<code>/api/v1</code>；健康检查：<a href=\"/health\">/health</a></p><p>Web 构建：<code>cd apps/heliya_app &amp;&amp; flutter build web</code>，然后设置 <code>HELIYA_WEB_DIR=apps/heliya_app/build/web</code>。</p></body></html>",
    );
    (
        StatusCode::OK,
        [(header::CONTENT_TYPE, "text/html; charset=utf-8")],
        html,
    )
        .into_response()
}

fn cors_layer(origins: &[String]) -> CorsLayer {
    if origins.is_empty() || origins.iter().any(|o| o == "*") {
        return CorsLayer::permissive();
    }
    let list: Vec<HeaderValue> = origins
        .iter()
        .filter_map(|o| HeaderValue::from_str(o).ok())
        .collect();
    CorsLayer::new()
        .allow_origin(AllowOrigin::list(list))
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::PATCH,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers(Any)
        .expose_headers(Any)
        .max_age(std::time::Duration::from_secs(3600))
}

pub fn api_v1_router() -> Router<AppState> {
    Router::new()
        .route("/auth/register", post(handlers_auth::register))
        .route("/auth/login", post(handlers_auth::login))
        .route("/auth/logout", post(handlers_auth::logout))
        .route("/auth/me", get(handlers_auth::me))
        .route(
            "/ledgers",
            get(handlers_ledgers::list_ledgers).post(handlers_ledgers::create_ledger),
        )
        .route(
            "/ledgers/{ledger_id}",
            get(handlers_ledgers::get_ledger_detail).patch(handlers_ledgers::update_ledger),
        )
        .route(
            "/ledgers/{ledger_id}/members",
            get(handlers_ledgers::list_members).post(handlers_ledgers::add_member),
        )
        .route(
            "/ledgers/{ledger_id}/members/{user_id}",
            patch(handlers_ledgers::update_member).delete(handlers_ledgers::remove_member),
        )
        .route(
            "/ledgers/{ledger_id}/transfer-ownership",
            post(handlers_ledgers::transfer_ownership),
        )
        .route(
            "/ledgers/{ledger_id}/accounts",
            get(handlers_accounts::get_accounts).post(handlers_accounts::create_account),
        )
        .route(
            "/ledgers/{ledger_id}/accounts/{account_id}",
            patch(handlers_accounts::update_account),
        )
        .route(
            "/ledgers/{ledger_id}/categories",
            get(handlers_accounts::get_categories).post(handlers_accounts::create_category),
        )
        .route(
            "/ledgers/{ledger_id}/categories/{category_id}",
            patch(handlers_accounts::update_category),
        )
        .route(
            "/ledgers/{ledger_id}/transactions",
            get(handlers_transactions::list_transactions)
                .post(handlers_transactions::create_transaction),
        )
        .route(
            "/ledgers/{ledger_id}/transactions/{txn_id}",
            get(handlers_transactions::get_transaction_detail)
                .put(handlers_transactions::update_transaction)
                .delete(handlers_transactions::void_transaction),
        )
        .route(
            "/ledgers/{ledger_id}/budgets",
            get(handlers_reports::list_budgets).put(handlers_reports::upsert_budget),
        )
        .route(
            "/ledgers/{ledger_id}/reports/summary",
            get(handlers_reports::get_summary),
        )
        .route(
            "/ledgers/{ledger_id}/loans",
            get(handlers_loans::list_loans).post(handlers_loans::create_loan),
        )
        .route(
            "/ledgers/{ledger_id}/loans/{loan_id}",
            get(handlers_loans::get_loan_detail),
        )
        .route(
            "/ledgers/{ledger_id}/loans/{loan_id}/repayments",
            post(handlers_loans::repay_loan),
        )
        .route(
            "/ledgers/{ledger_id}/reimbursements",
            get(handlers_reimbursements::list_reimbursements)
                .post(handlers_reimbursements::create_reimbursement),
        )
        .route(
            "/ledgers/{ledger_id}/reimbursements/{reimb_id}",
            get(handlers_reimbursements::get_reimbursement_detail),
        )
        .route(
            "/ledgers/{ledger_id}/reimbursements/{reimb_id}/approve",
            post(handlers_reimbursements::approve_reimbursement),
        )
        .route(
            "/ledgers/{ledger_id}/reimbursements/{reimb_id}/reject",
            post(handlers_reimbursements::reject_reimbursement),
        )
        .route(
            "/ledgers/{ledger_id}/reimbursements/{reimb_id}/payout",
            post(handlers_reimbursements::payout_reimbursement),
        )
        .route(
            "/ledgers/{ledger_id}/imports/preview",
            post(handlers_imports::preview_import),
        )
        .route(
            "/ledgers/{ledger_id}/imports/commit",
            post(handlers_imports::commit_import),
        )
        .route(
            "/ledgers/{ledger_id}/export",
            get(handlers_imports::export_ledger),
        )
        .route(
            "/ledgers/{ledger_id}/audit",
            get(handlers_imports::list_audit),
        )
}

pub fn build_router(state: AppState) -> Router {
    let api = Router::new()
        .nest("/api/v1", api_v1_router())
        .route("/api/{*rest}", any(api_not_found))
        .route("/health", get(health))
        .with_state(state.clone());

    let mut app = api;
    let web_exists = state
        .config
        .web_dir
        .as_ref()
        .is_some_and(|d| d.join("index.html").is_file());
    if let Some(dir) = state.config.web_dir.clone() {
        if web_exists {
            let index = dir.join("index.html");
            let service = ServeDir::new(&dir).not_found_service(ServeFile::new(index));
            app = app.fallback_service(service);
        } else {
            app = app.fallback(no_web);
        }
    } else {
        app = app.fallback(no_web);
    }

    app.layer(axum::extract::DefaultBodyLimit::max(25 * 1024 * 1024))
        .layer(TraceLayer::new_for_http())
        .layer(cors_layer(&state.config.cors_origins))
}

/// Create a test AppState backed by an in-memory SQLite database and run migrations.
pub async fn test_state() -> AppState {
    use std::str::FromStr;
    let options = sqlx::sqlite::SqliteConnectOptions::from_str("sqlite::memory:")
        .expect("valid sqlite url")
        .foreign_keys(true);
    let pool = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(options)
        .await
        .expect("sqlite memory pool");
    db::run_migrations(&pool).await.expect("migrations");
    db::AppState {
        pool,
        config: std::sync::Arc::new(config::Config::for_tests()),
    }
}
