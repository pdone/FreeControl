<script lang="ts">
  // 应用列表弹窗（app-list-launch）：外壳与设备参数弹窗同款，体区固定「排序 / 搜索 / 刷新」
  // 工具栏与可滚动列表。清单按设备缓存在 store（本次运行内），排序也只保持本次运行。
  import { createEventDispatcher, onMount, onDestroy } from 'svelte';
  import { fade, fly } from 'svelte/transition';
  import { DIALOG_FADE, DIALOG_SCALE, dialogScale, prefersReducedMotion } from '../lib/motion';
  import { backdropClose } from '../lib/backdrop';
  import { portal } from '../lib/portal';
  import { snapY } from '../lib/snapY';
  import {
    appLists,
    appListLoading,
    appListErrors,
    appParams,
    isAppParamsActive,
    appPins,
    appUsage,
    loadDeviceApps,
    openDeviceApp,
    setAppFixed,
    appSortMode,
    appSortDirections,
    setAppSort,
    type AppSortMode,
  } from '../lib/store';
  import { sortAppEntries } from '../lib/appSort';
  import { t, resolvedLang } from '../lib/i18n';
  import { errorTextOf } from '../lib/message';
  import { tip } from '../lib/tooltip';
  import type { AppEntry, AppOpenMode, SortDirection } from '../lib/types';
  import {
    X,
    Maximize2,
    Minimize2,
    RefreshCw,
    Search,
    LayoutGrid,
    ArrowUp,
    ArrowDown,
    ChevronDown,
    Monitor,
    AppWindow,
    Pin,
    PinOff,
    SlidersHorizontal,
  } from 'lucide-svelte';
  import AppParamsDialog from './AppParamsDialog.svelte';
  import HelpTip from './HelpTip.svelte';

  export let deviceId: string;

  const dispatch = createEventDispatcher<{ close: void }>();

  let expanded = false;
  let keyword = '';
  let sortOpen = false;
  let sortActive = 0;
  let sortEl: HTMLDivElement;
  let sortTrigger: HTMLButtonElement;
  let pendingKey: string | null = null;
  /** 正在编辑参数的应用；非空时叠加应用参数弹窗。 */
  let paramsTarget: AppEntry | null = null;
  /** 底部悬浮提示：同一时刻只显示一条，新消息覆盖旧消息。 */
  type ToastKind = 'success' | 'warning' | 'error';
  type Toast = { id: number; kind: ToastKind; text: string };
  let toast: Toast | null = null;
  let toastSeq = 0;
  let toastTimer: ReturnType<typeof setTimeout> | null = null;
  let lastLoadError: unknown = null;
  const TOAST_SUCCESS_MS = 4000;
  const TOAST_ERROR_MS = 6000;
  /** 悬浮条的入场位移；减弱动效时不做位移。 */
  const TOAST_IN = { y: prefersReducedMotion ? 0 : 8, duration: prefersReducedMotion ? 1 : 180 };

  type SortOption = {
    value: AppSortMode;
    key:
      | 'appList.sort.default'
      | 'appList.sort.recent'
      | 'appList.sort.name'
      | 'appList.sort.package';
    /** 默认排序与最近打开没有方向；按名称 / 按包名各自显示自己保存的方向。 */
    direction: SortDirection | null;
  };

  let sortOptions: SortOption[];
  $: sortOptions = [
    { value: 'default', key: 'appList.sort.default', direction: null },
    { value: 'recent', key: 'appList.sort.recent', direction: null },
    { value: 'name', key: 'appList.sort.name', direction: $appSortDirections.name },
    { value: 'package', key: 'appList.sort.package', direction: $appSortDirections.package },
  ];

  $: cached = $appLists[deviceId];
  $: loading = $appListLoading[deviceId] ?? false;
  $: loadError = $appListErrors[deviceId];
  $: hasCache = cached !== undefined;
  // 刷新失败且已有旧清单时，用悬浮提示给出原因；首次失败由列表区的错误态承担。
  $: if (loadError && hasCache && loadError !== lastLoadError) {
    lastLoadError = loadError;
    showToast('error', errorTextOf(loadError, $t));
  } else if (!loadError) {
    lastLoadError = null;
  }

  $: sortLabel =
    $appSortMode === 'default'
      ? $t('appList.sort.default')
      : $appSortMode === 'recent'
        ? $t('appList.sort.recent')
        : $appSortMode === 'name'
          ? $t('appList.sort.name')
          : $t('appList.sort.package');
  $: currentDirection = sortOptions.find((o) => o.value === $appSortMode)?.direction ?? null;

  $: pinnedSet = new Set($appPins[deviceId] ?? []);
  $: usage = $appUsage[deviceId] ?? {};
  $: sorted = sortAppEntries(
    cached ?? [],
    $appSortMode,
    $appSortDirections,
    $resolvedLang,
    pinnedSet,
    usage,
  );
  $: filtered = keyword.trim()
    ? sorted.filter((a) => {
        const q = keyword.trim().toLowerCase();
        return a.name.toLowerCase().includes(q) || a.package.toLowerCase().includes(q);
      })
    : sorted;
  $: firstRest = filtered.findIndex((a) => !pinnedSet.has(a.package));
  $: showGroups = firstRest > 0;

  function toggleFixed(pkg: string): void {
    setAppFixed(deviceId, pkg, !($appPins[deviceId] ?? []).includes(pkg));
  }

  function chooseSort(mode: AppSortMode): void {
    const next = { ...$appSortDirections };
    // 再次选择当前方式只翻转它自己的方向；最近打开没有方向，重复选择不改变状态。
    if ((mode === 'name' || mode === 'package') && mode === $appSortMode) {
      next[mode] = next[mode] === 'asc' ? 'desc' : 'asc';
    }
    setAppSort(mode, next);
    sortOpen = false;
    sortTrigger?.focus();
  }

  function openSort(dir = 1): void {
    sortActive = sortOptions.findIndex((o) => o.value === $appSortMode);
    if (sortActive < 0) sortActive = 0;
    if (dir === -1) sortActive = sortOptions.length - 1;
    sortOpen = true;
  }

  function toggleSort(): void {
    if (sortOpen) sortOpen = false;
    else openSort();
  }

  function onSortKeydown(e: KeyboardEvent): void {
    const k = e.key;
    if (!sortOpen) {
      if (k === 'Enter' || k === ' ' || k === 'ArrowDown' || k === 'ArrowUp' || k === 'Home' || k === 'End') {
        if (k !== 'Enter') e.preventDefault();
        e.stopPropagation();
        openSort(k === 'ArrowUp' || k === 'End' ? -1 : 1);
      }
      return;
    }
    if (['ArrowDown', 'ArrowUp', 'Home', 'End', 'Enter', ' ', 'Escape', 'Tab'].includes(k)) {
      e.stopPropagation();
    }
    switch (k) {
      case 'ArrowDown':
        e.preventDefault();
        sortActive = (sortActive + 1) % sortOptions.length;
        break;
      case 'ArrowUp':
        e.preventDefault();
        sortActive = (sortActive - 1 + sortOptions.length) % sortOptions.length;
        break;
      case 'Home':
        e.preventDefault();
        sortActive = 0;
        break;
      case 'End':
        e.preventDefault();
        sortActive = sortOptions.length - 1;
        break;
      case 'Enter':
      case ' ':
        e.preventDefault();
        chooseSort(sortOptions[sortActive].value);
        break;
      case 'Escape':
        e.preventDefault();
        sortOpen = false;
        break;
      case 'Tab':
        sortOpen = false;
        break;
    }
  }

  function onWindowClick(e: MouseEvent): void {
    if (sortOpen && sortEl && !sortEl.contains(e.target as Node)) sortOpen = false;
  }

  function close(): void {
    clearToast();
    dispatch('close');
  }

  /** 收起当前提示并取消计时。 */
  function clearToast(): void {
    if (toastTimer) {
      clearTimeout(toastTimer);
      toastTimer = null;
    }
    toast = null;
  }

  /** 按提示类型起算自动消失计时；已有计时先取消。 */
  function scheduleToastTimer(kind: ToastKind): void {
    if (toastTimer) {
      clearTimeout(toastTimer);
      toastTimer = null;
    }
    toastTimer = setTimeout(() => {
      toast = null;
      toastTimer = null;
    }, kind === 'error' ? TOAST_ERROR_MS : TOAST_SUCCESS_MS);
  }

  /** 显示一条提示：覆盖旧提示并重新计时；错误停留更久。 */
  function showToast(kind: ToastKind, text: string): void {
    toastSeq += 1;
    toast = { id: toastSeq, kind, text };
    scheduleToastTimer(kind);
  }

  /** 鼠标悬停或键盘聚焦提示时暂停自动消失。 */
  function pauseToastTimer(): void {
    if (toastTimer) {
      clearTimeout(toastTimer);
      toastTimer = null;
    }
  }

  /** 失去悬停或焦点后按完整时长重新计时。 */
  function resumeToastTimer(): void {
    if (toast) scheduleToastTimer(toast.kind);
  }

  function onKeydown(e: KeyboardEvent): void {
    if (e.key !== 'Escape') return;
    // 第三级弹窗先关：Esc 不应连带关掉应用列表。
    if (paramsTarget) {
      paramsTarget = null;
      return;
    }
    if (sortOpen) {
      sortOpen = false;
      return;
    }
    close();
  }

  async function refresh(manual = true): Promise<void> {
    clearToast();
    try {
      await loadDeviceApps(deviceId, manual);
    } catch {
      // 错误由 loadError 的悬浮提示与列表区呈现；这里不再重复写一份。
    }
  }

  async function open(entry: AppEntry, mode: AppOpenMode): Promise<void> {
    if (pendingKey) return;
    pendingKey = `${entry.package}:${mode}`;
    clearToast();
    try {
      const res = await openDeviceApp(deviceId, entry.package, mode);
      // 降级提示优先于成功反馈：同一次打开只显示一条。
      if (res.notice) {
        showToast('warning', errorTextOf(res.notice, $t));
      } else {
        const text =
          mode === 'virtual'
            ? $t('appList.feedback.virtual', { name: entry.name })
            : res.startedWindow
              ? $t('appList.feedback.mainStarted', { name: entry.name })
              : $t('appList.feedback.mainCurrent', { name: entry.name });
        showToast('success', text);
      }
      // 打开成功后弹窗保持：只更新提示，由用户手动关闭，便于连续打开多个应用。
    } catch (e) {
      showToast('error', errorTextOf(e, $t));
    } finally {
      pendingKey = null;
    }
  }

  onMount(() => {
    if (!hasCache) void refresh(false);
  });

  onDestroy(() => {
    if (toastTimer) clearTimeout(toastTimer);
  });
