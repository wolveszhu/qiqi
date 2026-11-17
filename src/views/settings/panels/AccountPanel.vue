<script setup lang="ts">
/**
 * 账户面板（设置窗口 B）：登录 / 注册 / 找回 / 已登录四态。
 *
 * 令牌与凭据均由 Rust 侧持有（keyring + 内存），本组件只收展示快照；
 * 所有文案走 i18n 中英双语，样式沿用 Jelly-Toy token。
 */

import { computed, onMounted, onUnmounted, ref } from "vue";
import { useI18n } from "vue-i18n";

import {
  getAccountStatus,
  loginAccount,
  logoutAccount,
  registerAccount,
  resetAccountPassword,
  sendAccountCode,
} from "../../../api/account";
import { normalizeError } from "../../../api/client";
import { pushToast } from "../../../composables/useToast";
import {
  accountStore,
  applySnapshot,
  setError,
  setLoading,
} from "../../../state/account";

const { t } = useI18n();

type Mode = "login" | "register" | "reset";
const mode = ref<Mode>("login");

const email = ref("");
const password = ref("");
const code = ref("");
const displayName = ref("");
const newPassword = ref("");
const cooldown = ref(0);
const busy = computed(() => accountStore.loading);
const loggedIn = computed(() => accountStore.snapshot?.loggedIn === true);
let cooldownTimer: ReturnType<typeof setInterval> | null = null;

onMounted(async (): Promise<void> => {
  try {
    applySnapshot(await getAccountStatus());
  } catch (e: unknown) {
    setError(normalizeError(e).message);
  }
});

onUnmounted((): void => {
  if (cooldownTimer) clearInterval(cooldownTimer);
});

/** 切换表单模式，清空输入与错误。 */
function switchMode(next: Mode): void {
  mode.value = next;
  code.value = "";
  setError(null);
}

/** 发送验证码（注册/找回共用）。 */
async function onSendCode(): Promise<void> {
  if (!isValidEmail(email.value)) {
    pushToast(t("account.error.invalidEmail"), "error");
    return;
  }
  if (cooldown.value > 0) return;
  try {
    await sendAccountCode(email.value, mode.value === "reset" ? "reset" : "register");
    pushToast(t("account.error.sendSuccess"), "ok");
    cooldown.value = 60;
    cooldownTimer = setInterval(() => {
      cooldown.value -= 1;
      if (cooldown.value <= 0 && cooldownTimer) {
        clearInterval(cooldownTimer);
        cooldownTimer = null;
      }
    }, 1000);
  } catch (e: unknown) {
    pushToast(normalizeError(e).message, "error");
  }
}

/** 提交登录/注册/找回。 */
async function onSubmit(): Promise<void> {
  if (!isValidEmail(email.value)) {
    pushToast(t("account.error.invalidEmail"), "error");
    return;
  }
  if (mode.value === "reset") {
    if (!code.value.trim()) {
      pushToast(t("account.error.codeRequired"), "error");
      return;
    }
    if (newPassword.value.length < 8) {
      pushToast(t("account.error.weakPassword"), "error");
      return;
    }
  } else if (mode.value === "register") {
    if (password.value.length < 8) {
      pushToast(t("account.error.weakPassword"), "error");
      return;
    }
    if (!code.value.trim()) {
      pushToast(t("account.error.codeRequired"), "error");
      return;
    }
  } else if (password.value.length < 8) {
    pushToast(t("account.error.weakPassword"), "error");
    return;
  }

  setLoading(true);
  setError(null);
  try {
    if (mode.value === "login") {
      applySnapshot(await loginAccount(email.value, password.value));
      pushToast(t("account.error.loginSuccess"), "ok");
    } else if (mode.value === "register") {
      applySnapshot(
        await registerAccount({
          email: email.value,
          password: password.value,
          code: code.value,
          displayName:
            displayName.value.trim() || `${accountStore.snapshot?.displayName ?? ""}`,
        }),
      );
      pushToast(t("account.error.registerSuccess"), "ok");
    } else {
      await resetAccountPassword(email.value, code.value, newPassword.value);
      pushToast(t("account.error.resetSuccess"), "ok");
      switchMode("login");
    }
    password.value = "";
    code.value = "";
    newPassword.value = "";
  } catch (e: unknown) {
    const err = normalizeError(e);
    setError(err.message);
    pushToast(err.message, "error");
  } finally {
    setLoading(false);
  }
}

