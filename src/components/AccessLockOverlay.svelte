<script lang="ts">
  // 锁定遮罩（spec `app-access-lock`）：盖住整个应用内容，阻止点击与 Tab 焦点漏到下层；
  // 输入正确访问密码后由 store 解除并重置无操作计时。
  import { onMount, tick } from 'svelte';
  import { Eye, EyeOff, Lock } from 'lucide-svelte';
  import { t } from '../lib/i18n';
  import { unlockWithPassword } from '../lib/store';

  let password = '';
  let error = false;
  let busy = false;
  let showPassword = false;
  let inputEl: HTMLInputElement | null = null;
  let eyeEl: HTMLButtonElement | null = null;
  let submitEl: HTMLButtonElement | null = null;

  onMount(() => {
    void tick().then(() => inputEl?.focus());
  });

  async function submit(): Promise<void> {
    if (busy || !password) return;
    busy = true;
    try {
      const ok = await unlockWithPassword(password);
      if (ok) {
        password = '';
        error = false;
      } else {
        error = true;
        inputEl?.focus();
        inputEl?.select();
      }
    } finally {
      busy = false;
    }
  }

  function onInput(e: Event): void {
    password = (e.currentTarget as HTMLInputElement).value;
    if (error) error = false;
  }

  /**
   * 眼睛切换：切换 `type` 可能重置光标位置；记下选区，切回后把焦点与光标还给原处。
   * 入口在 mousedown 阶段阻止默认行为（模板里），指针点击不会把焦点从输入框抢走。
   */
  async function toggleVisible(): Promise<void> {
    const el = inputEl;
    const hadFocus = document.activeElement === el;
    const start = el?.selectionStart ?? null;
    const end = el?.selectionEnd ?? null;
    showPassword = !showPassword;
    await tick();
    if (hadFocus && el) {
      el.focus();
      if (start !== null && end !== null) el.setSelectionRange(start, end);
    }
  }

  /** 遮罩内只有输入框、眼睛与解锁键：Tab 在它们之间循环，不把焦点送到遮罩之外。 */
  function trapTab(e: KeyboardEvent): void {
    if (e.key !== 'Tab') return;
    const focusables: HTMLElement[] = [];
    if (inputEl) focusables.push(inputEl);
    if (eyeEl && !eyeEl.disabled) focusables.push(eyeEl);
    if (submitEl && !submitEl.disabled) focusables.push(submitEl);
    if (!focusables.length) return;
    e.preventDefault();
    const current = document.activeElement as HTMLElement | null;
    const index = current ? focusables.indexOf(current) : -1;
    const next =
      index < 0
        ? e.shiftKey
          ? focusables.length - 1
          : 0
        : (index + (e.shiftKey ? -1 : 1) + focusables.length) %
          focusables.length;
    focusables[next]?.focus();
  }
</script>

<div
  class="lock-overlay"
  role="dialog"
  aria-modal="true"
  aria-labelledby="lock-title"
>
  <form class="lock-card" on:submit|preventDefault={submit}>
    <!-- 图标与标题整行可拖：锁定遮罩盖住自绘标题栏时，仍能移动主窗体（与其它弹窗同一写法）。 -->
    <div class="lock-drag-head" data-tauri-drag-region="deep">
      <div class="lock-icon" aria-hidden="true"><Lock /></div>
      <h2 id="lock-title">{$t('lock.title')}</h2>
    </div>
    <p class="lock-sub">{$t('lock.subtitle')}</p>
    <div class="lock-input-wrap">
      <input
        class="lock-input"
        type={showPassword ? 'text' : 'password'}
        value={password}
        bind:this={inputEl}
        on:input={onInput}
        on:keydown={trapTab}
        placeholder={$t('lock.placeholder')}
        autocomplete="current-password"
        spellcheck="false"
        aria-label={$t('lock.placeholder')}
      />
      <button
        type="button"
        class="access-eye"
        bind:this={eyeEl}
        aria-label={showPassword ? $t('lock.hide') : $t('lock.show')}
        aria-pressed={showPassword}
        on:mousedown|preventDefault
        on:click={() => void toggleVisible()}
        on:keydown={trapTab}
      >
        {#if showPassword}<EyeOff />{:else}<Eye />{/if}
      </button>
    </div>
    {#if error}
      <p class="lock-error" role="alert">{$t('lock.error')}</p>
    {/if}
    <button
      class="btn primary lock-submit"
      type="submit"
      bind:this={submitEl}
      on:keydown={trapTab}
      disabled={busy || !password}
    >
      {$t('lock.unlock')}
    </button>
  </form>
</div>
