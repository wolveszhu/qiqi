//! HTTP 路由聚合。

use axum::routing::get;
use axum::Router;

use crate::state::AppState;

pub mod auth;
pub mod config;
pub mod usage;

/// 组装全部路由（S1 先挂载健康检查，认证/配置/用量路由在 S2/S3 补充）。
pub fn router() -> Router<AppState> {
    Router::new().route("/api/health", get(health))
}

/// 健康检查：供 Docker healthcheck 与启动探活使用。
async fn health() -> &'static str {
    "ok"
}
