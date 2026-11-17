//! 哈希与随机工具：验证码/令牌只存 SHA-256，随机码用密码学安全 RNG。
//!
//! 依据：实施计划 §3.5（验证码存哈希、refresh token 存哈希、凭据另走 AES-GCM）。

use aes_gcm::aead::Aead;
use aes_gcm::{Aes256Gcm, KeyInit, Nonce};
use rand::Rng;
use sha2::{Digest, Sha256};

use crate::error::{ApiError, ApiResult};

/// 解码 base64 主密钥（供配置与服务共用）。
pub fn decode_key(b64: &str) -> ApiResult<Vec<u8>> {
    use base64::{engine::general_purpose::STANDARD, Engine};
    STANDARD
        .decode(b64)
        .map_err(|e| ApiError::Crypto(format!("主密钥 base64 解码失败: {e}")))
}

/// 计算输入的 SHA-256 十六进制摘要。
pub fn sha256_hex(input: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(input.as_bytes());
    hex::encode(hasher.finalize())
}

/// 用 32 字节主密钥构造 AES-256-GCM 密码器。
pub fn aes_cipher(key: &[u8]) -> ApiResult<Aes256Gcm> {
    Aes256Gcm::new_from_slice(key)
        .map_err(|_| ApiError::Crypto("凭据主密钥长度无效".to_string()))
}

/// AES-256-GCM 加密：返回 (密文含 tag, 12 字节 nonce)。
///
/// nonce 随机生成；同一密钥下重复加密同一明文也用不同 nonce（依据：实施计划 §2.1）。
pub fn encrypt_secret(cipher: &Aes256Gcm, plaintext: &str) -> ApiResult<(Vec<u8>, [u8; 12])> {
    let nonce_bytes: [u8; 12] = rand::thread_rng().gen();
    let ciphertext = cipher
        .encrypt(Nonce::from_slice(&nonce_bytes), plaintext.as_bytes())
        .map_err(|_| ApiError::Crypto("凭据加密失败".to_string()))?;
    Ok((ciphertext, nonce_bytes))
}

/// AES-256-GCM 解密：nonce 与密文均来自数据库。
pub fn decrypt_secret(cipher: &Aes256Gcm, ciphertext: &[u8], nonce: &[u8]) -> ApiResult<String> {
    let plaintext = cipher
        .decrypt(Nonce::from_slice(nonce), ciphertext)
        .map_err(|_| ApiError::Crypto("凭据解密失败（密钥不匹配或数据损坏）".to_string()))?;
    String::from_utf8(plaintext).map_err(|_| ApiError::Crypto("凭据明文非 UTF-8".to_string()))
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

    #[test]
    fn aes_encrypt_decrypt_roundtrip_and_wrong_key_fails() {
        let key = [7u8; 32];
        let cipher = aes_cipher(&key).unwrap();
        let (ciphertext, nonce) = encrypt_secret(&cipher, "sk-abcdef123456").unwrap();
        assert_ne!(ciphertext.as_slice(), b"sk-abcdef123456");
        assert_eq!(decrypt_secret(&cipher, &ciphertext, &nonce).unwrap(), "sk-abcdef123456");
        // 篡改密文应解密失败。
        let mut bad = ciphertext.clone();
        bad[0] ^= 1;
        assert!(decrypt_secret(&cipher, &bad, &nonce).is_err());
        // 错误密钥应解密失败。
        let other = aes_cipher(&[9u8; 32]).unwrap();
        assert!(decrypt_secret(&other, &ciphertext, &nonce).is_err());
    }
}
