<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import { listen, type UnlistenFn } from '@tauri-apps/api/event';
  import { Check, X } from 'lucide-svelte';
  import { applyLanguage, t } from '../lib/i18n';
  import {
    EVENT_CONTROLLER_UPDATE,
    controllerKey,
    controllerPainted,
    controllerScreenshot,
    controllerSelfSession,
    getConfig,
  } from '../lib/api';
  import { CONTROLLER_BUTTONS } from '../lib/controllerCatalog';
  import {
    DEFAULT_CONTROLLER_PREFS,
    resolveControllerPrefs,
  } from '../lib/controllerPrefs';
  import { applyAppearance } from '../lib/theme';
  import { applyUiScale } from '../lib/scale';
  import { applyFontStacks } from '../lib/fonts';
  import { DEFAULT_DEVICE_PAGE_CONTROLS } from '../lib/devicePageControls';
  import { errorText } from '../lib/message';
  import type {
    ControllerButtonId,
    ControllerPrefs,
    ControllerUpdate,
  } from '../lib/types';

  let sessionId: string | null = null;
  let prefs: ControllerPrefs = { ...DEFAULT_CONTROLLER_PREFS };
  let freeDrag = false;
  let feedback: { id: ControllerButtonId; kind: 'ok' | 'error'; text: string } | null = null;
  let feedbackTimer: ReturnType<typeof setTimeout> | null = null;
  let lastScreenshotPath: string | null = null;
  let screenshotBusy = false;
  const unlisteners: UnlistenFn[] = [];

  function showFeedback(id: ControllerButtonId, kind: 'ok' | 'error', text: string): void {
    feedback = { id, kind, text };
    if (feedbackTimer) clearTimeout(feedbackTimer);
    feedbackTimer = setTimeout(() => {
      feedback = null;
      feedbackTimer = null;
    }, 1400);
  }

  function titleOf(id: ControllerButtonId): string {
    const base = $t(CONTROLLER_BUTTONS[id].labelKey);
    if (id !== 'screenshot') return base;
    if (feedback?.id === 'screenshot') return feedback.text;
    if (lastScreenshotPath) {
      return $t('controller.window.screenshotSaved', { path: lastScreenshotPath });
    }
    return base;
  }

  async function press(id: ControllerButtonId): Promise<void> {
    if (!sessionId) return;
    const meta = CONTROLLER_BUTTONS[id];
    if (meta.action.kind === 'screenshot') {
      if (screenshotBusy) return;
      screenshotBusy = true;
      try {
        const result = await controllerScreenshot(sessionId);
        lastScreenshotPath = result.path;
        showFeedback(
          id,
          'ok',
          $t('controller.window.screenshotSaved', { path: result.path }),
        );
      } catch (e) {
        showFeedback(id, 'error', errorText(e));
      } finally {
        screenshotBusy = false;
      }
      return;
    }
    try {
      await controllerKey(sessionId, id);
    } catch (e) {
      showFeedback(id, 'error', errorText(e));
    }
  }

  function applyUi(update: ControllerUpdate): void {
    applyAppearance({
      language: update.language,
      theme: update.theme,
      accent: update.accent,
      uiScale: update.uiScale,
      deviceListDensity: 'detailed',
      devicePageControls: { ...DEFAULT_DEVICE_PAGE_CONTROLS },
      uiFont: null,
      codeFont: null,
    });
    applyLanguage(update.language);
    void applyUiScale(update.uiScale);
  }

  /**
   * 窗口刚创建时后端可能还没把 label→session 登记进控制器表（WebView 先于 Rust 收尾加载），
   * 短暂重试几次，避免控制器页面因一次 null 就永久停在无会话状态。
   */
  async function selfSessionWithRetry(): Promise<Awaited<ReturnType<typeof controllerSelfSession>>> {
    for (let i = 0; i < 10; i += 1) {
      const info = await controllerSelfSession().catch(() => null);
      if (info) return info;
      await new Promise((resolve) => setTimeout(resolve, 50));
    }
    return null;
  }

  onMount(async () => {
    const [info, cfg] = await Promise.all([
      selfSessionWithRetry(),
      getConfig().catch(() => null),
    ]);
    if (cfg) {
      prefs = resolveControllerPrefs(cfg.controller);
      applyAppearance(cfg.ui);
      applyLanguage(cfg.ui.language);
      applyFontStacks({ uiFont: cfg.ui.uiFont, codeFont: cfg.ui.codeFont });
      void applyUiScale(cfg.ui.uiScale);
    }
    if (!info) return;
    sessionId = info.sessionId;
    freeDrag = info.freeDrag;

    unlisteners.push(
      await listen<ControllerUpdate>(EVENT_CONTROLLER_UPDATE, (event) => {
        const update = event.payload;
        prefs = resolveControllerPrefs({
          ...prefs,
          enabled: update.enabled,
          disabled: update.disabled,
          dock: update.dock,
        });
        applyUi(update);
      }),
    );

    // 两帧后再告诉后端「已经画出来了」，避免窗口先显示、内容后到。
    requestAnimationFrame(() => {
      requestAnimationFrame(() => {
        void controllerPainted().catch(() => {});
      });
    });
  });

  onDestroy(() => {
    if (feedbackTimer) clearTimeout(feedbackTimer);
    for (const unlisten of unlisteners) unlisten();
  });

  $: horizontal = prefs.dock === 'bottom';
