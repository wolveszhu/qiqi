//! 账户服务：调用服务端 REST，令牌存 Windows 凭据管理器，凭据仅在内存持有。
//!
//! 边界（实施计划 §4.2）：
//! - 本层**只做 HTTP + keyring + 内存凭据**，不接触 `rusqlite::Connection`（避免非 Send 的
//!   连接守卫跨 `await`）；DB 读写由命令层在 await 前后分别拿锁完成；
//! - HTTP 统一把错误映射为 `AppError::Account`（业务）/`Network`（不可达）；
//! - access/refresh token 明文只存 keyring，前端不接触；
//! - 服务端下发的 LLM/翻译凭据只存进程内存（`CREDENTIALS`），不回写本地 SQLCipher。

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Duration;

use reqwest::header::HeaderMap;
use reqwest::Client;
use serde::{Deserialize, Serialize};

use crate::config::server_base_url;
use crate::error::AppError;

const KEY_SERVICE: &str = "com.brave.qiqi";
const KEY_ACCESS: &str = "account-access-token";
const KEY_REFRESH: &str = "account-refresh-token";

/// 进程内凭据缓存：key = "scope:provider"，value = { field: value }（仅内存，进程退出清空）。
static CREDENTIALS: Mutex<Option<HashMap<String, HashMap<String, String>>>> = Mutex::new(None);

/// 账户快照（下发给前端；不含令牌与凭据明文）。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountSnapshot {
    pub anonymous_id: String,
    pub user_id: Option<String>,
    pub email_mask: Option<String>,
    pub display_name: String,
    pub logged_in: bool,
}

/// 认证成功结果（命令层据此写 keyring + 绑定本地）。
#[derive(Debug, Clone)]
pub struct AuthOutcome {
    pub user_id: u64,
    pub display_name: String,
    pub access_token: String,
    pub refresh_token: String,
}

/// LLM 默认配置（下发前端缓存；不含密钥）。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LlmDefault {
    pub provider_id: String,
    pub base_url: String,
    pub model: String,
    pub is_default: bool,
}

/// 一条凭据字段。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CredentialField {
    pub field: String,
    pub value: String,
}

#[derive(Debug, Deserialize)]
struct AuthResponse {
    tokens: TokenPair,
    #[serde(rename = "userId")]
    user_id: u64,
    #[serde(rename = "displayName")]
    display_name: String,
}

#[derive(Debug, Deserialize)]
struct TokenPair {
    #[serde(rename = "accessToken")]
    access_token: String,
    #[serde(rename = "refreshToken")]
    refresh_token: String,
}

#[derive(Debug, Deserialize)]
struct ApiEnvelope {
    error: Option<ApiErrorBody>,
}

#[derive(Debug, Deserialize)]
struct ApiErrorBody {
    code: String,
    message: String,
}

#[derive(Debug, Deserialize)]
struct CredentialsResponse {
    fields: Vec<CredentialField>,
}

/// 一条待上云明细的线格式（命令层从仓储 DTO 转换后传入）。
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageRecordWire {
    pub source_id: i64,
    pub period_key: String,
    pub scene: String,
    pub platform: String,
    pub model: String,
    pub prompt_tokens: i64,
    pub completion_tokens: i64,
    pub total_tokens: i64,
    pub credits: i64,
    pub token_source: String,
    pub ok: bool,
    pub error_kind: Option<String>,
}

#[derive(Debug, Deserialize)]
struct BatchResponse {
    cursor: i64,
}

/// HTTP 客户端（连接超时 + 总超时）。
fn client() -> Result<Client, AppError> {
    Client::builder()
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|e| AppError::Network(format!("HTTP 客户端初始化失败: {e}")))
}

/// 服务端错误响应映射（业务码 → Account；不可达 → Network）。
async fn map_error(resp: reqwest::Response) -> AppError {
    let status = resp.status();
    let body = resp.text().await.unwrap_or_default();
    if let Ok(env) = serde_json::from_str::<ApiEnvelope>(&body) {
        if let Some(e) = env.error {
            return AppError::Account(format!("{}: {}", e.code, e.message));
        }
    }
    AppError::Network(format!("服务端响应异常 (HTTP {status})"))
}

