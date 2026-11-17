//! user_account 表访问（用户账户本地绑定：匿名 ID / 默认用户名 / 同步游标）。
//!
//! 单一出口：`ensure()` 首次读取时播种匿名身份（幂等）；`bind()` 注册后绑定 user_id；
//! `pending_usage()`/`mark_synced()` 支撑注册后的用量批量上云（实施计划 §4.1 / §2.3）。
//! 红线：全部参数化 SQL（rule.md §H）；错误一律 `AppError::Db`。

use rusqlite::{params, Connection};

use crate::error::AppError;

/// 本地账户快照。
#[derive(Debug, Clone)]
pub struct UserAccount {
    pub anonymous_id: String,
    pub user_id: Option<String>,
    pub email_mask: Option<String>,
    pub display_name: String,
    pub sync_cursor: i64,
}

const APP_NAME: &str = "七七";

/// 生成随机用户名后缀（8 位小写字母数字）。
fn random_suffix() -> String {
    const ALPHABET: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789";
    let mut bytes = [0u8; 8];
    if getrandom::getrandom(&mut bytes).is_err() {
        // 极端情况回退固定串（仅影响展示名，不影响身份唯一性）。
        return "00000000".to_string();
    }
    bytes
        .iter()
        .map(|b| ALPHABET[(*b as usize) % ALPHABET.len()] as char)
        .collect()
}

/// 生成匿名设备 ID（UUID v4）。
fn new_anonymous_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

/// 读取账户；不存在时播种一行匿名身份（幂等）。
pub fn ensure(conn: &Connection) -> Result<UserAccount, AppError> {
    if let Some(acc) = get(conn)? {
        return Ok(acc);
    }
    let anonymous_id = new_anonymous_id();
    let display_name = format!("{APP_NAME}_{}", random_suffix());
    conn.execute(
        "INSERT OR IGNORE INTO user_account (id, anonymous_id, display_name) VALUES (1, ?1, ?2)",
        params![anonymous_id, display_name],
    )
    .map_err(AppError::from)?;
    get(conn)?.ok_or_else(|| AppError::Db("user_account 播种后仍为空".to_string()))
}

/// 读取当前账户（单行 id=1）。
pub fn get(conn: &Connection) -> Result<Option<UserAccount>, AppError> {
    let mut stmt = conn
        .prepare(
            "SELECT anonymous_id, user_id, email_mask, display_name, sync_cursor \
             FROM user_account WHERE id = 1",
        )
        .map_err(AppError::from)?;
    let mut rows = stmt.query([]).map_err(AppError::from)?;
    match rows.next().map_err(AppError::from)? {
        Some(r) => Ok(Some(UserAccount {
            anonymous_id: r.get(0)?,
            user_id: r.get(1)?,
            email_mask: r.get(2)?,
            display_name: r.get(3)?,
            sync_cursor: r.get(4)?,
        })),
        None => Ok(None),
    }
}

/// 注册成功后绑定服务端 user_id 与邮箱掩码；保留本地 display_name（除非服务端改名）。
pub fn bind(conn: &Connection, user_id: &str, email_mask: &str) -> Result<(), AppError> {
    conn.execute(
        "UPDATE user_account SET user_id = ?1, email_mask = ?2, updated_at = CURRENT_TIMESTAMP WHERE id = 1",
        params![user_id, email_mask],
    )
    .map_err(AppError::from)?;
    Ok(())
}

/// 登出：清除服务端绑定（保留 anonymous_id 与 display_name，匿名身份不变）。
pub fn unbind(conn: &Connection) -> Result<(), AppError> {
    conn.execute(
        "UPDATE user_account SET user_id = NULL, email_mask = NULL, updated_at = CURRENT_TIMESTAMP WHERE id = 1",
        [],
    )
    .map_err(AppError::from)?;
    Ok(())
}

