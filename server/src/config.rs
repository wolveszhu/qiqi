//! 服务端配置：从 `server/.env` 读取并校验全部配置，缺项 fail-fast。
//!
//! 所有敏感值（DB 连接串、Redis 地址、JWT 密钥、SMTP 授权码、凭据加密主密钥）
//! 只经环境变量注入，禁止写入代码或迁移 SQL（依据：用户系统实施计划 §1.3）。

use std::env;

/// 服务端运行时配置。
#[derive(Debug, Clone)]
pub struct Config {
    /// HTTP 监听地址，如 `0.0.0.0:3001`。
    pub bind_addr: String,
    /// MySQL 连接串，如 `mysql://user:pass@127.0.0.1:3306/qiqi`。
    pub database_url: String,
    /// Redis 连接串，如 `redis://127.0.0.1:6379`。
    pub redis_url: String,
    /// JWT 签名密钥（HS256）。
    pub jwt_secret: String,
    /// access token 有效期（秒）。
    pub jwt_access_ttl_secs: u64,
    /// refresh token 有效期（秒）。
    pub jwt_refresh_ttl_secs: u64,
    /// 凭据 AES-256-GCM 主密钥（base64 编码，32 字节）。
    pub credential_key_b64: String,
    /// SMTP 主机（QQ 邮箱 smtp.qq.com）。
    pub smtp_host: String,
    /// SMTP 端口（465 / 587）。
    pub smtp_port: u16,
    /// SMTP 账号。
    pub smtp_user: String,
    /// SMTP 授权码（敏感，仅内存）。
    pub smtp_password: String,
    /// 发件人显示名。
    pub smtp_from_name: String,
    /// 验证码有效期（秒）。
    pub code_ttl_secs: u64,
    /// 验证码校验尝试上限。
    pub code_max_attempts: u32,
    /// 同一邮箱发码最小间隔（秒）。
    pub send_code_cooldown_secs: u64,
    /// 允许的 CORS 来源（逗号分隔）。
    pub cors_origins: Vec<String>,
    /// 开发模式：true 时发码只写日志不真正发邮件。
    pub dev_mail_log_only: bool,
}

impl Config {
    /// 从环境变量加载配置；敏感项缺失时返回错误（fail-fast）。
    pub fn from_env() -> Result<Self, String> {
        let _ = dotenvy::dotenv();

        let bind_addr = env_or("BIND_ADDR", "0.0.0.0:3001");
        let database_url = required("DATABASE_URL")?;
        let redis_url = required("REDIS_URL")?;
        let jwt_secret = required("JWT_SECRET")?;
        let credential_key_b64 = required("CREDENTIAL_ENCRYPTION_KEY")?;

        let smtp_host = env_or("SMTP_HOST", "smtp.qq.com");
        let smtp_port = parse_or("SMTP_PORT", 465u16)?;
        let smtp_user = required("SMTP_USER")?;
        let smtp_password = required("SMTP_PASSWORD")?;
        let smtp_from_name = env_or("SMTP_FROM_NAME", "七七");

        let cors_origins = env_or("CORS_ORIGINS", "http://localhost:1420")
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();

        Ok(Self {
            bind_addr,
            database_url,
            redis_url,
            jwt_secret,
            jwt_access_ttl_secs: parse_or("JWT_ACCESS_TTL_SECS", 900u64)?,
            jwt_refresh_ttl_secs: parse_or("JWT_REFRESH_TTL_SECS", 2_592_000u64)?,
            credential_key_b64,
            smtp_host,
            smtp_port,
            smtp_user,
            smtp_password,
            smtp_from_name,
            code_ttl_secs: parse_or("CODE_TTL_SECS", 600u64)?,
            code_max_attempts: parse_or("CODE_MAX_ATTEMPTS", 5u32)?,
            send_code_cooldown_secs: parse_or("SEND_CODE_COOLDOWN_SECS", 60u64)?,
            cors_origins,
            dev_mail_log_only: parse_or("DEV_MAIL_LOG_ONLY", false)?,
        })
    }

    /// 校验 JWT 密钥与凭据主密钥强度（启动时调用）。
    pub fn validate(&self) -> Result<(), String> {
        if self.jwt_secret.len() < 32 {
            return Err("JWT_SECRET 长度不足 32 字符".to_string());
        }
        let key = decode_key(&self.credential_key_b64)?;
        if key.len() != 32 {
            return Err("CREDENTIAL_ENCRYPTION_KEY 解码后必须是 32 字节".to_string());
        }
        Ok(())
    }
}

/// base64 解码凭据主密钥。
pub fn decode_key(b64: &str) -> Result<Vec<u8>, String> {
    use base64::{engine::general_purpose::STANDARD, Engine};
    STANDARD.decode(b64).map_err(|e| format!("CREDENTIAL_ENCRYPTION_KEY base64 解码失败: {e}"))
}

fn required(name: &str) -> Result<String, String> {
    env::var(name).map_err(|_| format!("缺少必需环境变量 {name}（请检查 server/.env）"))
}

fn env_or(name: &str, default: &str) -> String {
    env::var(name).unwrap_or_else(|_| default.to_string())
}

fn parse_or<T: std::str::FromStr>(name: &str, default: T) -> Result<T, String> {
    match env::var(name) {
        Ok(v) => v
            .parse::<T>()
            .map_err(|_| format!("环境变量 {name} 格式错误")),
        Err(_) => Ok(default),
    }
}
