//! 认证服务：argon2id 密码哈希 + JWT(access/refresh) 签发校验 + 刷新令牌轮换。
//!
//! - 密码哈希用 argon2id（PHC 字符串存库），校验用 `verify`；
//! - access token 用 HS256，claims 含 sub(user id) / exp / typ；
//! - refresh token 为随机 hex，只存 SHA-256，轮换时作废旧令牌（依据：实施计划 §3.5）。

use argon2::password_hash::SaltString;
use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier};
use chrono::{Duration, Utc};
use jsonwebtoken::{decode, encode, DecodingKey, EncodingKey, Header, Validation};
use rand::rngs::OsRng;
use serde::{Deserialize, Serialize};

use crate::config::Config;
use crate::error::{ApiError, ApiResult};
use crate::state::AppState;
use crate::services::crypto::{random_token_hex, sha256_hex};

/// 令牌对（下发给客户端）。
#[derive(Debug, Serialize)]
pub struct TokenPair {
    pub access_token: String,
    pub refresh_token: String,
    pub expires_in: u64,
}

/// JWT claims。
#[derive(Debug, Serialize, Deserialize)]
pub struct Claims {
    /// user id（字符串形式）。
    pub sub: String,
    /// 过期时间（Unix 秒）。
    pub exp: i64,
    /// 签发时间（Unix 秒）。
    pub iat: i64,
}

/// 对密码做 argon2id 哈希，返回 PHC 字符串。
pub fn hash_password(password: &str) -> ApiResult<String> {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|e| ApiError::Internal(format!("密码哈希失败: {e}")))
}

/// 校验密码与 PHC 哈希是否匹配。
pub fn verify_password(password: &str, phc: &str) -> bool {
    match PasswordHash::new(phc) {
        Ok(parsed) => Argon2::default()
            .verify_password(password.as_bytes(), &parsed)
            .is_ok(),
        Err(_) => false,
    }
}

/// 签发 access token。
pub fn issue_access_token(config: &Config, user_id: u64) -> ApiResult<String> {
    let now = Utc::now().timestamp();
    let exp = now + config.jwt_access_ttl_secs as i64;
    let claims = Claims { sub: user_id.to_string(), exp, iat: now };
    encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(config.jwt_secret.as_bytes()),
    )
    .map_err(ApiError::from)
}

/// 校验 access token，返回 user id。
pub fn verify_access_token(config: &Config, token: &str) -> ApiResult<u64> {
    let data = decode::<Claims>(
        token,
        &DecodingKey::from_secret(config.jwt_secret.as_bytes()),
        &Validation::default(),
    )
    .map_err(ApiError::from)?;
    data.claims
        .sub
        .parse::<u64>()
        .map_err(|_| ApiError::InvalidToken)
}

/// 为指定用户签发一对令牌，并把 refresh token 的哈希写入数据库。
pub async fn issue_token_pair(state: &AppState, user_id: u64) -> ApiResult<TokenPair> {
    let access = issue_access_token(&state.config, user_id)?;
    let refresh = random_token_hex();
    let expires_at = Utc::now().naive_utc() + Duration::seconds(state.config.jwt_refresh_ttl_secs as i64);
    sqlx::query(
        "INSERT INTO refresh_tokens (user_id, token_hash, expires_at) VALUES (?, ?, ?)",
    )
    .bind(user_id)
    .bind(sha256_hex(&refresh))
    .bind(expires_at)
    .execute(&state.db)
    .await?;

    Ok(TokenPair {
        access_token: access,
        refresh_token: refresh,
        expires_in: state.config.jwt_access_ttl_secs,
    })
}

/// 轮换刷新令牌：校验旧令牌 → 标记作废 → 签发新令牌对。
///
/// 防重放：以哈希匹配 + revoked=0 + 未过期为条件更新；影响行数=0 视为无效。
pub async fn rotate_refresh_token(state: &AppState, refresh: &str) -> ApiResult<TokenPair> {
    let token_hash = sha256_hex(refresh);
    let now = Utc::now().naive_utc();

    let result = sqlx::query(
        "UPDATE refresh_tokens SET revoked = 1 \
         WHERE token_hash = ? AND revoked = 0 AND expires_at > ?",
    )
    .bind(&token_hash)
    .bind(now)
    .execute(&state.db)
    .await?;
    if result.rows_affected() == 0 {
        return Err(ApiError::InvalidRefreshToken);
    }

    let row: (u64,) = sqlx::query_as("SELECT user_id FROM refresh_tokens WHERE token_hash = ?")
        .bind(&token_hash)
        .fetch_one(&state.db)
        .await?;
    issue_token_pair(state, row.0).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn password_hash_and_verify_roundtrip() {
        let hash = hash_password("correct horse battery staple").unwrap();
        assert!(hash.starts_with("$argon2id$"));
        assert!(verify_password("correct horse battery staple", &hash));
        assert!(!verify_password("wrong password", &hash));
    }

    #[test]
    fn access_token_roundtrip_and_tamper() {
        let cfg = Config {
            bind_addr: "0.0.0.0:3001".into(),
            database_url: String::new(),
            redis_url: String::new(),
            jwt_secret: "x".repeat(32),
            jwt_access_ttl_secs: 900,
            jwt_refresh_ttl_secs: 100,
            credential_key_b64: String::new(),
            smtp_host: String::new(),
            smtp_port: 465,
            smtp_user: String::new(),
            smtp_password: String::new(),
            smtp_from_name: String::new(),
            code_ttl_secs: 600,
            code_max_attempts: 5,
            send_code_cooldown_secs: 60,
            cors_origins: vec![],
            dev_mail_log_only: true,
        };
        let token = issue_access_token(&cfg, 42).unwrap();
        assert_eq!(verify_access_token(&cfg, &token).unwrap(), 42);
        let mut bad = token.clone();
        bad.push('x');
        assert!(verify_access_token(&cfg, &bad).is_err());
    }
}
