//! Bearer JWT 鉴权提取器：从 `Authorization` 头解析 access token 并校验。
//!
//! 用法：处理函数参数加 `auth: AuthUser`；无效令牌统一返回 401（依据：实施计划 §3.5）。

use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use axum::http::StatusCode;

use crate::error::ApiError;
use crate::services::auth::verify_access_token;
use crate::state::AppState;

/// 已认证用户上下文。
#[derive(Debug, Clone)]
pub struct AuthUser {
    pub user_id: u64,
}

impl FromRequestParts<AppState> for AuthUser {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, Self::Rejection> {
        let header = parts
            .headers
            .get(axum::http::header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .ok_or(ApiError::InvalidToken)?;
        let token = header
            .strip_prefix("Bearer ")
            .ok_or(ApiError::InvalidToken)?
            .trim();
        let user_id = verify_access_token(&state.config, token)?;
        Ok(Self { user_id })
    }
}

/// 未认证时的状态码（供测试引用）。
pub fn unauthorized_status() -> StatusCode {
    StatusCode::UNAUTHORIZED
}