</script>

<svelte:window on:keydown={onKeydown} on:click={onWindowClick} />

<div class="overlay dp-overlay app-list-overlay show" use:portal transition:fade={DIALOG_FADE}>
  <div class="overlay-backdrop" role="presentation" use:backdropClose={close} />
  <div
    class="modal dp-modal app-list-modal shell-sectioned shell-w720"
    class:expanded
    use:snapY
    transition:dialogScale={DIALOG_SCALE}
    role="dialog"
    aria-modal="true"
    aria-label={$t('device.appList')}
  >
    <header class="dp-head shell-head" data-tauri-drag-region="deep">
      <span class="dp-title">
        <LayoutGrid />
        <span class="dp-title-text">{$t('device.appList')}</span>
        <HelpTip
          title={$t('device.appList')}
          label={$t('common.fieldHelp', { field: $t('device.appList') })}
        >
          <span class="fhelp-p">{$t('appList.help.main')}</span>
          <span class="fhelp-p">{$t('appList.help.virtual')}</span>
        </HelpTip>
      </span>
      <span class="dp-actions">
        <span class="tip-host" use:tip={expanded ? $t('device.params.collapse') : $t('device.params.expand')}>
          <button
            class="shell-icon-btn"
            type="button"
            aria-label={expanded ? $t('device.params.collapse') : $t('device.params.expand')}
            aria-pressed={expanded}
            on:click={() => (expanded = !expanded)}
          >
            {#if expanded}<Minimize2 />{:else}<Maximize2 />{/if}
          </button>
        </span>
        <button class="shell-icon-btn" type="button" aria-label={$t('about.close')} on:click={close}>
          <X />
        </button>
      </span>
    </header>

    <div class="dp-body al-body shell-body">
      <div class="al-toolbar">
        <div class="sel al-sort" bind:this={sortEl} data-v={$appSortMode}>
          <button
            class="sel-trigger"
            type="button"
            bind:this={sortTrigger}
            role="combobox"
            aria-label={$t('appList.sort.label')}
            aria-haspopup="listbox"
            aria-expanded={sortOpen}
            aria-controls="alSortList"
            on:click|stopPropagation={toggleSort}
            on:keydown={onSortKeydown}
          >
            <span class="al-sort-value">
              <span class="al-sort-label">{sortLabel}</span>
              {#if currentDirection}
                <span class="al-sort-dir" aria-hidden="true">
                  {#if currentDirection === 'desc'}<ArrowDown />{:else}<ArrowUp />{/if}
                </span>
              {/if}
            </span>
            <ChevronDown />
          </button>
          {#if sortOpen}
            <div class="sel-list on al-sort-list" id="alSortList" role="listbox" aria-label={$t('appList.sort.label')}>
              {#each sortOptions as o, i}
                <button
                  class="sel-opt"
                  class:active={i === sortActive}
                  type="button"
                  role="option"
                  aria-selected={o.value === $appSortMode}
                  aria-label={o.direction
                    ? `${$t(o.key)}, ${$t(o.direction === 'asc' ? 'device.sort.ascending' : 'device.sort.descending')}`
                    : $t(o.key)}
                  tabindex="-1"
                  on:mousedown|preventDefault
                  on:mousemove={() => (sortActive = i)}
                  on:click={() => chooseSort(o.value)}
                >
                  <span>{$t(o.key)}</span>
                  {#if o.direction}
                    <span class="al-sort-dir" aria-hidden="true">
                      {#if o.direction === 'desc'}<ArrowDown />{:else}<ArrowUp />{/if}
                    </span>
                  {/if}
                </button>
              {/each}
            </div>
          {/if}
        </div>

        <label class="al-search">
          <Search />
          <input
            type="search"
            bind:value={keyword}
            placeholder={$t('appList.searchPlaceholder')}
            autocomplete="off"
          />
        </label>

        <button
          class="btn ghost sm al-refresh"
          class:busy={loading}
          type="button"
          disabled={loading}
          on:click={() => refresh(true)}
        >
          <RefreshCw />
          {$t('appList.refresh')}
        </button>
      </div>

      <!-- 提示不参与布局：两条常驻 live region 叠在列表底部，只显示其中一条，不改变列表高度。 -->
      <div class="al-toast-host" role="status" aria-live="polite" aria-atomic="true">
        {#if toast && toast.kind !== 'error'}
          {#key toast.id}
            <div
              class="al-toast {toast.kind}"
              role="group"
              in:fly={TOAST_IN}
              out:fade={DIALOG_FADE}
              on:mouseenter={pauseToastTimer}
              on:mouseleave={resumeToastTimer}
              on:focusin={pauseToastTimer}
              on:focusout={resumeToastTimer}
            >
              {toast.text}
            </div>
          {/key}
        {/if}
      </div>
      <div class="al-toast-host" role="alert" aria-live="assertive" aria-atomic="true">
        {#if toast && toast.kind === 'error'}
          {#key toast.id}
            <div
              class="al-toast error"
              role="group"
              in:fly={TOAST_IN}
              out:fade={DIALOG_FADE}
              on:mouseenter={pauseToastTimer}
              on:mouseleave={resumeToastTimer}
              on:focusin={pauseToastTimer}
              on:focusout={resumeToastTimer}
            >
              {toast.text}
            </div>
          {/key}
        {/if}
      </div>

      <div class="al-list">
        {#if loading && !hasCache}
          <div class="al-state">
            <span class="status-spinner" aria-hidden="true"></span>
            <span>{$t('appList.loading')}</span>
          </div>
        {:else if loadError && !hasCache}
          <div class="al-state">
            <span>{errorTextOf(loadError, $t)}</span>
            <button class="btn ghost sm" type="button" on:click={() => refresh(true)}>
              {$t('appList.retry')}
            </button>
          </div>
        {:else if cached && cached.length === 0}
          <div class="al-state">{$t('appList.empty')}</div>
        {:else if cached && filtered.length === 0}
          <div class="al-state">{$t('appList.noMatch')}</div>
        {:else if cached}
          {#each filtered as entry, i (entry.package)}
            {@const fixed = pinnedSet.has(entry.package)}
            {@const paramsOn = isAppParamsActive($appParams[entry.package])}
            {#if showGroups && i === 0}
              <div class="al-group-label">{$t('appList.pinnedGroup')}</div>
            {/if}
            {#if showGroups && i === firstRest}
              <div class="al-group-label">{$t('appList.allAppsGroup')}</div>
            {/if}
            <div class="al-row">
              <span class="al-name">
                <span class="al-name-text">
                  <b>{entry.name}</b>
                  <span class="al-pkg">（{entry.package}）</span>
                </span>
                <button
                  class="al-pin"
                  type="button"
                  aria-pressed={fixed}
                  aria-label={fixed ? $t('appList.unfix') : $t('appList.fix')}
                  on:click={() => toggleFixed(entry.package)}
                >
                  {#if fixed}<PinOff />{:else}<Pin />{/if}
                </button>
              </span>
              <span class="al-actions">
                <button
                  class="btn ghost sm al-params"
                  class:params-on={paramsOn}
                  type="button"
                  aria-label={$t('appList.paramsTip')}
                  aria-haspopup="dialog"
                  use:tip={paramsOn ? $t('appList.paramsActive') : $t('appList.paramsTip')}
                  on:click={() => (paramsTarget = entry)}
                >
                  <SlidersHorizontal />
                  {$t('appList.params')}
                </button>
                <button
                  class="btn ghost sm"
                  class:busy={pendingKey === `${entry.package}:main`}
                  type="button"
                  disabled={pendingKey !== null}
                  aria-label={$t('appList.openMain')}
                  use:tip={$t('appList.openMainTip')}
                  on:click={() => open(entry, 'main')}
                >
                  {#if pendingKey === `${entry.package}:main`}
                    <span class="status-spinner" aria-hidden="true"></span>
                  {:else}
                    <Monitor />
                  {/if}
                  {$t('appList.openMain')}
                </button>
                <button
                  class="btn ghost sm"
                  class:busy={pendingKey === `${entry.package}:virtual`}
                  type="button"
                  disabled={pendingKey !== null}
                  aria-label={$t('appList.openVirtual')}
                  use:tip={$t('appList.openVirtualTip')}
                  on:click={() => open(entry, 'virtual')}
                >
                  {#if pendingKey === `${entry.package}:virtual`}
                    <span class="status-spinner" aria-hidden="true"></span>
                  {:else}
                    <AppWindow />
                  {/if}
                  {$t('appList.openVirtual')}
                </button>
              </span>
            </div>
          {/each}
        {/if}
      </div>
    </div>
  </div>

  {#if paramsTarget}
    <AppParamsDialog
      packageName={paramsTarget.package}
      appName={paramsTarget.name}
      on:close={() => (paramsTarget = null)}
    />
  {/if}
</div>
