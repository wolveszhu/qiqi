# 用户系统 E2E / 手工回归清单

> 配套计划：`用户系统-邮箱注册登录与用量上云实施计划.md`。自动化单测已覆盖纯逻辑（加解密、JWT、白名单、校验、UI 四态）；本清单覆盖需真实服务端 + MySQL/Redis + QQ 邮箱的端到端路径。

## 0. 前置准备（一次性）

- [ ] 本地 Docker 已运行 MySQL 8 / Redis 7（复用现有实例，不新起端口）。
- [ ] `server/.env` 已按 `.env.example` 填好：`DATABASE_URL`、`REDIS_URL`、`JWT_SECRET`、`CREDENTIAL_ENCRYPTION_KEY`（base64 32 字节）、QQ 邮箱 `SMTP_*`。**真实授权码只在 .env，不入库不入代码。**
- [ ] 首调可设 `DEV_MAIL_LOG_ONLY=true`（验证码打印到服务端日志，不发真邮件），上线改 `false`。
- [ ] 启动服务端：`cd server && docker compose up -d --build`；探活 `curl http://127.0.0.1:3001/api/health` 返回 `ok`。
- [ ] 客户端指向服务端：设置环境变量 `QIQI_SERVER_BASE_URL=http://127.0.0.1:3001`（默认即此值）。
- [ ] MySQL 需允许 `host.docker.internal` 访问（容器内连宿主库）；如数据库在宿主，确认账号授权与防火墙。

## 1. 匿名可用（未注册）

- [ ] 全新启动，不登录：桌宠对话、划词翻译、设置各面板全部可用，无报错。
- [ ] 打开设置 → 账户面板：显示默认用户名「七七_随机串」、匿名提示、登录/注册/找回三 Tab。
- [ ] 重启应用：匿名 ID 与默认用户名保持不变（SQLCipher `user_account` 单行持久化）。

## 2. 注册 + 绑定 + 用量上云

- [ ] 账户面板 → 注册：填邮箱/密码(≥8)/默认用户名 → 获取验证码（日志或邮箱）→ 提交。
- [ ] 注册成功：面板切换为已登录态，显示邮箱掩码与账户 ID；toast「注册成功」。
- [ ] 服务端 MySQL：`users` / `identities` / `refresh_tokens` / `audit_logs(auth.register)` 各产生对应行。
- [ ] 本地 `user_account.user_id` 已写入；本地 `quota_usage` 中 `tier='builtin'` 明细出现在服务端 `usage_records`（`source_id` 去重）。
- [ ] BYOK 明细（`tier='custom'`）确认**未**上云。
- [ ] `error` 原文未上云，服务端只有脱敏 `error_kind`。

## 3. 登录 / 找回 / 刷新 / 登出

- [ ] 退出应用后重启 → 账户面板仍显示已登录（keyring 令牌持久化）。
- [ ] 找回密码：填邮箱 → 发码 → 新密码 → 重置成功 → 用新密码登录成功、旧密码失败。
- [ ] 登出：回到匿名态；匿名 ID / 默认用户名 / 本地聊天记忆不变；再次登录可恢复。
- [ ] 刷新令牌：access token 过期后（默认 900s）自动/手动刷新可继续调用；旧 refresh token 二次使用被拒（轮换作废）。

## 4. 配置下发与凭据安全

- [ ] `GET /api/config/llm-defaults` 返回 provider 配置且**不含任何密钥**。
- [ ] 已登录态 `GET /api/config/credentials?scope=llm&provider_id=deepseek&fields=apiKey`：返回字段，响应头含 `Cache-Control: no-store`。
- [ ] 未带 JWT 调凭据接口 → 401；带无效字段（`fields=id`）→ 不下发该字段；`audit_logs(credential.fetch)` 记录调用。
- [ ] 10 秒内重复拉凭据 → 429 限流。
- [ ] MySQL `credentials` 表只有密文（`ciphertext`）+ nonce，无明文 Key/APPID/APISecret。
- [ ] 服务端不可用时：本地对话/翻译照常（回落本地凭据），账户面板提示网络错误但不崩溃。

## 5. 安全门禁（发布前）

- [ ] `git grep ehieltxvnfhrjaae`（QQ 授权码）在被跟踪文件中**零命中**。
- [ ] `server/.env` 被 `.gitignore` 忽略（`git check-ignore -v server/.env` 有输出）。
- [ ] `pnpm verify:release-data` 通过；`server/cargo test` 通过。
- [ ] `.env.example` 仅占位符，无真实密钥。

## 6. 已知集成边界（后续增强）

- [ ] 本轮已实现凭据的加密托管、鉴权受控下发、客户端内存持有（`cached_credential`）与本地回退机制；**服务端凭据注入到本地 LLM/翻译请求的实际调用链**（改造 `llm/client.rs` / `translate/provider.rs` 的凭据来源为「内存优先、本地兜底」）尚未接线，当前本地请求仍走既有本地凭据。若需服务端凭据参与本地请求，作为后续增量任务接入。
- [ ] 手机验证码 / 微信登录：`identities` 表与 provider 抽象已预留，未实现真实短信/OAuth。

## 7. 失败回滚

- [ ] 停 `qiqi-server` 容器：客户端匿名与本地功能完全不受影响。
- [ ] 客户端回退：M16 仅增表，回滚代码不丢数据；删除服务端 user 需同时清理本地 `user_account.user_id`（手动）。
