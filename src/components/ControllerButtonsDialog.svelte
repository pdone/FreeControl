<script lang="ts">
  // 全局控制器按钮配置：两个分组、chip flex 换行、手柄拖动排序 / 跨区启停。
  import { onDestroy, onMount } from 'svelte';
  import { createEventDispatcher } from 'svelte';
  import { fade } from 'svelte/transition';
  import { Gamepad2, GripVertical, X } from 'lucide-svelte';
  import { t } from '../lib/i18n';
  import { DIALOG_FADE, DIALOG_SCALE, dialogScale } from '../lib/motion';
  import { backdropClose } from '../lib/backdrop';
  import { applyControllerPrefs, config } from '../lib/store';
  import { CONTROLLER_BUTTONS } from '../lib/controllerCatalog';
  import {
    DEFAULT_CONTROLLER_ENABLED,
    DEFAULT_CONTROLLER_PREFS,
    moveControllerButton,
    resolveControllerPrefs,
    toggleControllerButton,
  } from '../lib/controllerPrefs';
  import type { ControllerButtonId, ControllerPrefs } from '../lib/types';

  type Zone = 'enabled' | 'disabled';
  type Hover = { id: ControllerButtonId | null; zone: Zone; before: boolean } | null;
  const ZONES: Zone[] = ['enabled', 'disabled'];

  const dispatch = createEventDispatcher<{ close: void }>();
  let closeBtn: HTMLButtonElement;
  let notice = '';
  let noticeTimer: ReturnType<typeof setTimeout> | null = null;
  let drag: {
    id: ControllerButtonId;
    zone: Zone;
    pointerId: number;
    startX: number;
    startY: number;
    active: boolean;
  } | null = null;
  let hover: Hover = null;
  /** 被拖 chip 与跟随指针的浮层（浮层是 chip 的快照，不参与布局与命中测试）。 */
  let dragChipEl: HTMLElement | null = null;
  let ghostEl: HTMLElement | null = null;
  let ghostOffsetX = 0;
  let ghostOffsetY = 0;

  $: prefs = resolveControllerPrefs($config?.controller);

  function flash(text: string): void {
    notice = text;
    if (noticeTimer) clearTimeout(noticeTimer);
    noticeTimer = setTimeout(() => {
      notice = '';
      noticeTimer = null;
    }, 2200);
  }

  function close(): void {
    dispatch('close');
  }

  /** 恢复第一代八键默认启用与默认排序；自动显示 / 吸附位置保持用户当前选择。 */
  function resetDefaults(): void {
    applyControllerPrefs({
      ...prefs,
      enabled: [...DEFAULT_CONTROLLER_ENABLED],
      disabled: [...DEFAULT_CONTROLLER_PREFS.disabled],
    });
    flash($t('controller.dialog.resetDone'));
  }

  function onKeydown(e: KeyboardEvent): void {
    if (e.key === 'Escape') {
      e.preventDefault();
      close();
    }
  }

  function zoneList(source: ControllerPrefs, zone: Zone): ControllerButtonId[] {
    return source[zone];
  }

  function targetIndex(zone: Zone, target: Hover): number {
    const list = zoneList(prefs, zone).filter((id) => id !== drag?.id);
    if (!target || !target.id) return list.length;
    const index = list.indexOf(target.id);
    if (index < 0) return list.length;
    return index + (target.before ? 0 : 1);
  }

  function beginDrag(e: PointerEvent, id: ControllerButtonId, zone: Zone): void {
    if (e.button !== 0) return;
    e.preventDefault();
    e.stopPropagation();
    // 清掉上一次可能残留的浮层，避免合成事件 / 窗口失焦后叠出多份。
    removeGhost();
    // 整个 chip 都是拖动热区；不再只从手柄启动。不使用 pointer capture，
    // 由 window 捕获阶段监听接管后续移动，手柄被重新渲染也不会丢事件。
    dragChipEl = (e.currentTarget as HTMLElement).closest<HTMLElement>('[data-chip-id]');
    drag = {
      id,
      zone,
      pointerId: e.pointerId,
      startX: e.clientX,
      startY: e.clientY,
      active: false,
    };
    hover = { id: null, zone, before: false };
    window.addEventListener('pointermove', onPointerMove, true);
    window.addEventListener('pointerup', onPointerUp, true);
    window.addEventListener('pointercancel', onPointerCancel, true);
    window.addEventListener('blur', onWindowBlur);
  }

  /** 越过 5px 激活阈值后给被拖 chip 做一份浮层，和拖动设备行同一套节奏。 */
  function startGhost(clientX: number, clientY: number): void {
    const chip =
      dragChipEl ??
      document.querySelector<HTMLElement>(
        `[data-chip-id="${CSS.escape(drag?.id ?? '')}"]`,
      );
    if (!chip) return;
    const rect = chip.getBoundingClientRect();
    const clone = chip.cloneNode(true) as HTMLElement;
    clone.classList.remove('dragging', 'drop-before', 'drop-after');
    clone.classList.add('chip-drag-ghost');
    clone.removeAttribute('data-chip-id');
    clone.removeAttribute('data-zone');
    clone.setAttribute('aria-hidden', 'true');
    clone.setAttribute('inert', '');
    clone.style.width = `${rect.width}px`;
    clone.style.height = `${rect.height}px`;
    document.body.appendChild(clone);
    ghostEl = clone;
    ghostOffsetX = clientX - rect.left;
    ghostOffsetY = clientY - rect.top;
    moveGhost(clientX, clientY);
  }

  function moveGhost(clientX: number, clientY: number): void {
    if (!ghostEl) return;
    ghostEl.style.transform = `translate3d(${clientX - ghostOffsetX}px, ${
      clientY - ghostOffsetY
    }px, 0)`;
  }

  function removeGhost(): void {
    ghostEl?.remove();
    ghostEl = null;
    // 兜底清掉可能因组件重建 / 合成事件残留的浮层节点。
    document.querySelectorAll('.chip-drag-ghost').forEach((el) => el.remove());
  }

  function computeHover(clientX: number, clientY: number): Hover {
    const element = document.elementFromPoint(clientX, clientY);
    const chipEl = element?.closest<HTMLElement>('[data-chip-id]');
    let zone: Zone | null = null;
    if (chipEl) {
      zone = chipEl.dataset.zone as Zone;
    } else {
      const zoneEl = element?.closest<HTMLElement>('[data-zone]');
      if (zoneEl) {
        zone = zoneEl.dataset.zone as Zone;
      } else {
        // section 只有内容高度；指针落在栏内空白或两栏之间的留白时，按弹窗体区中线
        // 决定左右栏，保证整个区域都能作为跨栏拖动的落点。
        const body = document.querySelector<HTMLElement>('.ctrl-body');
        if (body) {
          const rect = body.getBoundingClientRect();
          if (
            clientX >= rect.left &&
            clientX <= rect.right &&
            clientY >= rect.top &&
            clientY <= rect.bottom
          ) {
            zone = clientX < rect.left + rect.width / 2 ? 'enabled' : 'disabled';
          }
        }
      }
    }
    if (!zone) return null;

    // 两栏一致：都按目标栏内按钮的实际纵坐标决定插入点。命中上半区插到该 chip
    // 之前，越过最后一个 chip 才追加末尾；未启用栏不再特殊处理。
    const chips = Array.from(
      document.querySelectorAll<HTMLElement>(`[data-zone="${zone}"] [data-chip-id]`),
    ).filter((el) => el.dataset.chipId !== drag?.id);
    for (const chip of chips) {
      const rect = chip.getBoundingClientRect();
      if (clientY < rect.top + rect.height / 2) {
        return {
          id: chip.dataset.chipId as ControllerButtonId,
          zone,
          before: true,
        };
      }
    }
    return { id: null, zone, before: false };
  }

  function sameHover(a: Hover, b: Hover): boolean {
    return a?.id === b?.id && a?.zone === b?.zone && a?.before === b?.before;
  }

  function onPointerMove(e: PointerEvent): void {
    const draft = drag;
    if (!draft) {
      removeGhost();
      return;
    }
    if (!draft.active) {
      const dx = e.clientX - draft.startX;
      const dy = e.clientY - draft.startY;
      if (Math.hypot(dx, dy) < 5) return;
      drag = { ...draft, active: true };
      startGhost(e.clientX, e.clientY);
    }
    moveGhost(e.clientX, e.clientY);
    const next = computeHover(e.clientX, e.clientY);
    if (!sameHover(hover, next)) hover = next;
  }

  function finishDrag(commitDrag: boolean): void {
    window.removeEventListener('pointermove', onPointerMove, true);
    window.removeEventListener('pointerup', onPointerUp, true);
    window.removeEventListener('pointercancel', onPointerCancel, true);
    window.removeEventListener('blur', onWindowBlur);
    removeGhost();
    dragChipEl = null;
    if (commitDrag && drag?.active && hover?.zone) {
      const next = moveControllerButton(
        prefs,
        drag.id,
        hover.zone,
        targetIndex(hover.zone, hover),
      );
      if (!next) {
        flash($t('controller.dialog.lastOne'));
      } else {
        applyControllerPrefs(next);
      }
    }
    drag = null;
    hover = null;
  }

  function onPointerUp(): void {
    finishDrag(true);
  }

  function onPointerCancel(): void {
    finishDrag(false);
  }

  function onWindowBlur(): void {
    finishDrag(false);
  }

  function moveByKeyboard(
    e: KeyboardEvent,
    id: ControllerButtonId,
    zone: Zone,
  ): void {
    // 没有眼睛按钮后，用空格 / 回车在启用 / 未启用之间切换，保留键盘可达性。
    if (e.key === ' ' || e.key === 'Enter') {
      e.preventDefault();
      e.stopPropagation();
      const toggled = toggleControllerButton(prefs, id);
      if (!toggled) {
        flash($t('controller.dialog.lastOne'));
      } else {
        applyControllerPrefs(toggled);
      }
      return;
    }
    // 左右对应两栏：右移停用、左移启用；上下调整栏内顺序。
    if (e.key === 'ArrowLeft' || e.key === 'ArrowRight') {
      const wantsOther =
        (e.key === 'ArrowRight' && zone === 'enabled') ||
        (e.key === 'ArrowLeft' && zone === 'disabled');
      if (!wantsOther) return;
      e.preventDefault();
      const toggled = toggleControllerButton(prefs, id);
      if (!toggled) {
        flash($t('controller.dialog.lastOne'));
      } else {
        applyControllerPrefs(toggled);
      }
      return;
    }
    const step = e.key === 'ArrowUp' ? -1 : e.key === 'ArrowDown' ? 1 : 0;
    if (step === 0) return;
    e.preventDefault();
    const list = zoneList(prefs, zone);
    const index = list.indexOf(id);
    const target = index + step;
    if (index < 0 || target < 0 || target >= list.length) return;
    const next = moveControllerButton(prefs, id, zone, target);
    if (next) {
      applyControllerPrefs(next);
      flash(
        $t('controller.dialog.moved', {
          name: $t(CONTROLLER_BUTTONS[id].labelKey),
          index: target + 1,
          total: list.length,
        }),
      );
    }
  }

  onMount(() => {
    closeBtn?.focus();
    return () => {
      if (noticeTimer) clearTimeout(noticeTimer);
    };
  });

  onDestroy(() => {
    if (noticeTimer) clearTimeout(noticeTimer);
    finishDrag(false);
  });
