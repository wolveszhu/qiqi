import { describe, it, expect, beforeEach } from "vitest";

import {
  accountStore,
  applyLlmDefaults,
  applySnapshot,
  isLoggedIn,
  setError,
  setLoading,
} from "../../state/account";
import type { AccountSnapshot } from "../../api/types";

const anonymous: AccountSnapshot = {
  anonymousId: "anon-123",
  userId: null,
  emailMask: null,
  displayName: "七七_a1b2c3",
  loggedIn: false,
};

const signedIn: AccountSnapshot = {
  ...anonymous,
  userId: "42",
  emailMask: "u***@qq.com",
  loggedIn: true,
};

describe("accountStore 账户会话态", () => {
  beforeEach(() => {
    applySnapshot(anonymous);
    applyLlmDefaults([]);
    setLoading(false);
    setError(null);
  });

  it("applySnapshot 刷新身份并清空错误", () => {
    setError("旧错误");
    applySnapshot(signedIn);
    expect(accountStore.snapshot?.userId).toBe("42");
    expect(accountStore.error).toBeNull();
    expect(isLoggedIn()).toBe(true);
  });

  it("匿名快照报告未登录", () => {
    applySnapshot(anonymous);
    expect(isLoggedIn()).toBe(false);
    expect(accountStore.snapshot?.displayName).toBe("七七_a1b2c3");
  });

  it("加载态与错误态可独立设置", () => {
    setLoading(true);
    setError("网络错误");
    expect(accountStore.loading).toBe(true);
    expect(accountStore.error).toBe("网络错误");
  });

  it("LLM 默认配置缓存可写入", () => {
    applyLlmDefaults([
      {
        providerId: "deepseek",
        baseUrl: "https://api.deepseek.com/v1",
        model: "deepseek-chat",
        isDefault: true,
      },
    ]);
    expect(accountStore.llmDefaults).toHaveLength(1);
    expect(accountStore.llmDefaults[0].providerId).toBe("deepseek");
  });
});
