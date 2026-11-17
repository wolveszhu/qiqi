//! 认证路由：send-code / register / login / refresh / reset-password / me。
//!
//! 验证码流程：发码 → Redis 存 {code_hash, attempts} + TTL + cooldown；
//! 校验时 INCR attempts，超过上限作废；成功后 DEL（依据：实施计划 §3.5）。

use axum::extract::State;
use axum::Json;
use redis::AsyncCommands;
use serde::{Deserialize, Serialize};

use crate::error::{ApiError, ApiResult};
use crate::middleware::auth::AuthUser;
use crate::services::auth::{
    hash_password, issue_token_pair, rotate_refresh_token, verify_password, TokenPair,
};
use crate::services::crypto::{random_name_suffix, sha256_hex, six_digit_code};
use crate::services::identity::{EmailProvider, IdentityProvider};
use crate::services::mailer::Mailer;
use crate::state::AppState;

// ---------- DTO ----------

#[derive(Debug, Deserialize)]
pub struct SendCodeRequest {
    pub email: String,
    /// register / reset。
    pub purpose: String,
}

#[derive(Debug, Deserialize)]
pub struct RegisterRequest {
    pub email: String,
    pub password: String,
    pub code: String,
    pub anonymous_id: String,
    /// 可选：客户端已有默认用户名则沿用，否则服务端生成。
    pub display_name: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct LoginRequest {
    pub email: String,
    pub password: String,
}

#[derive(Debug, Deserialize)]
pub struct RefreshRequest {
    pub refresh_token: String,
}

#[derive(Debug, Deserialize)]
pub struct ResetPasswordRequest {
    pub email: String,
    pub code: String,
    pub new_password: String,
}

#[derive(Debug, Serialize)]
pub struct OkResponse {
    pub ok: bool,
}

#[derive(Debug, Serialize)]
pub struct AuthResponse {
    pub tokens: TokenPair,
    pub user_id: u64,
    pub display_name: String,
}

#[derive(Debug, Serialize)]
pub struct MeResponse {
    pub user_id: u64,
    pub email: String,
    pub display_name: String,
    pub anonymous_id: String,
}

// ---------- Redis 验证码辅助 ----------

fn code_key(email: &str, purpose: &str) -> String {
    format!("qiqi:code:{purpose}:{email}")
}

fn cooldown_key(email: &str, purpose: &str) -> String {
    format!("qiqi:code:cd:{purpose}:{email}")
}

/// 发码：校验邮箱 → 冷却检查 → 生成验证码 → 存 Redis(hash+TTL) → 发邮件。
pub async fn send_code(
    State(state): State<AppState>,
    Json(req): Json<SendCodeRequest>,
) -> ApiResult<Json<OkResponse>> {
    if req.purpose != "register" && req.purpose != "reset" {
        return Err(ApiError::BadRequest("purpose 必须为 register 或 reset".to_string()));
    }
    let email = EmailProvider.normalize(&req.email).await?;
    let mut redis = state.redis.clone();

    let cd_key = cooldown_key(&email, &req.purpose);
    let cooldown: Option<i64> = redis.get(&cd_key).await?;
    if cooldown.is_some() {
        return Err(ApiError::TooManyRequests);
    }

    let code = six_digit_code();
    let key = code_key(&email, &req.purpose);
    let ttl = state.config.code_ttl_secs;
    // 存 code_hash 与 attempts=0（用冒号分隔，简单且无需额外结构）。
    let _: () = redis.set_ex(&key, format!("{}:0", sha256_hex(&code)), ttl as u64).await?;
    let _: () = redis.set_ex(&cd_key, "1", state.config.send_code_cooldown_secs as u64).await?;

    Mailer::new((*state.config).clone()).send_code(&email, &code, &req.purpose).await?;
    Ok(Json(OkResponse { ok: true }))
}

/// 校验验证码：返回是否成功；成功则删除 key。
async fn verify_code(state: &AppState, email: &str, purpose: &str, input: &str) -> ApiResult<()> {
    let mut redis = state.redis.clone();
    let key = code_key(email, purpose);
    let raw: Option<String> = redis.get(&key).await?;
    let raw = raw.ok_or(ApiError::InvalidCode)?;
    let (hash, attempts_str) = raw.split_once(':').ok_or(ApiError::InvalidCode)?;
    let attempts: u32 = attempts_str.parse().unwrap_or(0);
    if attempts >= state.config.code_max_attempts {
        let _: () = redis.del(&key).await?;
        return Err(ApiError::InvalidCode);
    }
    if sha256_hex(input) != hash {
        let _: () = redis
            .set_ex(&key, format!("{hash}:{}", attempts + 1), state.config.code_ttl_secs as u64)
            .await?;
        return Err(ApiError::InvalidCode);
    }
    let _: () = redis.del(&key).await?;
    Ok(())
}

/// 注册：校验验证码 → 创建 users + identities → 签发令牌。
pub async fn register(
    State(state): State<AppState>,
    Json(req): Json<RegisterRequest>,
) -> ApiResult<Json<AuthResponse>> {
    let email = EmailProvider.normalize(&req.email).await?;
    if req.password.len() < 8 {
        return Err(ApiError::BadRequest("密码至少 8 位".to_string()));
    }
    if req.anonymous_id.trim().is_empty() {
        return Err(ApiError::BadRequest("anonymous_id 不能为空".to_string()));
    }
    verify_code(&state, &email, "register", &req.code).await?;

    // 邮箱唯一性：已注册则冲突。
    let exists: Option<u64> =
        sqlx::query_scalar("SELECT id FROM users WHERE email = ?").bind(&email).fetch_optional(&state.db).await?;
    if exists.is_some() {
        return Err(ApiError::Conflict("邮箱已注册".to_string()));
    }

    let display_name = req
        .display_name
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| format!("七七_{}", random_name_suffix()));
    let password_hash = hash_password(&req.password)?;

