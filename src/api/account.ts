/**
 * account 命令封装（规范 §3：唯一 invoke 出口 = `callCommand`）。
 *
 * 账户令牌/凭据明文不落到前端存储：前端仅传输入、收快照；
 * 服务端默认配置可缓存本地，凭据仅在 Rust 进程内存持有。
 */

import { callCommand } from "./client";
import type { AccountSnapshot, CredentialField, LlmDefault } from "./types";

/** 当前账户快照（含匿名身份与默认用户名；未登录也可读）。 */
export async function getAccountStatus(): Promise<AccountSnapshot> {
  return callCommand<AccountSnapshot>("account_status");
}

/** 发送邮箱验证码（register / reset）。 */
export async function sendAccountCode(
  email: string,
  purpose: "register" | "reset",
): Promise<void> {
  return callCommand<void>("account_send_code", { email, purpose });
}

/** 邮箱注册（成功即绑定本地数据并首次上云）。 */
export async function registerAccount(input: {
  email: string;
  password: string;
  code: string;
  displayName: string;
}): Promise<AccountSnapshot> {
  return callCommand<AccountSnapshot>("account_register", input);
}

/** 邮箱密码登录。 */
export async function loginAccount(
  email: string,
  password: string,
): Promise<AccountSnapshot> {
  return callCommand<AccountSnapshot>("account_login", { email, password });
}

/** 找回密码（验证码重置）。 */
export async function resetAccountPassword(
  email: string,
  code: string,
  newPassword: string,
): Promise<void> {
  return callCommand<void>("account_reset_password", { email, code, newPassword });
}

/** 登出（清本地会话，匿名身份保留）。 */
export async function logoutAccount(): Promise<AccountSnapshot> {
  return callCommand<AccountSnapshot>("account_logout");
}

/** 手动同步本地用量上云，返回本次上传条数。 */
export async function syncAccountUsage(): Promise<number> {
  return callCommand<number>("account_sync_usage");
}

/** 拉取服务端 LLM 默认配置（不含密钥）。 */
export async function getLlmDefaults(): Promise<LlmDefault[]> {
  return callCommand<LlmDefault[]>("account_llm_defaults");
}

/** 拉取凭据字段（Rust 仅内存持有；前端用完即弃，不持久化）。 */
export async function getAccountCredentials(
  scope: string,
  providerId: string,
  fields: string[],
): Promise<CredentialField[]> {
  return callCommand<CredentialField[]>("account_get_credentials", {
    scope,
    providerId,
    fields,
  });
}
