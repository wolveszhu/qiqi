-- M16：用户账户本地绑定信息（单行 id=1）。
--
-- 语义：
-- - **匿名可用**：首次启动生成 anonymous_id（UUID v4）与默认用户名（应用名_随机串），
--   未注册时 user_id 为空，桌宠全部功能照常本地运行；
-- - **注册绑定**：注册成功后写入 user_id / email 掩码，并触发本地 quota_usage 明细首次上云；
-- - 聊天/记忆仍留本地，仅以 user_id 记录归属，不做全量同步（实施计划 §1.2）。
--
-- 铁律：仅建表（IF NOT EXISTS），不改历史 SQL；幂等。

CREATE TABLE IF NOT EXISTS user_account (
    id           INTEGER PRIMARY KEY CHECK (id = 1),  -- 单行
    anonymous_id TEXT    NOT NULL,                    -- 匿名设备 ID（UUID v4）
    user_id      TEXT,                               -- 服务端用户 ID（字符串），匿名时 NULL
    email_mask   TEXT,                               -- 邮箱掩码（展示用，不存明文）
    display_name TEXT    NOT NULL,                    -- 默认用户名：应用名_随机串
    sync_cursor  INTEGER NOT NULL DEFAULT 0,         -- 已上云的 quota_usage.id 游标
    created_at   TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
    updated_at   TIMESTAMP DEFAULT CURRENT_TIMESTAMP
);
