//! 配置路由：llm-defaults（不含密钥）+ credentials（鉴权受控下发，禁缓存）。

use axum::extract::{Query, State};
use axum::http::HeaderMap;
use axum::Json;
use serde::{Deserialize, Serialize};

use crate::error::{ApiResult, ApiError};
use crate::middleware::auth::AuthUser;
use crate::services::credentials;
use crate::state::AppState;

/// LLM 默认配置条目（不含任何密钥）。
#[derive(Debug, Serialize)]
pub struct LlmDefault {
    pub provider_id: String,
    pub base_url: String,
    pub model: String,
    pub is_default: bool,
}

#[derive(Debug, Serialize)]
pub struct LlmDefaultsResponse {
    pub providers: Vec<LlmDefault>,
}

/// 获取全局默认 LLM 配置（公开，不含密钥）。
pub async fn llm_defaults(
    State(state): State<AppState>,
) -> ApiResult<Json<LlmDefaultsResponse>> {
    let rows: Vec<(String, String, String, i8)> =
        sqlx::query_as("SELECT provider_id, base_url, model, is_default FROM llm_configs WHERE user_id IS NULL ORDER BY is_default DESC, provider_id")
            .fetch_all(&state.db)
            .await?;
    let providers = rows
        .into_iter()
        .map(|(provider_id, base_url, model, is_default)| LlmDefault {
            provider_id,
            base_url,
            model,
            is_default: is_default != 0,
        })
        .collect();
    Ok(Json(LlmDefaultsResponse { providers }))
}

#[derive(Debug, Deserialize)]
pub struct CredentialsQuery {
    /// llm / translate。
    pub scope: String,
    pub provider_id: String,
    /// 逗号分隔的所需字段（白名单由服务层过滤）。
    pub fields: String,
}

/// 受控下发凭据：需 Bearer JWT；响应禁缓存（由路由层 header 设置）。
pub async fn get_credentials(
    State(state): State<AppState>,
    AuthUser { user_id }: AuthUser,
    Query(query): Query<CredentialsQuery>,
    headers: HeaderMap,
) -> ApiResult<(
    [(axum::http::HeaderName, &'static str); 1],
    Json<credentials::CredentialsResponse>,
)> {
    let fields: Vec<String> = query
        .fields
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    if fields.is_empty() {
        return Err(ApiError::BadRequest("fields 不能为空".to_string()));
    }
    let ip = headers
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.split(',').next().unwrap_or(s).trim())
        .unwrap_or("unknown");

    let resp = credentials::fetch_credentials(
        &state, user_id, &query.scope, &query.provider_id, &fields, Some(ip),
    )
    .await?;
    Ok(([(axum::http::header::CACHE_CONTROL, "no-store")], Json(resp)))
}