/** 登出。 */
async function onLogout(): Promise<void> {
  setLoading(true);
  try {
    applySnapshot(await logoutAccount());
    pushToast(t("account.error.logoutSuccess"), "ok");
  } catch (e: unknown) {
    pushToast(normalizeError(e).message, "error");
  } finally {
    setLoading(false);
  }
}

function isValidEmail(value: string): boolean {
  return /^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(value.trim());
}
</script>

<template>
  <section class="account-panel">
    <h2 class="account-panel__title">{{ t("account.title") }}</h2>
    <p class="account-panel__hint">{{ t("account.anonymousHint") }}</p>

    <div
      v-if="loggedIn"
      class="account-card"
    >
      <div class="account-card__badge">✓ {{ t("account.loggedInAs") }}</div>
      <div class="account-card__row">
        <span class="account-card__label">{{ t("account.displayName") }}</span>
        <span class="account-card__value">{{ accountStore.snapshot?.displayName }}</span>
      </div>
      <div class="account-card__row">
        <span class="account-card__label">{{ t("account.email") }}</span>
        <span class="account-card__value">{{ accountStore.snapshot?.emailMask }}</span>
      </div>
      <div class="account-card__row">
        <span class="account-card__label">{{ t("account.userIdLabel") }}</span>
        <span class="account-card__value">#{{ accountStore.snapshot?.userId }}</span>
      </div>
      <p class="account-card__note">{{ t("account.usageHint") }}</p>
      <button
        class="btn btn--ghost"
        type="button"
        :disabled="busy"
        @click="onLogout"
      >
        {{ t("account.logout") }}
      </button>
    </div>

    <div
      v-else
      class="account-card"
    >
      <div class="account-tabs">
        <button
          class="account-tabs__item"
          :class="{ 'is-active': mode === 'login' }"
          type="button"
          @click="switchMode('login')"
        >
          {{ t("account.tabLogin") }}
        </button>
        <button
          class="account-tabs__item"
          :class="{ 'is-active': mode === 'register' }"
          type="button"
          @click="switchMode('register')"
        >
          {{ t("account.tabRegister") }}
        </button>
        <button
          class="account-tabs__item"
          :class="{ 'is-active': mode === 'reset' }"
          type="button"
          @click="switchMode('reset')"
        >
          {{ t("account.tabReset") }}
        </button>
      </div>

      <form
        class="account-form"
        @submit.prevent="onSubmit"
      >
        <label class="field">
          <span class="field__label">{{ t("account.email") }}</span>
          <input
            v-model="email"
            class="field__input"
            type="email"
            autocomplete="email"
            :placeholder="t('account.emailPlaceholder')"
          />
        </label>

        <label
          v-if="mode === 'register'"
          class="field"
        >
          <span class="field__label">{{ t("account.displayName") }}</span>
          <input
            v-model="displayName"
            class="field__input"
            type="text"
            maxlength="24"
            :placeholder="t('account.displayNameHint')"
          />
        </label>

        <label
          v-if="mode !== 'reset'"
          class="field"
        >
          <span class="field__label">{{ t("account.password") }}</span>
          <input
            v-model="password"
            class="field__input"
            type="password"
            autocomplete="current-password"
            :placeholder="t('account.passwordPlaceholder')"
          />
        </label>

        <label
          v-if="mode === 'reset'"
          class="field"
        >
          <span class="field__label">{{ t("account.newPassword") }}</span>
          <input
            v-model="newPassword"
            class="field__input"
            type="password"
            autocomplete="new-password"
            :placeholder="t('account.passwordPlaceholder')"
          />
        </label>

        <div
          v-if="mode !== 'login'"
          class="field"
        >
          <span class="field__label">{{ t("account.code") }}</span>
          <div class="field__row">
            <input
              v-model="code"
              class="field__input"
              type="text"
              maxlength="6"
              inputmode="numeric"
              :placeholder="t('account.codePlaceholder')"
            />
            <button
              class="btn btn--soft"
              type="button"
              :disabled="cooldown > 0 || busy"
              @click="onSendCode"
            >
              {{
                cooldown > 0
                  ? t("account.resendIn", { s: cooldown })
                  : t("account.sendCode")
              }}
            </button>
          </div>
        </div>

        <p
          v-if="accountStore.error"
          class="account-form__error"
        >
          {{ accountStore.error }}
        </p>

        <button
          class="btn btn--primary"
          type="submit"
          :disabled="busy"
        >
          {{
            busy
              ? t("account.logging")
              : mode === "login"
                ? t("account.submitLogin")
                : mode === "register"
                  ? t("account.submitRegister")
                  : t("account.submitReset")
          }}
        </button>
      </form>
    </div>
  </section>