/// 从 keyring 读取 access token。
pub fn read_access_token() -> Option<String> {
    use keyring::Entry;
    Entry::new(KEY_SERVICE, KEY_ACCESS).ok()?.get_password().ok()
}

/// 写入令牌对到 keyring。
pub fn store_tokens(outcome: &AuthOutcome) -> Result<(), AppError> {
    use keyring::Entry;
    let access = Entry::new(KEY_SERVICE, KEY_ACCESS).map_err(|e| AppError::Io(e.to_string()))?;
    let refresh = Entry::new(KEY_SERVICE, KEY_REFRESH).map_err(|e| AppError::Io(e.to_string()))?;
    access.set_password(&outcome.access_token).map_err(|e| AppError::Io(e.to_string()))?;
    refresh.set_password(&outcome.refresh_token).map_err(|e| AppError::Io(e.to_string()))?;
    Ok(())
}

/// 清除 keyring 令牌与内存凭据。
pub fn clear_session() -> Result<(), AppError> {
    use keyring::Entry;
    if let Ok(e) = Entry::new(KEY_SERVICE, KEY_ACCESS) {
        let _ = e.delete_credential();
    }
    if let Ok(e) = Entry::new(KEY_SERVICE, KEY_REFRESH) {
        let _ = e.delete_credential();
    }
    if let Ok(mut guard) = CREDENTIALS.lock() {
        *guard = None;
    }
    Ok(())
}

/// 携带 access token 的请求头（缺 token 返回 Account 错误）。
fn auth_headers() -> Result<HeaderMap, AppError> {
    let token = read_access_token().ok_or_else(|| AppError::Account("尚未登录".to_string()))?;
    let mut headers = HeaderMap::new();
    headers.insert(
        reqwest::header::AUTHORIZATION,
        format!("Bearer {token}").parse().map_err(|_| AppError::Account("令牌格式无效".to_string()))?,
    );
    Ok(headers)
}

/// 发送验证码。
pub async fn send_code(email: String, purpose: String) -> Result<(), AppError> {
    let resp = client()?
        .post(format!("{}/api/auth/send-code", server_base_url()))
        .json(&serde_json::json!({ "email": email, "purpose": purpose }))
        .send()
        .await
        .map_err(|e| AppError::Network(format!("连接服务端失败: {e}")))?;
    if !resp.status().is_success() {
        return Err(map_error(resp).await);
    }
    Ok(())
}

/// 注册（纯 HTTP）。
pub async fn register(
    email: String,
    password: String,
    code: String,
    anonymous_id: String,
    display_name: String,
) -> Result<AuthOutcome, AppError> {
    let resp = client()?
        .post(format!("{}/api/auth/register", server_base_url()))
        .json(&serde_json::json!({
            "email": email, "password": password, "code": code,
            "anonymousId": anonymous_id, "displayName": display_name,
        }))
        .send()
        .await
        .map_err(|e| AppError::Network(format!("连接服务端失败: {e}")))?;
    if !resp.status().is_success() {
        return Err(map_error(resp).await);
    }
    parse_auth(resp).await
}

/// 登录（纯 HTTP）。
pub async fn login(email: String, password: String) -> Result<AuthOutcome, AppError> {
    let resp = client()?
        .post(format!("{}/api/auth/login", server_base_url()))
        .json(&serde_json::json!({ "email": email, "password": password }))
        .send()
        .await
        .map_err(|e| AppError::Network(format!("连接服务端失败: {e}")))?;
    if !resp.status().is_success() {
        return Err(map_error(resp).await);
    }
    parse_auth(resp).await
}

/// 重置密码（纯 HTTP）。
pub async fn reset_password(email: String, code: String, new_password: String) -> Result<(), AppError> {
    let resp = client()?
        .post(format!("{}/api/auth/reset-password", server_base_url()))
        .json(&serde_json::json!({ "email": email, "code": code, "newPassword": new_password }))
        .send()
        .await
        .map_err(|e| AppError::Network(format!("连接服务端失败: {e}")))?;
    if !resp.status().is_success() {
        return Err(map_error(resp).await);
    }
    Ok(())
}

