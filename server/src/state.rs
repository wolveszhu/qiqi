//! 共享状态：MySQL 连接池 + Redis 连接管理器 + 配置 + 凭据主密钥。
//!
//! 所有敏感值只在进程内存，主密钥来自 `Config`（由环境变量注入）。

use std::sync::Arc;

use redis::aio::ConnectionManager;
use sqlx::mysql::MySqlPoolOptions;
use sqlx::MySqlPool;

use crate::config::Config;
use crate::error::{ApiError, ApiResult};

/// 应用共享状态（axum State）。
#[derive(Clone)]
pub struct AppState {
    pub db: MySqlPool,
    pub redis: ConnectionManager,
    pub config: Arc<Config>,
}

impl AppState {
    /// 建立数据库连接池与 Redis 连接管理器。
    pub async fn new(config: Config) -> ApiResult<Self> {
        let db = MySqlPoolOptions::new()
            .max_connections(10)
            .connect(&config.database_url)
            .await
            .map_err(ApiError::from)?;
        let client = redis::Client::open(config.redis_url.as_str()).map_err(ApiError::from)?;
        let redis = ConnectionManager::new(client).await.map_err(ApiError::from)?;
        Ok(Self { db, redis, config: Arc::new(config) })
    }

    /// 执行 V1 初始迁移（幂等，CREATE TABLE IF NOT EXISTS）。
    pub async fn migrate(&self) -> ApiResult<()> {
        sqlx::raw_sql(include_str!("../migrations/V1__init.sql"))
            .execute(&self.db)
            .await
            .map_err(ApiError::from)?;
        Ok(())
    }
}
