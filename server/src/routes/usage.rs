//! 用量路由：usage/batch（幂等批量上云）+ usage/summary（月度汇总）。

use axum::extract::{Query, State};
use axum::Json;
use serde::Deserialize;

use crate::error::{ApiError, ApiResult};
use crate::middleware::auth::AuthUser;
use crate::services::usage::{self, BatchResponse, SummaryResponse, UsageRecord};
use crate::state::AppState;

#[derive(Debug, Deserialize)]
pub struct BatchRequest {
    pub anonymous_id: String,
    pub records: Vec<UsageRecord>,
}

/// 批量上云：Bearer JWT 鉴权，anonymous_id 与注册时一致。
pub async fn batch(
    State(state): State<AppState>,
    AuthUser { user_id }: AuthUser,
    Json(req): Json<BatchRequest>,
) -> ApiResult<Json<BatchResponse>> {
    if req.anonymous_id.trim().is_empty() {
        return Err(ApiError::BadRequest("anonymous_id 不能为空".to_string()));
    }
    // 防御：anonymous_id 必须属于当前用户，防止跨用户写入。
    let owner: Option<u64> =
        sqlx::query_scalar("SELECT id FROM users WHERE anonymous_id = ?")
            .bind(&req.anonymous_id)
            .fetch_optional(&state.db)
            .await?;
    match owner {
        Some(id) if id == user_id => {}
        _ => return Err(ApiError::BadRequest("anonymous_id 与当前用户不匹配".to_string())),
    }
    let resp = usage::ingest_batch(&state, user_id, &req.anonymous_id, &req.records).await?;
    Ok(Json(resp))
}

#[derive(Debug, Deserialize)]
pub struct SummaryQuery {
    /// 可选，格式 YYYY-MM；缺省取当前月。
    pub period_key: Option<String>,
}

/// 查询月度汇总。
pub async fn summary(
    State(state): State<AppState>,
    AuthUser { user_id }: AuthUser,
    Query(query): Query<SummaryQuery>,
) -> ApiResult<Json<SummaryResponse>> {
    let period = query
        .period_key
        .unwrap_or_else(|| chrono::Utc::now().format("%Y-%m").to_string());
    if period.len() != 7 || !period.contains('-') {
        return Err(ApiError::BadRequest("period_key 格式应为 YYYY-MM".to_string()));
    }
    let resp = usage::summary(&state, user_id, &period).await?;
    Ok(Json(resp))
}
