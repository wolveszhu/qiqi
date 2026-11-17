//! 统一 API 错误类型：`ApiError` → HTTP 状态码。
//!
//! 边界：内部错误（DB 原文、SMTP 原文）不回给客户端，只记录日志；
//! 响应体统一为 `{ error: { code, message } }`（依据：实施计划 §3.5）。

use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde_json::json;
use tracing::error;

/// API 错误枚举。
#[derive(Debug, thiserror::Error)]
pub enum ApiError {
    #[error("请求参数无效: {0}")]
    BadRequest(String),
    #[error("邮箱或密码错误")]
    Unauthorized,
    #[error("缺少或无效的认证令牌")]
    InvalidToken,
    /// JWT 解析失败（携带内部原因，仅日志，不对外）。
    #[error("令牌解析失败: {0}")]
    InvalidTokenWithReason(String),
    #[error("刷新令牌无效或已过期")]
    InvalidRefreshToken,
    #[error("资源不存在")]
    NotFound,
    #[error("操作冲突: {0}")]
    Conflict(String),
    #[error("请求过于频繁，请稍后再试")]
    TooManyRequests,
    #[error("验证码错误或已过期")]
    InvalidCode,
    #[error("数据库错误")]
    Database(sqlx::Error),
    #[error("缓存错误")]
    Cache(redis::RedisError),
    #[error("邮件服务错误")]
    Mail(String),
    #[error("凭据加解密错误")]
    Crypto(String),
    #[error("内部错误")]
    Internal(String),
}

impl From<sqlx::Error> for ApiError {
    fn from(e: sqlx::Error) -> Self {
        error!(error = %e, "database error");
        ApiError::Database(e)
    }
}

impl From<redis::RedisError> for ApiError {
    fn from(e: redis::RedisError) -> Self {
        error!(error = %e, "redis error");
        ApiError::Cache(e)
    }
}

impl From<jsonwebtoken::errors::Error> for ApiError {
    fn from(e: jsonwebtoken::errors::Error) -> Self {
        ApiError::InvalidTokenWithReason(e.to_string())
    }
}

impl ApiError {
    fn status_code(&self) -> StatusCode {
        match self {
            ApiError::BadRequest(_) => StatusCode::BAD_REQUEST,
            ApiError::Unauthorized | ApiError::InvalidToken | ApiError::InvalidTokenWithReason(_) => {
                StatusCode::UNAUTHORIZED
            }
            ApiError::InvalidRefreshToken => StatusCode::UNAUTHORIZED,
            ApiError::NotFound => StatusCode::NOT_FOUND,
            ApiError::Conflict(_) => StatusCode::CONFLICT,
            ApiError::TooManyRequests => StatusCode::TOO_MANY_REQUESTS,
            ApiError::InvalidCode => StatusCode::BAD_REQUEST,
            ApiError::Mail(_) | ApiError::Crypto(_) | ApiError::Internal(_) => {
                StatusCode::INTERNAL_SERVER_ERROR
            }
            ApiError::Database(e) => match e {
                sqlx::Error::RowNotFound => StatusCode::NOT_FOUND,
                _ => StatusCode::INTERNAL_SERVER_ERROR,
            },
            ApiError::Cache(_) => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }

    /// 对外安全文案：内部细节一律不外泄。
    fn public_message(&self) -> &'static str {
        match self {
            ApiError::BadRequest(_) => "请求参数无效",
            ApiError::Unauthorized => "邮箱或密码错误",
            ApiError::InvalidToken | ApiError::InvalidTokenWithReason(_) => "认证无效",
            ApiError::InvalidRefreshToken => "登录已过期，请重新登录",
            ApiError::NotFound => "资源不存在",
            ApiError::Conflict(_) => "操作冲突",
            ApiError::TooManyRequests => "请求过于频繁，请稍后再试",
            ApiError::InvalidCode => "验证码错误或已过期",
            ApiError::Mail(_) => "邮件发送失败，请稍后再试",
            ApiError::Crypto(_) => "凭据处理失败",
            ApiError::Database(_) | ApiError::Cache(_) | ApiError::Internal(_) => "服务暂时不可用",
        }
    }

    fn code(&self) -> &'static str {
        match self {
            ApiError::BadRequest(_) => "bad_request",
            ApiError::Unauthorized => "unauthorized",
            ApiError::InvalidToken | ApiError::InvalidTokenWithReason(_) => "invalid_token",
            ApiError::InvalidRefreshToken => "invalid_refresh_token",
            ApiError::NotFound => "not_found",
            ApiError::Conflict(_) => "conflict",
            ApiError::TooManyRequests => "too_many_requests",
            ApiError::InvalidCode => "invalid_code",
            ApiError::Mail(_) => "mail_error",
            ApiError::Crypto(_) => "crypto_error",
            ApiError::Database(_) => "database_error",
            ApiError::Cache(_) => "cache_error",
            ApiError::Internal(_) => "internal_error",
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let status = self.status_code();
        let body = json!({
            "error": {
                "code": self.code(),
                "message": self.public_message(),
            }
        });
        (status, Json(body)).into_response()
    }
}

/// 服务端内部结果别名。
pub type ApiResult<T> = Result<T, ApiError>;
