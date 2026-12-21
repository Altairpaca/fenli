use std::path::PathBuf;
use std::sync::Arc;

use crate::db::AppState;

#[derive(Debug, Clone)]
pub struct Config {
    pub bind: String,
    pub db_url: String,
    pub web_dir: Option<PathBuf>,
    pub allow_registration: bool,
    pub session_days: i64,
    pub cors_origins: Vec<String>,
    pub bootstrap_username: Option<String>,
    pub bootstrap_password: Option<String>,
}

impl Config {
    pub fn from_env() -> Self {
        let env =
            |key: &str, default: &str| std::env::var(key).unwrap_or_else(|_| default.to_string());
        let web_dir = std::env::var("HELIYA_WEB_DIR")
            .ok()
            .filter(|s| !s.is_empty())
            .map(PathBuf::from);
        let cors_origins = env("HELIYA_CORS_ORIGINS", "*")
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        Self {
            bind: env("HELIYA_BIND", "0.0.0.0:8787"),
            db_url: env("HELIYA_DB_URL", "sqlite://heliya.db"),
            web_dir,
            allow_registration: env("HELIYA_ALLOW_REGISTRATION", "true")
                .parse()
                .unwrap_or(true),
            session_days: env("HELIYA_SESSION_DAYS", "30").parse().unwrap_or(30),
            cors_origins,
            bootstrap_username: std::env::var("HELIYA_BOOTSTRAP_USER")
                .ok()
                .filter(|s| !s.is_empty()),
            bootstrap_password: std::env::var("HELIYA_BOOTSTRAP_PASSWORD")
                .ok()
                .filter(|s| !s.is_empty()),
        }
    }

    pub fn for_tests() -> Self {
        Self {
            bind: "127.0.0.1:0".into(),
            db_url: "sqlite::memory:".into(),
            web_dir: None,
            allow_registration: true,
            session_days: 30,
            cors_origins: vec![],
            bootstrap_username: None,
            bootstrap_password: None,
        }
    }
}

pub fn state_with(pool: sqlx::SqlitePool, config: Config) -> AppState {
    AppState {
        pool,
        config: Arc::new(config),
    }
}