    let mut tx = state.db.begin().await?;
    let result = sqlx::query(
        "INSERT INTO users (anonymous_id, email, password_hash, display_name) VALUES (?, ?, ?, ?)",
    )
    .bind(&req.anonymous_id)
    .bind(&email)
    .bind(&password_hash)
    .bind(&display_name)
    .execute(&mut *tx)
    .await?;
    let user_id = result.last_insert_id() as u64;
    sqlx::query(
        "INSERT INTO identities (user_id, provider, provider_subject) VALUES (?, 'email', ?)",
    )
    .bind(user_id)
    .bind(&email)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    let tokens = issue_token_pair(&state, user_id).await?;
    sqlx::query("INSERT INTO audit_logs (user_id, action, target) VALUES (?, 'auth.register', ?)")
        .bind(user_id)
        .bind(&email)
        .execute(&state.db)
        .await?;
    Ok(Json(AuthResponse { tokens, user_id, display_name }))
}

/// 登录：邮箱+密码校验 → 签发令牌。
pub async fn login(
    State(state): State<AppState>,
    Json(req): Json<LoginRequest>,
) -> ApiResult<Json<AuthResponse>> {
    let email = EmailProvider.normalize(&req.email).await?;
    let row: Option<(u64, String, String)> =
        sqlx::query_as("SELECT id, password_hash, display_name FROM users WHERE email = ?")
            .bind(&email)
            .fetch_optional(&state.db)
            .await?;
    let (user_id, hash, display_name) = row.ok_or(ApiError::Unauthorized)?;
    if !verify_password(&req.password, &hash) {
        return Err(ApiError::Unauthorized);
    }
    let tokens = issue_token_pair(&state, user_id).await?;
    Ok(Json(AuthResponse { tokens, user_id, display_name }))
}

/// 刷新令牌：轮换。
pub async fn refresh(
    State(state): State<AppState>,
    Json(req): Json<RefreshRequest>,
) -> ApiResult<Json<TokenPair>> {
    let tokens = rotate_refresh_token(&state, &req.refresh_token).await?;
    Ok(Json(tokens))
}

/// 找回密码：校验 reset 验证码 → 更新密码哈希 → 作废全部 refresh token。
pub async fn reset_password(
    State(state): State<AppState>,
    Json(req): Json<ResetPasswordRequest>,
) -> ApiResult<Json<OkResponse>> {
    if req.new_password.len() < 8 {
        return Err(ApiError::BadRequest("新密码至少 8 位".to_string()));
    }
    let email = EmailProvider.normalize(&req.email).await?;
    verify_code(&state, &email, "reset", &req.code).await?;

    let user_id: Option<u64> =
        sqlx::query_scalar("SELECT id FROM users WHERE email = ?").bind(&email).fetch_optional(&state.db).await?;
    let user_id = user_id.ok_or(ApiError::NotFound)?;
    let hash = hash_password(&req.new_password)?;
    let mut tx = state.db.begin().await?;
    sqlx::query("UPDATE users SET password_hash = ? WHERE id = ?")
        .bind(&hash)
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("UPDATE refresh_tokens SET revoked = 1 WHERE user_id = ?")
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    sqlx::query("INSERT INTO audit_logs (user_id, action, target) VALUES (?, 'auth.reset_password', ?)")
        .bind(user_id)
        .bind(&email)
        .execute(&state.db)
        .await?;
    Ok(Json(OkResponse { ok: true }))
}

/// 当前用户信息（需 Bearer JWT）。
pub async fn me(
    State(state): State<AppState>,
    AuthUser { user_id }: AuthUser,
) -> ApiResult<Json<MeResponse>> {
    let row: (String, String, String) =
        sqlx::query_as("SELECT email, display_name, anonymous_id FROM users WHERE id = ?")
            .bind(user_id)
            .fetch_one(&state.db)
            .await?;
    Ok(Json(MeResponse {
        user_id,
        email: row.0,
        display_name: row.1,
        anonymous_id: row.2,
    }))
}

