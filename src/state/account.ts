/**
 * 账户会话状态镜像（真源在 Rust：keyring 令牌 + SQLCipher user_account）。
 *
 * 纪律（实施计划 §4.3）：本 store 只存展示态，**不存令牌明文、不存凭据明文、不存 PIXI 实例**；
 * 默认 LLM 配置可缓存于此（不含密钥），供服务端不可用时回退。
 */

import { reactive } from "vue";

import type { AccountSnapshot, LlmDefault } from "../api/types";

export interface AccountState {
  snapshot: AccountSnapshot | null;
  /** 服务端 LLM 默认配置缓存（不含密钥；服务端不可用时回退本地常量）。 */
  llmDefaults: LlmDefault[];
  /** 加载中（面板按钮禁用态）。 */
  loading: boolean;
  /** 最近错误文案（行内展示，Rust AppError 已规整）。 */
  error: string | null;
}

const state = reactive<AccountState>({
  snapshot: null,
  llmDefaults: [],
  loading: false,
  error: null,
});

/** 以 account_status 返回刷新会话态。 */
export function applySnapshot(snapshot: AccountSnapshot): void {
  state.snapshot = snapshot;
  state.error = null;
}

/** 缓存服务端 LLM 默认配置。 */
export function applyLlmDefaults(defaults: LlmDefault[]): void {
  state.llmDefaults = defaults;
}

/** 设置加载态。 */
export function setLoading(loading: boolean): void {
  state.loading = loading;
}

/** 设置/清除错误文案。 */
export function setError(message: string | null): void {
  state.error = message;
}

/** 是否已登录。 */
export function isLoggedIn(): boolean {
  return state.snapshot?.loggedIn === true;
}

export const accountStore = state;