/// 读取游标之后尚未上云的 builtin 明细（id > cursor，按 id 升序，限量）。
pub fn pending_usage(conn: &Connection, cursor: i64, limit: i64) -> Result<Vec<UsageSyncRow>, AppError> {
    let mut stmt = conn
        .prepare(
            "SELECT id, period_key, scene, platform, model, prompt_tokens, completion_tokens, \
                    total_tokens, credits, token_source, ok, error \
             FROM quota_usage WHERE id > ?1 AND tier = 'builtin' ORDER BY id ASC LIMIT ?2",
        )
        .map_err(AppError::from)?;
    let rows = stmt
        .query_map(params![cursor, limit], |r| {
            Ok(UsageSyncRow {
                id: r.get(0)?,
                period_key: r.get(1)?,
                scene: r.get(2)?,
                platform: r.get(3)?,
                model: r.get(4)?,
                prompt_tokens: r.get(5)?,
                completion_tokens: r.get(6)?,
                total_tokens: r.get(7)?,
                credits: r.get(8)?,
                token_source: r.get(9)?,
                ok: r.get::<_, i64>(10)? != 0,
                error: r.get(11)?,
            })
        })
        .map_err(AppError::from)?;
    rows.collect::<Result<Vec<_>, _>>().map_err(AppError::from)
}

/// 更新同步游标（只前进，不回退）。
pub fn mark_synced(conn: &Connection, cursor: i64) -> Result<(), AppError> {
    conn.execute(
        "UPDATE user_account SET sync_cursor = MAX(sync_cursor, ?1), updated_at = CURRENT_TIMESTAMP WHERE id = 1",
        params![cursor],
    )
    .map_err(AppError::from)?;
    Ok(())
}

/// 一条待上云用量明细。
#[derive(Debug, Clone)]
pub struct UsageSyncRow {
    pub id: i64,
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
    /// 内部错误原文（上云前脱敏为类别，绝不原文上传）。
    pub error: Option<String>,
}

impl UsageSyncRow {
    /// 把内部错误原文归一为脱敏类别（防止服务内部细节上云）。
    pub fn error_kind(&self) -> Option<String> {
        match &self.error {
            None => None,
            Some(e) if e.contains("timeout") || e.contains("超时") => Some("timeout".to_string()),
            Some(e) if e.contains("429") => Some("rate_limited".to_string()),
            Some(e) if e.contains("5") && e.len() < 8 => Some("server_error".to_string()),
            Some(_) => Some("other".to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::fresh_db;

    #[test]
    fn ensure_seeds_once_and_bind_roundtrip() {
        let (_dir, conn) = fresh_db();
        let a = ensure(&conn).expect("播种");
        assert!(!a.anonymous_id.is_empty());
        assert!(a.display_name.starts_with(APP_NAME));
        assert!(a.user_id.is_none());
        let again = ensure(&conn).expect("重复读取");
        assert_eq!(again.anonymous_id, a.anonymous_id, "幂等：匿名 ID 不变");
        assert_eq!(again.display_name, a.display_name);

        bind(&conn, "42", "u***@qq.com").expect("绑定");
        let bound = ensure(&conn).expect("读取");
        assert_eq!(bound.user_id.as_deref(), Some("42"));
        assert_eq!(bound.email_mask.as_deref(), Some("u***@qq.com"));
        unbind(&conn).expect("登出");
        let unbound = ensure(&conn).expect("读取");
        assert!(unbound.user_id.is_none());
        assert_eq!(unbound.anonymous_id, a.anonymous_id, "登出不改匿名身份");
    }

    #[test]
    fn error_kind_sanitizes_internal_text() {
        let row = UsageSyncRow {
            id: 1, period_key: "2026-11".into(), scene: "chat".into(), platform: "p".into(),
            model: "m".into(), prompt_tokens: 0, completion_tokens: 0, total_tokens: 0,
            credits: 0, token_source: "api".into(), ok: false,
            error: Some("HTTP 500 internal secret detail".into()),
        };
        let kind = row.error_kind().unwrap();
        assert!(["timeout", "rate_limited", "server_error", "other"].contains(&kind.as_str()));
        assert!(!kind.contains("secret"), "内部细节不得上云");
    }
}
