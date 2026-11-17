//! 凭据服务：AES-256-GCM 加密存取 + 鉴权受控下发（最小化字段 + 审计 + 限流）。
//!
//! 安全闭环（依据：实施计划 §2.1）：
//! - 库中只存密文 + nonce，主密钥来自 `Config`；
//! - 下发按 scope/provider 只取所需字段，逐字段解密；
//! - 每次下发写 `audit_logs`，并按 user_id 在 Redis 限流。

use redis::AsyncCommands;
use serde::Serialize;

use crate::error::{ApiError, ApiResult};
use crate::services::crypto::{aes_cipher, decode_key, decrypt_secret, encrypt_secret};
use crate::state::AppState;

/// 下发给客户端的单个凭据字段。
#[derive(Debug, Serialize)]
pub struct CredentialField {
    pub field: String,
    pub value: String,
}

/// 下发响应：LLM 默认配置（不含密钥）+ 凭据字段。
#[derive(Debug, Serialize)]
pub struct CredentialsResponse {
    pub scope: String,
    pub provider_id: String,
    pub fields: Vec<CredentialField>,
}

/// 写入/更新一条凭据（加密后 upsert）。
///
/// `scope`: llm / translate；`field`: apiKey / appId / apiSecret。
pub async fn put_credential(
    state: &AppState,
    scope: &str,
    provider_id: &str,
    field: &str,
    plaintext: &str,
) -> ApiResult<()> {
    let key = decode_key(&state.config.credential_key_b64)?;
    let cipher = aes_cipher(&key)?;
    let (ciphertext, nonce) = encrypt_secret(&cipher, plaintext)?;
    sqlx::query(
        "INSERT INTO credentials (scope, provider_id, field, ciphertext, nonce, user_id) \
         VALUES (?, ?, ?, ?, ?, NULL) \
         ON DUPLICATE KEY UPDATE ciphertext = VALUES(ciphertext), nonce = VALUES(nonce), updated_at = NOW()",
    )
    .bind(scope)
    .bind(provider_id)
    .bind(field)
    .bind(ciphertext)
    .bind(nonce.as_slice())
    .execute(&state.db)
    .await?;
    Ok(())
}

/// 读取（解密）一条全局凭据（供服务端内部使用，如启动时播种）。
pub async fn get_credential(
    state: &AppState,
    scope: &str,
    provider_id: &str,
    field: &str,
) -> ApiResult<Option<String>> {
    let row: Option<(Vec<u8>, Vec<u8>)> =
        sqlx::query_as("SELECT ciphertext, nonce FROM credentials WHERE scope = ? AND provider_id = ? AND field = ? AND user_id IS NULL")
            .bind(scope)
            .bind(provider_id)
            .bind(field)
            .fetch_optional(&state.db)
            .await?;
    let Some((ciphertext, nonce)) = row else {
        return Ok(None);
    };
    let key = decode_key(&state.config.credential_key_b64)?;
    let cipher = aes_cipher(&key)?;
    Ok(Some(decrypt_secret(&cipher, &ciphertext, &nonce)?))
}

/// 受控下发：鉴权（user_id 已由中间件校验）+ 字段白名单 + 限流 + 审计 + 禁缓存由路由层设置。
///
/// `fields` 是客户端声明需要的字段列表；仅白名单内的字段会被下发，防止一次拿走全部凭据。
pub async fn fetch_credentials(
    state: &AppState,
    user_id: u64,
    scope: &str,
    provider_id: &str,
    fields: &[String],
    ip: Option<&str>,
) -> ApiResult<CredentialsResponse> {
    if scope != "llm" && scope != "translate" {
        return Err(ApiError::BadRequest("scope 必须为 llm 或 translate".to_string()));
    }
    if provider_id.is_empty() || provider_id.len() > 64 {
        return Err(ApiError::BadRequest("provider_id 无效".to_string()));
    }

    // 限流：每用户每 10 秒最多一次凭据下发（防批量拉取滥用）。
    let mut redis = state.redis.clone();
    let rl_key = format!("qiqi:cred:rl:{user_id}");
    let rl: Option<i64> = redis.get(&rl_key).await?;
    if rl.is_some() {
        return Err(ApiError::TooManyRequests);
    }
    let _: () = redis.set_ex(&rl_key, "1", 10u64).await?;

    // 字段白名单：仅允许已知凭据字段，防止枚举数据库字段。
    let key = decode_key(&state.config.credential_key_b64)?;
    let cipher = aes_cipher(&key)?;
    let mut out = Vec::new();
    for field in fields {
        if !is_allowed_field(field) {
            continue;
        }
        let row: Option<(Vec<u8>, Vec<u8>)> = sqlx::query_as(
            "SELECT ciphertext, nonce FROM credentials \
             WHERE scope = ? AND provider_id = ? AND field = ? AND user_id IS NULL",
        )
        .bind(scope)
        .bind(provider_id)
        .bind(field)
        .fetch_optional(&state.db)
        .await?;
        if let Some((ciphertext, nonce)) = row {
            let value = decrypt_secret(&cipher, &ciphertext, &nonce)?;
            out.push(CredentialField { field: field.clone(), value });
        }
    }

    let target = format!("{scope}:{provider_id}");
    sqlx::query(
        "INSERT INTO audit_logs (user_id, action, target, ip) VALUES (?, 'credential.fetch', ?, ?)",
    )
    .bind(user_id)
    .bind(&target)
    .bind(ip)
    .execute(&state.db)
    .await?;

    Ok(CredentialsResponse {
        scope: scope.to_string(),
        provider_id: provider_id.to_string(),
        fields: out,
    })
}

/// 凭据字段白名单（防止客户端枚举任意数据库列）。
pub fn is_allowed_field(field: &str) -> bool {
    matches!(field, "apiKey" | "appId" | "apiSecret" | "secret")
}

/// scope 是否合法。
pub fn is_valid_scope(scope: &str) -> bool {
    scope == "llm" || scope == "translate"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn field_whitelist_blocks_unknown_fields() {
        assert!(is_allowed_field("apiKey"));
        assert!(is_allowed_field("appId"));
        assert!(is_allowed_field("apiSecret"));
        assert!(!is_allowed_field("id"));
        assert!(!is_allowed_field("ciphertext"));
        assert!(!is_allowed_field("nonce"));
        assert!(!is_allowed_field(""));
    }

    #[test]
    fn scope_validation() {
        assert!(is_valid_scope("llm"));
        assert!(is_valid_scope("translate"));
        assert!(!is_valid_scope("email"));
        assert!(!is_valid_scope(""));
    }
}