</script>

<div
  class="ctrl"
  class:horizontal
  role="toolbar"
  aria-orientation={horizontal ? 'horizontal' : 'vertical'}
  aria-label={$t('controller.window.aria')}
>
  {#if freeDrag}
    <div class="drag-bg" data-tauri-drag-region></div>
  {/if}
  {#each prefs.enabled as id (id)}
    {@const meta = CONTROLLER_BUTTONS[id]}
    <button
      type="button"
      class:ok={feedback?.id === id && feedback.kind === 'ok'}
      class:error={feedback?.id === id && feedback.kind === 'error'}
      title={titleOf(id)}
      aria-label={titleOf(id)}
      on:click={() => press(id)}
    >
      {#if feedback?.id === id && feedback.kind === 'ok'}
        <Check />
      {:else if feedback?.id === id && feedback.kind === 'error'}
        <X />
      {:else}
        <svelte:component this={meta.icon} />
      {/if}
    </button>
  {/each}
  <span class="sr-only" aria-live="polite">{feedback?.text ?? ''}</span>
</div>

<style>
  :global(html),
  :global(body) {
    margin: 0;
    padding: 0;
    background: var(--panel);
    overflow: hidden;
  }

  .ctrl {
    position: relative;
    box-sizing: border-box;
    width: 100%;
    height: 100%;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 4px;
    padding: 5px;
    background: var(--panel);
    box-shadow: inset 0 0 0 1px var(--border);
    overflow: hidden;
  }

  .ctrl.horizontal {
    flex-direction: row;
    flex-wrap: wrap;
    align-content: center;
  }

  .drag-bg {
    position: absolute;
    inset: 0;
    z-index: 0;
  }

  button {
    position: relative;
    z-index: 1;
    flex: 0 0 35px;
    width: 35px;
    height: 35px;
    display: grid;
    place-items: center;
    border: 0;
    border-radius: 6px;
    background: transparent;
    color: var(--text-dim);
    cursor: pointer;
    padding: 0;
  }

  button:hover {
    background: var(--accent-soft);
    color: var(--text);
  }

  button:active {
    background: var(--accent-soft);
  }

  button.ok {
    color: var(--success);
  }

  button.error {
    color: var(--danger);
  }

  button :global(svg) {
    width: 18px;
    height: 18px;
  }

  .sr-only {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip: rect(0 0 0 0);
    white-space: nowrap;
  }
</style>
