//! 用量服务：幂等批量 upsert + 月度汇总 + Redis 缓存失效。
//!
//! 依据：实施计划 §2.3 —— 以 `(anonymous_id, source_id)` 唯一键去重；
//! 仅 `tier='builtin'` 上云（调用方保证）；明细 `error` 原文不上云，只传脱敏类别。

use redis::AsyncCommands;
use serde::{Deserialize, Serialize};
use chrono::Utc;

use crate::error::{ApiError, ApiResult};
use crate::state::AppState;

/// 一条用量明细（与本地 quota_usage 对齐）。
#[derive(Debug, Deserialize)]
pub struct UsageRecord {
    pub source_id: i64,
    pub period_key: String,
    pub scene: String,
    #[serde(default = "default_platform")]
    pub platform: String,
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub prompt_tokens: i64,
    #[serde(default)]
    pub completion_tokens: i64,
    #[serde(default)]
    pub total_tokens: i64,
    #[serde(default)]
    pub credits: i64,
    #[serde(default = "default_token_source")]
    pub token_source: String,
    #[serde(default = "default_ok")]
    pub ok: bool,
    #[serde(default)]
    pub error_kind: Option<String>,
}

fn default_platform() -> String { "unknown".to_string() }
fn default_token_source() -> String { "api".to_string() }
fn default_ok() -> bool { true }

/// 批量上云响应。
#[derive(Debug, Serialize)]
pub struct BatchResponse {
    /// 实际新插入条数（重复的不计）。
    pub inserted: u64,
    /// 已接收的最大 source_id（作为客户端同步游标）。
    pub cursor: i64,
}

fn summary_cache_key(user_id: u64, period: &str) -> String {
    format!("qiqi:usage:summary:{user_id}:{period}")
}

/// 周期键格式校验：`YYYY-MM`（长度 7、第 5 位为 '-'、其余均为数字）。
pub fn is_valid_period(period: &str) -> bool {
    let bytes = period.as_bytes();
    bytes.len() == 7
        && bytes[4] == b'-'
        && bytes[..4].iter().chain(&bytes[5..]).all(|b| b.is_ascii_digit())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn period_validation() {
        assert!(is_valid_period("2026-11"));
        assert!(!is_valid_period("2026-1"));
        assert!(!is_valid_period("202611"));
        assert!(!is_valid_period(""));
        assert!(!is_valid_period("abcd-ef"));
    }
}


/// 幂等批量写入用量明细，并增量更新月度汇总。
///
/// 用 `INSERT ... ON DUPLICATE KEY UPDATE source_id = source_id`（无副作用）实现去重；
/// 仅当真实插入时累计 credits/requests（依据：实施计划 §2.3）。
pub async fn ingest_batch(
    state: &AppState,
    user_id: u64,
    anonymous_id: &str,
    records: &[UsageRecord],
) -> ApiResult<BatchResponse> {
    if records.len() > 2000 {
        return Err(ApiError::BadRequest("单次最多上传 2000 条明细".to_string()));
    }
    let mut tx = state.db.begin().await?;
    let mut inserted = 0u64;
    let mut cursor = 0i64;
    // 按月累计 {granted 累加?, used, requests}：granted 不在明细中，取现有汇总或 0。
    for r in records {
        let created_at = Utc::now().naive_utc();
        let result = sqlx::query(
            "INSERT INTO usage_records \
             (anonymous_id, user_id, source_id, period_key, scene, platform, model, \
              prompt_tokens, completion_tokens, total_tokens, credits, token_source, ok, error_kind, created_at) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?) \
             ON DUPLICATE KEY UPDATE source_id = source_id",
        )
        .bind(anonymous_id)
        .bind(user_id)
        .bind(r.source_id)
        .bind(&r.period_key)
        .bind(&r.scene)
        .bind(&r.platform)
        .bind(&r.model)
        .bind(r.prompt_tokens)
        .bind(r.completion_tokens)
        .bind(r.total_tokens)
        .bind(r.credits)
        .bind(&r.token_source)
        .bind(r.ok as i8)
        .bind(&r.error_kind)
        .bind(created_at)
        .execute(&mut *tx)
        .await?;
        if result.rows_affected() == 1 {
            inserted += 1;
            // 月度汇总增量。
            sqlx::query(
                "INSERT INTO usage_monthly (user_id, period_key, granted, used, requests) \
                 VALUES (?, ?, 0, ?, 1) \
                 ON DUPLICATE KEY UPDATE used = used + VALUES(used), requests = requests + 1, updated_at = NOW()",
            )
            .bind(user_id)
            .bind(&r.period_key)
            .bind(r.credits)
            .execute(&mut *tx)
            .await?;
        }
        if r.source_id > cursor {
            cursor = r.source_id;
        }
    }
    tx.commit().await?;

    // 缓存失效：删除相关月份的汇总缓存（下次 summary 重算）。
    let mut redis = state.redis.clone();
    let mut periods = std::collections::HashSet::new();
    for r in records {
        periods.insert(r.period_key.as_str());
    }
    for period in periods {
        let _: () = redis.del(&summary_cache_key(user_id, period)).await?;
    }

    Ok(BatchResponse { inserted, cursor })
}

/// 月度汇总响应。
#[derive(Debug, Serialize, Deserialize)]
pub struct SummaryResponse {
    pub period_key: String,
    pub granted: i64,
    pub used: i64,
    pub requests: i64,
}

/// 读取月度汇总（Redis 命中优先，未命中查库并回填）。
pub async fn summary(
    state: &AppState,
    user_id: u64,
    period: &str,
) -> ApiResult<SummaryResponse> {
    let mut redis = state.redis.clone();
    let cache_key = summary_cache_key(user_id, period);
    let cached: Option<String> = redis.get(&cache_key).await?;
    if let Some(json) = cached {
        if let Ok(v) = serde_json::from_str::<SummaryResponse>(&json) {
            return Ok(v);
        }
    }

    let row: Option<(i64, i64, i64)> =
        sqlx::query_as("SELECT granted, used, requests FROM usage_monthly WHERE user_id = ? AND period_key = ?")
            .bind(user_id)
            .bind(period)
            .fetch_optional(&state.db)
            .await?;
    let (granted, used, requests) = row.unwrap_or((0, 0, 0));
    let resp = SummaryResponse { period_key: period.to_string(), granted, used, requests };
    if let Ok(json) = serde_json::to_string(&resp) {
        let _: () = redis.set_ex(&cache_key, json, 60u64).await?;
    }
    Ok(resp)
}