</script>

<svelte:window on:keydown={onKeydown} />

<div class="overlay show" transition:fade={DIALOG_FADE} class:is-dragging={!!drag}>
  <div class="overlay-backdrop" role="presentation" use:backdropClose={close} />

  <div
    class="modal ctrl-modal"
    transition:dialogScale={DIALOG_SCALE}
    role="dialog"
    aria-modal="true"
    aria-labelledby="ctrlDialogTitle"
  >
    <header class="ctrl-head" data-tauri-drag-region="deep">
      <span class="ctrl-title" id="ctrlDialogTitle"
        ><Gamepad2 />{$t('controller.dialog.title')}</span
      >
      <button
        class="ctrl-close"
        bind:this={closeBtn}
        type="button"
        aria-label={$t('controller.dialog.close')}
        on:click={close}
      >
        <X />
      </button>
    </header>

    <div class="ctrl-body">
      {#each ZONES as zone (zone)}
        {@const list = prefs[zone]}
        {@const title =
          zone === 'enabled'
            ? $t('controller.dialog.enabled', { count: list.length })
            : $t('controller.dialog.disabled', { count: list.length })}
        <section
          class="group"
          class:drop-zone={drag?.active && hover?.zone === zone && !hover?.id}
          data-zone={zone}
          aria-label={title}
        >
          <h4>{title}</h4>
          {#if zone === 'disabled' && list.length === 0}
            <p class="empty">{$t('controller.dialog.empty')}</p>
          {:else}
            <div class="chips">
              {#each list as id (id)}
                {@const meta = CONTROLLER_BUTTONS[id]}
                <div
                  class="chip"
                  class:disabled={zone === 'disabled'}
                  class:dragging={drag?.active && drag?.id === id}
                  class:drop-before={hover?.id === id && hover?.before}
                  class:drop-after={hover?.id === id && hover?.before === false}
                  data-chip-id={id}
                  data-zone={zone}
                  on:pointerdown={(e) => beginDrag(e, id, zone)}
                >
                  <button
                    type="button"
                    class="handle"
                    aria-label={$t('controller.dialog.handle', {
                      name: $t(meta.labelKey),
                    })}
                    on:keydown={(e) => moveByKeyboard(e, id, zone)}
                  >
                    <GripVertical />
                  </button>
                  <span class="icon"><svelte:component this={meta.icon} /></span>
                  <span class="name">{$t(meta.labelKey)}</span>
                </div>
              {/each}
            </div>
          {/if}
        </section>
      {/each}
    </div>

    <footer class="ctrl-foot">
      <span>{$t('controller.dialog.hint')}</span>
      <div class="ctrl-foot-right">
        <span class="live" aria-live="polite">{notice}</span>
        <button type="button" class="btn ghost sm" on:click={resetDefaults}>
          {$t('controller.dialog.reset')}
        </button>
      </div>
    </footer>
  </div>
</div>

<style>
  .ctrl-modal {
    width: min(560px, calc(100vw - 48px));
    max-height: min(680px, calc(100vh - 64px));
    padding: 0;
    display: flex;
    flex-direction: column;
  }

  .ctrl-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 14px 18px;
    border-bottom: 1px solid var(--border);
  }

  .ctrl-title {
    display: flex;
    align-items: center;
    gap: 8px;
    font-weight: 650;
    font-size: 14px;
  }

  .ctrl-title :global(svg) {
    flex: none;
    width: 16px;
    height: 16px;
    color: var(--accent-hover);
  }

  .ctrl-close {
    width: 30px;
    height: 30px;
    display: grid;
    place-items: center;
    border: 0;
    border-radius: 8px;
    background: transparent;
    color: var(--text-dim);
    cursor: pointer;
  }

  .ctrl-close:hover {
    background: var(--accent-soft);
    color: var(--text);
  }

  .ctrl-close:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }

  .ctrl-close :global(svg) {
    width: 16px;
    height: 16px;
  }

  .ctrl-body {
    flex: 1 1 auto;
    min-height: 0;
    overflow-y: auto;
    padding: 14px 18px;
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 16px;
  }

  .group h4 {
    margin: 0 0 8px;
    font-size: 12px;
    font-weight: 600;
    color: var(--text-dim);
  }

  .group {
    min-width: 0;
    border-radius: 8px;
  }

  /* 指针落在栏内空白处时的整栏落点提示。 */
  .group.drop-zone {
    outline: 1px dashed var(--accent-line);
    outline-offset: 3px;
  }

  .chips {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  /* 被拖 chip 的快照：固定定位、不参与命中测试，和拖动设备行同一套浮层规则。 */
  :global(.chip-drag-ghost) {
    position: fixed;
    left: 0;
    top: 0;
    z-index: 720;
    pointer-events: none;
    user-select: none;
    box-shadow: var(--shadow);
    opacity: 0.8;
    transition: none;
    will-change: transform;
  }

  .chip {
    display: flex;
    align-items: center;
    gap: 6px;
    flex: 0 0 auto;
    width: 100%;
    min-width: 0;
    padding: 6px 8px;
    border: 1px solid var(--border);
    border-radius: 8px;
    background: var(--panel-2);
    color: var(--text);
    cursor: grab;
    touch-action: none;
    user-select: none;
  }

  .chip.disabled {
    border-style: dashed;
    opacity: 0.72;
  }

  .chip.dragging {
    opacity: 0.45;
    cursor: grabbing;
  }

  .chip.drop-before {
    box-shadow: inset 0 2px 0 var(--accent);
  }

  .chip.drop-after {
    box-shadow: inset 0 -2px 0 var(--accent);
  }

  .handle {
    flex: 0 0 auto;
    width: 24px;
    height: 24px;
    display: grid;
    place-items: center;
    border: 0;
    border-radius: 6px;
    background: transparent;
    color: var(--text-faint);
    cursor: grab;
    padding: 0;
    touch-action: none;
  }

  .chip.dragging .handle {
    cursor: grabbing;
  }

  .handle:hover {
    background: var(--accent-soft);
    color: var(--text);
  }

  .handle :global(svg) {
    width: 15px;
    height: 15px;
  }

  .icon {
    flex: 0 0 18px;
    width: 18px;
    height: 18px;
    display: grid;
    place-items: center;
    color: var(--text-dim);
  }

  .icon :global(svg) {
    width: 16px;
    height: 16px;
  }

  .name {
    flex: 1 1 auto;
    min-width: 0;
    font-size: 12.5px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .empty {
    margin: 0;
    padding: 8px 2px;
    font-size: 12.5px;
    color: var(--text-faint);
  }

  .ctrl-foot {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 10px 18px 14px;
    border-top: 1px solid var(--border);
    color: var(--text-faint);
    font-size: 11.5px;
    line-height: 1.5;
  }

  .ctrl-foot-right {
    display: flex;
    align-items: center;
    flex: none;
    gap: 10px;
  }

  .live {
    color: var(--accent-text);
    min-width: 0;
    text-align: right;
  }
</style>
