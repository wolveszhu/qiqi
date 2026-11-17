//! 身份 provider 抽象：email 已实现，phone/wechat 仅预留类型与接口。
//!
//! 扩展新登录方式只需实现 `IdentityProvider` 并注册 subject 归一化规则，
//! 统一落到 `identities(provider, provider_subject)` 唯一约束（依据：实施计划 §3.5）。

use async_trait::async_trait;

use crate::error::ApiResult;

/// 登录方式标识。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Provider {
    Email,
    /// 预留：手机验证码登录（本轮不实现）。
    Phone,
    /// 预留：微信登录（本轮不实现）。
    Wechat,
}

impl Provider {
    /// provider 的数据库存储值。
    pub fn as_str(&self) -> &'static str {
        match self {
            Provider::Email => "email",
            Provider::Phone => "phone",
            Provider::Wechat => "wechat",
        }
    }

    /// 从数据库值还原 provider；未知值返回 None。
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "email" => Some(Provider::Email),
            "phone" => Some(Provider::Phone),
            "wechat" => Some(Provider::Wechat),
            _ => None,
        }
    }
}

/// 身份 provider 行为：把用户输入的标识归一化为唯一的 provider_subject。
#[async_trait]
pub trait IdentityProvider: Send + Sync {
    /// provider 类型。
    fn provider(&self) -> Provider;
    /// 校验并归一化 subject（如邮箱小写化）。
    async fn normalize(&self, raw: &str) -> ApiResult<String>;
}

/// 邮箱 provider：去除首尾空白并转小写。
pub struct EmailProvider;

#[async_trait]
impl IdentityProvider for EmailProvider {
    fn provider(&self) -> Provider {
        Provider::Email
    }

    async fn normalize(&self, raw: &str) -> ApiResult<String> {
        let email = raw.trim().to_lowercase();
        if !email.contains('@') || email.len() > 255 {
            return Err(crate::error::ApiError::BadRequest("邮箱格式无效".to_string()));
        }
        Ok(email)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn email_provider_normalizes_and_validates() {
        let p = EmailProvider;
        assert_eq!(p.normalize("  User@QQ.com ").await.unwrap(), "user@qq.com");
        assert!(p.normalize("not-an-email").await.is_err());
    }

    #[test]
    fn provider_roundtrip() {
        for p in [Provider::Email, Provider::Phone, Provider::Wechat] {
            assert_eq!(Provider::parse(p.as_str()), Some(p));
        }
        assert_eq!(Provider::parse("unknown"), None);
    }
}
