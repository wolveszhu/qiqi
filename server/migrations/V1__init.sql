-- V1：用户系统初始 schema（MySQL 8）。
--
-- 约定：
-- - 所有时间列用 UTC（DATETIME，应用层写 Utc::now().naive_utc()）；
-- - 凭据字段只存 AES-256-GCM 密文（ciphertext + nonce），主密钥来自环境变量，绝不入库；
-- - 幂等：全部 CREATE TABLE IF NOT EXISTS，需新增字段一律新 migration（V2...），不改本文件。
-- - 中文注释为设计说明（来源：用户系统实施计划 §三.2）。

CREATE TABLE IF NOT EXISTS users (
    id            BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    anonymous_id  VARCHAR(64)  NOT NULL COMMENT '匿名设备 ID（UUID v4）',
    email         VARCHAR(255) NOT NULL COMMENT '邮箱（唯一登录名）',
    password_hash VARCHAR(255) NOT NULL COMMENT 'argon2id PHC 字符串',
    display_name  VARCHAR(64)  NOT NULL COMMENT '默认用户名：应用名_随机串',
    status        TINYINT      NOT NULL DEFAULT 1 COMMENT '1=正常 2=禁用',
    created_at    DATETIME     NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at    DATETIME     NOT NULL DEFAULT CURRENT_TIMESTAMP ON UPDATE CURRENT_TIMESTAMP,
    PRIMARY KEY (id),
    UNIQUE KEY uk_users_anonymous_id (anonymous_id),
    UNIQUE KEY uk_users_email (email)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE IF NOT EXISTS identities (
    id               BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    user_id          BIGINT UNSIGNED NOT NULL,
    provider         VARCHAR(20)  NOT NULL COMMENT 'email / phone / wechat（后两者预留）',
    provider_subject VARCHAR(255) NOT NULL COMMENT '邮箱地址 / 手机号 / openid',
    created_at       DATETIME     NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (id),
    UNIQUE KEY uk_identities_provider_subject (provider, provider_subject),
    KEY idx_identities_user (user_id),
    CONSTRAINT fk_identities_user FOREIGN KEY (user_id) REFERENCES users (id)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE IF NOT EXISTS email_codes (
    id         BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    email      VARCHAR(255) NOT NULL,
    code_hash  VARCHAR(255) NOT NULL COMMENT '验证码 SHA-256（不存明文）',
    purpose    VARCHAR(20)  NOT NULL COMMENT 'register / reset',
    expires_at DATETIME     NOT NULL,
    attempts   INT          NOT NULL DEFAULT 0 COMMENT '校验尝试次数，超过上限作废',
    created_at DATETIME     NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (id),
    KEY idx_email_codes_lookup (email, purpose),
    KEY idx_email_codes_expiry (expires_at)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE IF NOT EXISTS llm_configs (
    id          BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    user_id     BIGINT UNSIGNED DEFAULT NULL COMMENT 'NULL=全局默认',
    provider_id VARCHAR(64)  NOT NULL COMMENT '如 deepseek / zhipu',
    base_url    VARCHAR(512) NOT NULL DEFAULT '',
    model       VARCHAR(128) NOT NULL DEFAULT '',
    is_default  TINYINT      NOT NULL DEFAULT 0,
    updated_at  DATETIME     NOT NULL DEFAULT CURRENT_TIMESTAMP ON UPDATE CURRENT_TIMESTAMP,
    PRIMARY KEY (id),
    KEY idx_llm_configs_scope (user_id, provider_id)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE IF NOT EXISTS translate_configs (
    id          BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    user_id     BIGINT UNSIGNED DEFAULT NULL COMMENT 'NULL=全局默认',
    provider_id VARCHAR(64)  NOT NULL COMMENT 'baidu / xfyun',
    endpoint    VARCHAR(512) NOT NULL DEFAULT '',
    is_default  TINYINT      NOT NULL DEFAULT 0,
    updated_at  DATETIME     NOT NULL DEFAULT CURRENT_TIMESTAMP ON UPDATE CURRENT_TIMESTAMP,
    PRIMARY KEY (id),
    KEY idx_translate_configs_scope (user_id, provider_id)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE IF NOT EXISTS credentials (
    id          BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    scope       VARCHAR(20)  NOT NULL COMMENT 'llm / translate',
    provider_id VARCHAR(64)  NOT NULL,
    field       VARCHAR(64)  NOT NULL COMMENT 'apiKey / appId / apiSecret',
    ciphertext  VARBINARY(1024) NOT NULL COMMENT 'AES-256-GCM 密文（含 tag）',
    nonce       BINARY(12)   NOT NULL,
    user_id     BIGINT UNSIGNED DEFAULT NULL COMMENT 'NULL=全局凭据',
    updated_at  DATETIME     NOT NULL DEFAULT CURRENT_TIMESTAMP ON UPDATE CURRENT_TIMESTAMP,
    PRIMARY KEY (id),
    UNIQUE KEY uk_credentials_field (scope, provider_id, field, user_id),
    KEY idx_credentials_lookup (scope, provider_id, user_id)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE IF NOT EXISTS usage_records (
    id                 BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    anonymous_id       VARCHAR(64)  NOT NULL,
    user_id            BIGINT UNSIGNED DEFAULT NULL,
    source_id          BIGINT       NOT NULL COMMENT '本地 quota_usage.id（来源唯一键）',
    period_key         VARCHAR(7)   NOT NULL COMMENT 'YYYY-MM',
    scene              VARCHAR(32)  NOT NULL,
    platform           VARCHAR(64)  NOT NULL DEFAULT 'unknown',
    model              VARCHAR(128) NOT NULL DEFAULT '',
    prompt_tokens      INT          NOT NULL DEFAULT 0,
    completion_tokens  INT          NOT NULL DEFAULT 0,
    total_tokens       INT          NOT NULL DEFAULT 0,
    credits            INT          NOT NULL DEFAULT 0,
    token_source       VARCHAR(16)  NOT NULL DEFAULT 'api',
    ok                 TINYINT      NOT NULL DEFAULT 1,
    error_kind         VARCHAR(32)  DEFAULT NULL COMMENT '脱敏错误类别，不存内部原文',
    created_at         DATETIME     NOT NULL,
    PRIMARY KEY (id),
    UNIQUE KEY uk_usage_source (anonymous_id, source_id),
    KEY idx_usage_user_period (user_id, period_key)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE IF NOT EXISTS usage_monthly (
    id         BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    user_id    BIGINT UNSIGNED NOT NULL,
    period_key VARCHAR(7)   NOT NULL COMMENT 'YYYY-MM',
    granted    INT          NOT NULL DEFAULT 0,
    used       INT          NOT NULL DEFAULT 0,
    requests   INT          NOT NULL DEFAULT 0,
    updated_at DATETIME     NOT NULL DEFAULT CURRENT_TIMESTAMP ON UPDATE CURRENT_TIMESTAMP,
    PRIMARY KEY (id),
    UNIQUE KEY uk_usage_monthly (user_id, period_key)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE IF NOT EXISTS refresh_tokens (
    id         BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    user_id    BIGINT UNSIGNED NOT NULL,
    token_hash VARCHAR(64)  NOT NULL COMMENT 'SHA-256（不存明文）',
    expires_at DATETIME     NOT NULL,
    revoked    TINYINT      NOT NULL DEFAULT 0,
    created_at DATETIME     NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (id),
    UNIQUE KEY uk_refresh_token_hash (token_hash),
    KEY idx_refresh_user (user_id)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE IF NOT EXISTS audit_logs (
    id         BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
    user_id    BIGINT UNSIGNED DEFAULT NULL,
    action     VARCHAR(64)  NOT NULL COMMENT '如 credential.fetch / auth.login',
    target     VARCHAR(255) DEFAULT NULL COMMENT '如 llm:deepseek:apiKey',
    ip         VARCHAR(64)  DEFAULT NULL,
    created_at DATETIME     NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (id),
    KEY idx_audit_user (user_id, created_at)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;
