//! HTTP 路由聚合。

use axum::routing::{get, post};
use axum::Router;

use crate::state::AppState;

pub mod auth;
pub mod config;
pub mod usage;

/// 组装全部路由（S2 挂载认证；配置/用量路由在 S3 补充）。
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/health", get(health))
        .route("/api/auth/send-code", post(auth::send_code))
        .route("/api/auth/register", post(auth::register))
        .route("/api/auth/login", post(auth::login))
        .route("/api/auth/refresh", post(auth::refresh))
        .route("/api/auth/reset-password", post(auth::reset_password))
        .route("/api/auth/me", get(auth::me))
}

/// 健康检查：供 Docker healthcheck 与启动探活使用。
async fn health() -> &'static str {
    "ok"
}