</template>

<style scoped>
.account-panel {
  display: flex;
  flex-direction: column;
  gap: 16px;
  max-width: 560px;
}
.account-panel__title {
  margin: 0;
  font-size: 18px;
  font-weight: 700;
  color: var(--ink);
}
.account-panel__hint {
  margin: 0;
  font-size: 13px;
  line-height: 1.6;
  color: var(--ink-soft);
}
.account-card {
  display: flex;
  flex-direction: column;
  gap: 14px;
  padding: 22px;
  background: var(--bg-soft);
  border: 1px solid var(--line);
  border-radius: var(--r-md);
  box-shadow: var(--shadow-card);
}
.account-card__badge {
  align-self: flex-start;
  padding: 4px 12px;
  font-size: 13px;
  font-weight: 700;
  color: var(--matcha-deep);
  background: var(--matcha-soft);
  border-radius: 999px;
}
.account-card__row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  padding-bottom: 10px;
  border-bottom: 1px solid var(--line);
}
.account-card__label {
  font-size: 13px;
  color: var(--ink-soft);
}
.account-card__value {
  font-size: 14px;
  font-weight: 600;
  color: var(--ink);
  word-break: break-all;
}
.account-card__note {
  margin: 0;
  font-size: 12px;
  line-height: 1.6;
  color: var(--ink-soft);
}
.account-tabs {
  display: flex;
  gap: 6px;
  padding: 4px;
  background: var(--bg-page);
  border-radius: var(--r-sm);
}
.account-tabs__item {
  flex: 1;
  padding: 8px 10px;
  font-size: 13px;
  font-weight: 600;
  color: var(--ink-soft);
  background: transparent;
  border: none;
  border-radius: var(--r-sm);
  cursor: pointer;
  transition:
    background 0.18s ease,
    color 0.18s ease;
}
.account-tabs__item:hover {
  color: var(--matcha-deep);
}
.account-tabs__item.is-active {
  color: var(--matcha-deep);
  background: var(--bg-window);
  box-shadow: var(--shadow-card);
}
.account-form {
  display: flex;
  flex-direction: column;
  gap: 14px;
}
.field {
  display: flex;
  flex-direction: column;
  gap: 6px;
}
.field__label {
  font-size: 13px;
  font-weight: 600;
  color: var(--ink);
}
.field__row {
  display: flex;
  gap: 8px;
}
.field__input {
  flex: 1;
  min-width: 0;
  padding: 10px 12px;
  font-size: 14px;
  color: var(--ink);
  background: var(--bg-window);
  border: 1px solid var(--line);
  border-radius: var(--r-sm);
  outline: none;
  transition:
    border-color 0.18s ease,
    box-shadow 0.18s ease;
}
.field__input::placeholder {
  color: var(--ink-soft);
}
.field__input:focus {
  border-color: var(--matcha);
  box-shadow: 0 0 0 3px var(--matcha-soft);
}
.account-form__error {
  margin: 0;
  font-size: 12px;
  color: var(--peach-deep);
}
.btn {
  padding: 10px 16px;
  font-size: 13px;
  font-weight: 700;
  border-radius: var(--r-sm);
  border: none;
  cursor: pointer;
  transition:
    transform 0.15s ease,
    filter 0.15s ease;
}
.btn:disabled {
  opacity: 0.55;
  cursor: not-allowed;
}
.btn:not(:disabled):hover {
  transform: translateY(-1px);
  filter: brightness(1.04);
}
.btn--primary {
  color: #fff;
  background: var(--matcha-deep);
}
.btn--soft {
  color: var(--matcha-deep);
  background: var(--matcha-soft);
  white-space: nowrap;
}
.btn--ghost {
  align-self: flex-start;
  color: var(--peach-deep);
  background: var(--bg-window);
  border: 1px solid var(--line);
}
</style>
