//! 七七账户服务端入口：Axum 路由 + 中间件 + 优雅关闭。
//!
//! 启动流程：加载配置 → 校验敏感项 → 建池 → 迁移 → 挂载路由 → 监听。

mod config;
mod error;
mod middleware;
mod routes;
mod services;
mod state;

use std::net::SocketAddr;

use axum::Router;
use tower_http::cors::{Any, CorsLayer};
use tower_http::trace::TraceLayer;
use tracing::info;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;

use crate::config::Config;
use crate::error::ApiResult;
use crate::state::AppState;

#[tokio::main]
async fn main() -> ApiResult<()> {
    tracing_subscriber::registry()
        .with(tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .with(tracing_subscriber::fmt::layer())
        .init();

    let config = Config::from_env().map_err(crate::error::ApiError::Internal)?;
    config.validate().map_err(crate::error::ApiError::Internal)?;

    let state = AppState::new(config.clone()).await?;
    state.migrate().await?;
    info!("database migrated");

    let cors = CorsLayer::new()
        .allow_origin(
            config
                .cors_origins
                .iter()
                .filter_map(|s| s.parse().ok())
                .collect::<Vec<_>>(),
        )
        .allow_methods(Any)
        .allow_headers(Any);

    let app = Router::new()
        .merge(routes::router())
        .layer(TraceLayer::new_for_http())
        .layer(cors)
        .with_state(state);

    let addr: SocketAddr = config
        .bind_addr
        .parse()
        .map_err(|e| crate::error::ApiError::Internal(format!("BIND_ADDR 无效: {e}")))?;
    info!(%addr, "qiqi-server listening");

    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .map_err(|e| crate::error::ApiError::Internal(format!("监听失败: {e}")))?;
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .map_err(|e| crate::error::ApiError::Internal(format!("服务运行失败: {e}")))?;
    Ok(())
}

/// 等待 Ctrl+C 或 SIGTERM，触发优雅关闭。
async fn shutdown_signal() {
    let ctrl_c = async {
        if let Err(e) = tokio::signal::ctrl_c().await {
            tracing::warn!(error = %e, "ctrl_c listener failed");
        }
    };
    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut s) => {
                s.recv().await;
            }
            Err(e) => tracing::warn!(error = %e, "terminate listener failed"),
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
    info!("shutdown signal received");
}
