//! 哈希与随机工具：验证码/令牌只存 SHA-256，随机码用密码学安全 RNG。
//!
//! 依据：实施计划 §3.5（验证码存哈希、refresh token 存哈希、凭据另走 AES-GCM）。

use rand::Rng;
use sha2::{Digest, Sha256};

/// 计算输入的 SHA-256 十六进制摘要。
pub fn sha256_hex(input: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(input.as_bytes());
    hex::encode(hasher.finalize())
}

/// 生成 6 位数字验证码（密码学安全）。
pub fn six_digit_code() -> String {
    let mut rng = rand::thread_rng();
    format!("{:06}", rng.gen_range(0..1_000_000u32))
}

/// 生成随机 refresh token（32 字节 hex = 64 字符）。
pub fn random_token_hex() -> String {
    let mut rng = rand::thread_rng();
    let bytes: [u8; 32] = rng.gen();
    hex::encode(bytes)
}

/// 生成随机默认用户名后缀（8 位小写字母数字）。
pub fn random_name_suffix() -> String {
    const ALPHABET: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789";
    let mut rng = rand::thread_rng();
    (0..8)
        .map(|_| ALPHABET[rng.gen_range(0..ALPHABET.len())] as char)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_is_stable_and_hex() {
        let a = sha256_hex("123456");
        assert_eq!(a.len(), 64);
        assert_eq!(a, sha256_hex("123456"));
        assert_ne!(a, sha256_hex("654321"));
    }

    #[test]
    fn codes_and_tokens_have_expected_shape() {
        let code = six_digit_code();
        assert_eq!(code.len(), 6);
        assert!(code.chars().all(|c| c.is_ascii_digit()));
        assert_eq!(random_token_hex().len(), 64);
        let suffix = random_name_suffix();
        assert_eq!(suffix.len(), 8);
        assert!(suffix.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()));
    }
}