/// 解析认证响应为 AuthOutcome。
async fn parse_auth(resp: reqwest::Response) -> Result<AuthOutcome, AppError> {
    let auth: AuthResponse = resp.json().await.map_err(|e| AppError::Account(format!("解析响应失败: {e}")))?;
    Ok(AuthOutcome {
        user_id: auth.user_id,
        display_name: auth.display_name,
        access_token: auth.tokens.access_token,
        refresh_token: auth.tokens.refresh_token,
    })
}

/// 批量上云（纯 HTTP）：返回服务端确认的游标。
pub async fn sync_usage(
    anonymous_id: String,
    records: Vec<UsageRecordWire>,
) -> Result<i64, AppError> {
    if records.is_empty() {
        return Ok(0);
    }
    let resp = client()?
        .post(format!("{}/api/usage/batch", server_base_url()))
        .headers(auth_headers()?)
        .json(&serde_json::json!({ "anonymousId": anonymous_id, "records": records }))
        .send()
        .await
        .map_err(|e| AppError::Network(format!("连接服务端失败: {e}")))?;
    if !resp.status().is_success() {
        return Err(map_error(resp).await);
    }
    let body: BatchResponse = resp.json().await.map_err(|e| AppError::Account(format!("解析响应失败: {e}")))?;
    Ok(body.cursor)
}

/// 拉取 LLM 默认配置。
pub async fn llm_defaults() -> Result<Vec<LlmDefault>, AppError> {
    let resp = client()?
        .get(format!("{}/api/config/llm-defaults", server_base_url()))
        .send()
        .await
        .map_err(|e| AppError::Network(format!("连接服务端失败: {e}")))?;
    if !resp.status().is_success() {
        return Err(map_error(resp).await);
    }
    #[derive(Deserialize)]
    struct Wrapper { providers: Vec<LlmDefault> }
    let wrapper: Wrapper = resp.json().await.map_err(|e| AppError::Account(format!("解析响应失败: {e}")))?;
    Ok(wrapper.providers)
}

/// 拉取凭据并存入内存缓存，返回字段供本地构造请求。
pub async fn fetch_credentials(
    scope: String,
    provider_id: String,
    fields: Vec<String>,
) -> Result<Vec<CredentialField>, AppError> {
    let resp = client()?
        .get(format!("{}/api/config/credentials", server_base_url()))
        .headers(auth_headers()?)
        .query(&[
            ("scope", scope.as_str()),
            ("provider_id", provider_id.as_str()),
            ("fields", fields.join(",").as_str()),
        ])
        .send()
        .await
        .map_err(|e| AppError::Network(format!("连接服务端失败: {e}")))?;
    if !resp.status().is_success() {
        return Err(map_error(resp).await);
    }
    let body: CredentialsResponse = resp.json().await.map_err(|e| AppError::Account(format!("解析响应失败: {e}")))?;
    if let Ok(mut guard) = CREDENTIALS.lock() {
        let map = guard.get_or_insert_with(HashMap::new);
        let entry = map.entry(format!("{scope}:{provider_id}")).or_default();
        for f in &body.fields {
            entry.insert(f.field.clone(), f.value.clone());
        }
    }
    Ok(body.fields)
}

/// 从内存缓存读取凭据字段（本地构造 LLM/翻译请求用；不落库）。
pub fn cached_credential(scope: &str, provider_id: &str, field: &str) -> Option<String> {
    let guard = CREDENTIALS.lock().ok()?;
    guard.as_ref()?.get(&format!("{scope}:{provider_id}"))?.get(field).cloned()
}

/// 邮箱掩码（本地展示，不存明文）。
pub fn mask_email(email: &str) -> String {
    match email.split_once('@') {
        Some((user, domain)) => {
            let first = user.chars().next().map(|c| c.to_string()).unwrap_or_default();
            format!("{first}***@{domain}")
        }
        None => "***".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mask_email_hides_local_part() {
        assert_eq!(mask_email("user@qq.com"), "u***@qq.com");
        assert_eq!(mask_email("a@b.com"), "a***@b.com");
        assert_eq!(mask_email("bad"), "***");
    }

    #[test]
    fn cached_credential_empty_by_default() {
        assert!(cached_credential("llm", "deepseek", "apiKey").is_none());
    }
}
