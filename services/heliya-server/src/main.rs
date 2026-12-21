use std::net::SocketAddr;

use heliya_server::{build_router, config::Config, db};
use tracing_subscriber::EnvFilter;

fn init_tracing() {
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("heliya_server=info,tower_http=warn"));
    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(false)
        .try_init();
}

#[tokio::main]
async fn main() {
    init_tracing();
    let config = Config::from_env();
    let max_conns = if config.db_url.contains(":memory:") {
        1
    } else {
        8
    };
    let pool = match db::init_pool(&config.db_url, max_conns).await {
        Ok(p) => p,
        Err(e) => {
            eprintln!("无法连接数据库: {e}");
            std::process::exit(1);
        }
    };
    if let Err(e) = db::run_migrations(&pool).await {
        eprintln!("数据库迁移失败: {e}");
        std::process::exit(1);
    }
    // Optional bootstrap user for closed-registration / first-run self-hosting.
    if let (Some(username), Some(password)) = (
        config.bootstrap_username.clone(),
        config.bootstrap_password.clone(),
    ) {
        let count: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM users")
            .fetch_one(&pool)
            .await
            .unwrap_or((0,));
        if count.0 == 0 {
            match heliya_server::handlers_auth::create_user(
                &pool,
                &username,
                &password,
                Some("管理员"),
            )
            .await
            {
                Ok(_) => tracing::info!(%username, "bootstrap admin user created"),
                Err(e) => tracing::error!(error = %e, "failed to create bootstrap user"),
            }
        }
    }
    let state = db::AppState {
        pool,
        config: std::sync::Arc::new(config.clone()),
    };
    let app = build_router(state);
    let addr: SocketAddr = config
        .bind
        .parse()
        .unwrap_or_else(|_| SocketAddr::from(([0, 0, 0, 0], 8787)));
    let listener = match tokio::net::TcpListener::bind(addr).await {
        Ok(l) => l,
        Err(e) => {
            eprintln!("无法监听 {addr}: {e}");
            std::process::exit(1);
        }
    };
    tracing::info!(%addr, version = heliya_server::VERSION, "Heliya server listening");
    let shutdown = async {
        let _ = tokio::signal::ctrl_c().await;
        tracing::info!("shutdown signal received");
    };
    if let Err(e) = axum::serve(listener, app)
        .with_graceful_shutdown(shutdown)
        .await
    {
        eprintln!("服务器错误: {e}");
        std::process::exit(1);
    }
}
