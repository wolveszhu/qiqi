// @vitest-environment happy-dom
import { describe, it, expect, vi, beforeEach } from "vitest";
import { mount, flushPromises } from "@vue/test-utils";

import AccountPanel from "../../views/settings/panels/AccountPanel.vue";
import { applySnapshot } from "../../state/account";
import type { AccountSnapshot } from "../../api/types";

const mockStatus = vi.hoisted(() => vi.fn());
const mockLogin = vi.fn();
const mockRegister = vi.fn();
const mockReset = vi.fn();
const mockSendCode = vi.fn();
const mockLogout = vi.fn();
const mockToast = vi.hoisted(() => vi.fn());

vi.mock("../../api/account", () => ({
  getAccountStatus: () => mockStatus(),
  loginAccount: (...args: unknown[]) => mockLogin(...args),
  registerAccount: (...args: unknown[]) => mockRegister(...args),
  resetAccountPassword: (...args: unknown[]) => mockReset(...args),
  sendAccountCode: (...args: unknown[]) => mockSendCode(...args),
  logoutAccount: () => mockLogout(),
}));

vi.mock("../../composables/useToast", () => ({
  pushToast: (...args: unknown[]) => mockToast(...args),
}));

const signedIn: AccountSnapshot = {
  anonymousId: "anon-1",
  userId: "42",
  emailMask: "u***@qq.com",
  displayName: "七七_abc12345",
  loggedIn: true,
};
const anonymous: AccountSnapshot = {
  anonymousId: "anon-1",
  userId: null,
  emailMask: null,
  displayName: "七七_abc12345",
  loggedIn: false,
};

describe("AccountPanel 账户面板", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    mockStatus.mockResolvedValue(anonymous);
    mockLogin.mockResolvedValue(signedIn);
    mockRegister.mockResolvedValue(signedIn);
    mockReset.mockResolvedValue(undefined);
    mockSendCode.mockResolvedValue(undefined);
    mockLogout.mockResolvedValue(anonymous);
  });

  it("未登录态渲染登录/注册/找回三 Tab 与登录表单", async () => {
    const w = mount(AccountPanel);
    await flushPromises();
    expect(w.findAll(".account-tabs__item")).toHaveLength(3);
    expect(w.find("input[type='email']").exists()).toBe(true);
    expect(w.find("input[type='password']").exists()).toBe(true);
    // 登录态无验证码输入
    expect(w.text()).not.toContain("验证码");
  });

  it("切到注册 Tab 显示用户名与验证码输入", async () => {
    const w = mount(AccountPanel);
    await flushPromises();
    const tabs = w.findAll(".account-tabs__item");
    await tabs[1].trigger("click");
    expect(w.text()).toContain("用户名");
    expect(w.text()).toContain("验证码");
    // 注册有两个密码/确认相关输入（密码 + 验证码）
    expect(w.find("input[type='text']").exists()).toBe(true);
  });

  it("已登录态显示邮箱掩码、用户名与登出按钮", async () => {
    mockStatus.mockResolvedValue(signedIn);
    const w = mount(AccountPanel);
    await flushPromises();
    expect(w.text()).toContain("u***@qq.com");
    expect(w.text()).toContain("七七_abc12345");
    expect(w.text()).toContain("退出登录");
    expect(w.find(".account-tabs").exists()).toBe(false);
  });

  it("登出调用 logoutAccount 并回到匿名态", async () => {
    mockStatus.mockResolvedValue(signedIn);
    const w = mount(AccountPanel);
    await flushPromises();
    applySnapshot(signedIn);
    await w.find(".btn--ghost").trigger("click");
    await flushPromises();
    expect(mockLogout).toHaveBeenCalledOnce();
  });
});
