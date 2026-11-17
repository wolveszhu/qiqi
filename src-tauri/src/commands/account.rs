//! account 命令域（薄层：参数校验 + DB 读写 + 转发 services/account）。
//!
//! 纪律：不在持有 `MutexGuard<Connection>` 期间 `await`（连接守卫非 Send）——
//! 读本地数据 → 释放锁 → await HTTP → 重新拿锁写回（实施计划 §4.2）。

use tauri::State;

use crate::db::repositories::user_account::{self, UsageSyncRow};
use crate::error::AppError;
use crate::services::account::{self, AccountSnapshot, UsageRecordWire};
use crate::state::AppState;

/// 当前账户状态（含匿名身份与默认用户名；未登录也可读）。
#[tauri::command]
pub fn account_status(state: State<'_, AppState>) -> Result<AccountSnapshot, AppError> {
    let conn = state.db.lock().map_err(|e| AppError::Db(format!("获取数据库连接失败: {e}")))?;
    status_inner(&conn)
}

fn status_inner(conn: &rusqlite::Connection) -> Result<AccountSnapshot, AppError> {
    let acc = user_account::ensure(conn)?;
    Ok(AccountSnapshot {
        anonymous_id: acc.anonymous_id,
        user_id: acc.user_id,
        email_mask: acc.email_mask,
        display_name: acc.display_name,
        logged_in: account::read_access_token().is_some(),
    })
}

/// 发送验证码（register / reset）。
#[tauri::command]
pub async fn account_send_code(email: String, purpose: String) -> Result<(), AppError> {
    if purpose != "register" && purpose != "reset" {
        return Err(AppError::Account("purpose 必须为 register 或 reset".to_string()));
    }
    account::send_code(email.trim().to_string(), purpose).await
}

/// 注册：读匿名 ID → HTTP → 写令牌/绑定 → 首次上云（尽力而为）。
#[tauri::command]
pub async fn account_register(
    state: State<'_, AppState>,
    email: String,
    password: String,
    code: String,
    display_name: String,
) -> Result<AccountSnapshot, AppError> {
    let anonymous_id = {
        let conn = state.db.lock().map_err(|e| AppError::Db(format!("获取数据库连接失败: {e}")))?;
        user_account::ensure(&conn)?.anonymous_id
    };
    let outcome = account::register(
        email.trim().to_string(),
        password,
        code,
        anonymous_id,
        display_name,
    )
    .await?;
    account::store_tokens(&outcome)?;
    {
        let conn = state.db.lock().map_err(|e| AppError::Db(format!("获取数据库连接失败: {e}")))?;
        user_account::bind(&conn, &outcome.user_id.to_string(), &account::mask_email(&email))?;
    }
    // 首次上云尽力而为：失败留待下次，不阻断注册。
    let _ = sync_usage_inner(&state).await;
    {
        let conn = state.db.lock().map_err(|e| AppError::Db(format!("获取数据库连接失败: {e}")))?;
        status_inner(&conn)
    }
}

/// 登录：HTTP → 写令牌/绑定。
#[tauri::command]
pub async fn account_login(
    state: State<'_, AppState>,
    email: String,
    password: String,
) -> Result<AccountSnapshot, AppError> {
    let outcome = account::login(email.trim().to_string(), password).await?;
    account::store_tokens(&outcome)?;
    {
        let conn = state.db.lock().map_err(|e| AppError::Db(format!("获取数据库连接失败: {e}")))?;
        user_account::bind(&conn, &outcome.user_id.to_string(), &account::mask_email(&email))?;
        status_inner(&conn)
    }
}

/// 找回密码。
#[tauri::command]
pub async fn account_reset_password(
    email: String,
    code: String,
    new_password: String,
) -> Result<(), AppError> {
    account::reset_password(email.trim().to_string(), code, new_password).await
}

/// 登出：清本地会话。
#[tauri::command]
pub fn account_logout(state: State<'_, AppState>) -> Result<AccountSnapshot, AppError> {
    account::clear_session()?;
    let conn = state.db.lock().map_err(|e| AppError::Db(format!("获取数据库连接失败: {e}")))?;
    user_account::unbind(&conn)?;
    status_inner(&conn)
}

/// 同步本地 builtin 用量上云，返回本次上传条数。
#[tauri::command]
pub async fn account_sync_usage(state: State<'_, AppState>) -> Result<u64, AppError> {
    sync_usage_inner(&state).await
}

/// 同步实现（供注册后内部调用）。
async fn sync_usage_inner(state: &AppState) -> Result<u64, AppError> {
    let (anonymous_id, logged_in, rows) = {
        let conn = state.db.lock().map_err(|e| AppError::Db(format!("获取数据库连接失败: {e}")))?;
        let acc = user_account::ensure(&conn)?;
        (
            acc.anonymous_id,
            acc.user_id.is_some() && account::read_access_token().is_some(),
            user_account::pending_usage(&conn, acc.sync_cursor, 2000)?,
        )
    };
    if !logged_in {
        return Err(AppError::Account("未登录，无法同步用量".to_string()));
    }
    if rows.is_empty() {
        return Ok(0);
    }
    let records: Vec<UsageRecordWire> = rows.iter().map(usage_wire).collect();
    let count = records.len() as u64;
    let confirmed = account::sync_usage(anonymous_id, records).await?;
    {
        let conn = state.db.lock().map_err(|e| AppError::Db(format!("获取数据库连接失败: {e}")))?;
        user_account::mark_synced(&conn, confirmed)?;
    }
    Ok(count)
}

/// 仓储行 → 线格式（错误原文在此脱敏）。
fn usage_wire(r: &UsageSyncRow) -> UsageRecordWire {
    UsageRecordWire {
        source_id: r.id,
        period_key: r.period_key.clone(),
        scene: r.scene.clone(),
        platform: r.platform.clone(),
        model: r.model.clone(),
        prompt_tokens: r.prompt_tokens,
        completion_tokens: r.completion_tokens,
        total_tokens: r.total_tokens,
        credits: r.credits,
        token_source: r.token_source.clone(),
        ok: r.ok,
        error_kind: r.error_kind(),
    }
}

/// 拉取 LLM 默认配置（服务端不可用时前端回退本地常量）。
#[tauri::command]
pub async fn account_llm_defaults() -> Result<Vec<account::LlmDefault>, AppError> {
    account::llm_defaults().await
}

/// 拉取凭据并存内存，返回字段。
#[tauri::command]
pub async fn account_get_credentials(
    scope: String,
    provider_id: String,
    fields: Vec<String>,
) -> Result<Vec<account::CredentialField>, AppError> {
    account::fetch_credentials(scope, provider_id, fields).await
}
