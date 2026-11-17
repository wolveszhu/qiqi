//! 邮件发送：lettre 走 QQ 邮箱 SMTP（STARTTLS/SSL）。
//!
//! 开发模式 `DEV_MAIL_LOG_ONLY=true` 时只把验证码写日志，不真正发信。
//! 授权码来自 `Config::smtp_password`（仅内存，源自 server/.env），绝不入库入日志。

use lettre::message::header::ContentType;
use lettre::transport::smtp::authentication::Credentials;
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};

use crate::config::Config;
use crate::error::{ApiError, ApiResult};

/// 邮件发送器。
pub struct Mailer {
    config: Config,
}

impl Mailer {
    pub fn new(config: Config) -> Self {
        Self { config }
    }

    /// 发送邮箱验证码；开发模式下仅记录日志。
    pub async fn send_code(&self, to: &str, code: &str, purpose: &str) -> ApiResult<()> {
        if self.config.dev_mail_log_only {
            tracing::info!(%to, %code, %purpose, "dev mail: verification code");
            return Ok(());
        }

        let subject = if purpose == "register" {
            "七七 - 注册验证码"
        } else {
            "七七 - 重置密码验证码"
        };
        let body = format!(
            "<p>你的验证码是 <strong>{code}</strong>，10 分钟内有效。如非本人操作请忽略。</p>"
        );

        let email = Message::builder()
            .from(
                format!("{} <{}>", self.config.smtp_from_name, self.config.smtp_user)
                    .parse()
                    .map_err(|e| ApiError::Mail(format!("发件人地址无效: {e}")))?,
            )
            .to(to.parse().map_err(|e| ApiError::Mail(format!("收件人地址无效: {e}")))?)
            .subject(subject)
            .header(ContentType::TEXT_HTML)
            .body(body)
            .map_err(|e| ApiError::Mail(format!("构造邮件失败: {e}")))?;

        let creds = Credentials::new(
            self.config.smtp_user.clone(),
            self.config.smtp_password.clone(),
        );

        // 465 为 implicit TLS（smtps），其余（如 587）为 STARTTLS（smtp）。
        let scheme = if self.config.smtp_port == 465 { "smtps" } else { "smtp" };
        let url = format!("{}://{}:{}", scheme, self.config.smtp_host, self.config.smtp_port);
        let mailer: AsyncSmtpTransport<Tokio1Executor> =
            AsyncSmtpTransport::<Tokio1Executor>::from_url(&url)
                .map_err(|e| ApiError::Mail(format!("SMTP 配置失败: {e}")))?
                .credentials(creds)
                .build();

        mailer
            .send(email)
            .await
            .map_err(|e| ApiError::Mail(format!("SMTP 发送失败: {e}")))?;
        Ok(())
    }
}
