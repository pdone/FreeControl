<script lang="ts">
  // 弹窗底部悬浮提示：可堆叠、可换行；成功 / 信息 4 秒、警告 / 错误 6 秒。
  // 每条按 id 原地管理计时：新内容追加为一条新气泡（不重挂旧气泡），
  // 相同内容只递增 refresh 重置该条的计时，避免启动应用 / 连续恢复默认时闪烁。
  import { onDestroy } from 'svelte';
  import { fade, fly } from 'svelte/transition';
  import { X } from 'lucide-svelte';
  import { t } from '../lib/i18n';
  import { DIALOG_FADE, prefersReducedMotion } from '../lib/motion';

  type ToastKind = 'success' | 'warning' | 'error';
  type ToastItem = { id: number; kind: ToastKind; text: string; refresh: number };

  export let toasts: ToastItem[] = [];
  export let onDismiss: (id: number) => void = () => {};

  const TOAST_IN = { y: prefersReducedMotion ? 0 : 8, duration: prefersReducedMotion ? 1 : 180 };
  const TOAST_MS_SUCCESS = 4000;
  const TOAST_MS_WARN = 6000;

  type TimerState = {
    timer: ReturnType<typeof setTimeout> | null;
    deadline: number;
    remaining: number;
    refresh: number;
  };
  const timers = new Map<number, TimerState>();

  $: polite = toasts.filter((item) => item.kind !== 'error');
  $: errors = toasts.filter((item) => item.kind === 'error');
  $: syncTimers(toasts);

  function duration(kind: ToastKind): number {
    return kind === 'success' ? TOAST_MS_SUCCESS : TOAST_MS_WARN;
  }

  function arm(item: ToastItem, remaining: number): void {
    const timer = setTimeout(() => {
      timers.delete(item.id);
      onDismiss(item.id);
    }, remaining);
    timers.set(item.id, {
      timer,
      deadline: Date.now() + remaining,
      remaining,
      refresh: item.refresh,
    });
  }

  function syncTimers(items: ToastItem[]): void {
    const live = new Set(items.map((item) => item.id));
    for (const [id, state] of timers) {
      if (live.has(id)) continue;
      if (state.timer) clearTimeout(state.timer);
      timers.delete(id);
    }
    for (const item of items) {
      const state = timers.get(item.id);
      if (!state) {
        arm(item, duration(item.kind));
      } else if (state.refresh !== item.refresh) {
        arm(item, duration(item.kind));
      }
    }
  }

  function pause(id: number): void {
    const state = timers.get(id);
    if (!state?.timer) return;
    clearTimeout(state.timer);
    state.timer = null;
    state.remaining = Math.max(0, state.deadline - Date.now());
  }

  function resume(id: number): void {
    const state = timers.get(id);
    if (!state || state.timer) return;
    const item = toasts.find((entry) => entry.id === id);
    if (!item) return;
    const timer = setTimeout(() => {
      timers.delete(id);
      onDismiss(id);
    }, state.remaining);
    timers.set(id, {
      timer,
      deadline: Date.now() + state.remaining,
      remaining: state.remaining,
      refresh: item.refresh,
    });
  }

  onDestroy(() => {
    for (const state of timers.values()) {
      if (state.timer) clearTimeout(state.timer);
    }
    timers.clear();
  });
</script>

<div class="dialog-toast-stack">
  <div class="dialog-toast-host" role="status" aria-live="polite" aria-atomic="false">
    {#each polite as item (item.id)}
      <div
        class="dialog-toast app-toast {item.kind}"
        role="group"
        in:fly={TOAST_IN}
        out:fade={DIALOG_FADE}
        on:mouseenter={() => pause(item.id)}
        on:mouseleave={() => resume(item.id)}
        on:focusin={() => pause(item.id)}
        on:focusout={() => resume(item.id)}
      >
        <span class="dialog-toast-text">{item.text}</span>
        {#if item.kind !== 'success'}
          <button
            class="dialog-toast-close"
            type="button"
            aria-label={$t('about.close')}
            on:click={() => onDismiss(item.id)}
          >
            <X />
          </button>
        {/if}
      </div>
    {/each}
  </div>

  <div class="dialog-toast-host" role="alert" aria-live="assertive" aria-atomic="false">
    {#each errors as item (item.id)}
      <div
        class="dialog-toast app-toast error"
        role="group"
        in:fly={TOAST_IN}
        out:fade={DIALOG_FADE}
        on:mouseenter={() => pause(item.id)}
        on:mouseleave={() => resume(item.id)}
        on:focusin={() => pause(item.id)}
        on:focusout={() => resume(item.id)}
      >
        <span class="dialog-toast-text">{item.text}</span>
        <button
          class="dialog-toast-close"
          type="button"
          aria-label={$t('about.close')}
          on:click={() => onDismiss(item.id)}
        >
          <X />
        </button>
      </div>
    {/each}
  </div>
</div>
