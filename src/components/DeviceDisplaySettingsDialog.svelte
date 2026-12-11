<script lang="ts">
  // 设备页显示设置（spec `device-management`「设备页显示设置入口与弹窗」等）：
  // 两组入口原型只切换显隐，不触发连接 / 排序 / 打开参数 / 删除；齿轮入口常显，是恢复路径。
  import { createEventDispatcher, onMount, type ComponentType } from 'svelte';
  import { fade } from 'svelte/transition';
  import { DIALOG_FADE, DIALOG_SCALE, dialogScale } from '../lib/motion';
  import { backdropClose } from '../lib/backdrop';
  import { portal } from '../lib/portal';
  import { snapY } from '../lib/snapY';
  import {
    config,
    hideAllDevicePageControls,
    setDevicePageControlVisible,
    showAllDevicePageControls,
  } from '../lib/store';
  import { t, type MessageKey } from '../lib/i18n';
  import {
    allDevicePageControlsHidden,
    allDevicePageControlsVisible,
    resolveDevicePageControls,
  } from '../lib/devicePageControls';
  import type { DevicePageControlId } from '../lib/types';
  import {
    ArrowUpDown,
    Eye,
    EyeOff,
    LayoutGrid,
    Gamepad2,
    LayoutList,
    Settings2,
    SlidersHorizontal,
    StretchHorizontal,
    Trash2,
    X,
    Zap,
    ZapOff,
  } from 'lucide-svelte';

  type GroupItem = {
    id: DevicePageControlId;
    labelKey: MessageKey;
    icon: ComponentType;
  };

  const groups: Array<{ titleKey: MessageKey; items: GroupItem[] }> = [
    {
      titleKey: 'device.displaySettings.toolbarGroup',
      items: [
        { id: 'connectAll', labelKey: 'device.connectAll', icon: Zap },
        { id: 'disconnectAll', labelKey: 'device.disconnectAll', icon: ZapOff },
        { id: 'sort', labelKey: 'device.displaySettings.sort', icon: ArrowUpDown },
        {
          id: 'displayMode',
          labelKey: 'device.displaySettings.displayMode',
          icon: LayoutList,
        },
      ],
    },
    {
      titleKey: 'device.displaySettings.cardGroup',
      items: [
        { id: 'appList', labelKey: 'device.appList', icon: LayoutGrid },
        { id: 'params', labelKey: 'device.params', icon: SlidersHorizontal },
        { id: 'controller', labelKey: 'device.controller', icon: Gamepad2 },
        { id: 'delete', labelKey: 'device.delete', icon: Trash2 },
      ],
    },
  ];

  const dispatch = createEventDispatcher<{ close: void }>();
  let closeBtn: HTMLButtonElement;
  let showAllBtn: HTMLButtonElement;

  $: controls = resolveDevicePageControls($config?.ui?.devicePageControls);
  $: allVisible = allDevicePageControlsVisible(controls);
  $: allHidden = allDevicePageControlsHidden(controls);

  function close(): void {
    dispatch('close');
  }

  function onKeydown(e: KeyboardEvent): void {
    if (e.key === 'Escape') {
      e.preventDefault();
      close();
    }
  }

  function chipLabel(item: GroupItem): string {
    return $t(
      controls[item.id]
        ? 'device.displaySettings.chipShown'
        : 'device.displaySettings.chipHidden',
      { name: $t(item.labelKey) },
    );
  }

  function toggle(id: DevicePageControlId): void {
    setDevicePageControlVisible(id, !controls[id]);
  }

  function showAll(): void {
    if (allVisible) return;
    showAllDevicePageControls();
    closeBtn?.focus();
  }

  function hideAll(): void {
    if (allHidden) return;
    hideAllDevicePageControls();
    showAllBtn?.focus();
  }

  onMount(() => closeBtn?.focus());
</script>

<svelte:window on:keydown={onKeydown} />

<div class="overlay ds-overlay show" use:portal transition:fade={DIALOG_FADE}>
  <div class="overlay-backdrop" role="presentation" use:backdropClose={close} />

  <div
    class="modal ds-modal shell-sectioned shell-w560"
    use:snapY
    transition:dialogScale={DIALOG_SCALE}
    role="dialog"
    aria-modal="true"
    aria-labelledby="dsTitle"
  >
    <header class="ds-head shell-head" data-tauri-drag-region="deep">
      <span class="dp-title">
        <Settings2 />
        <span class="dp-title-text" id="dsTitle">{$t('device.displaySettings.title')}</span>
      </span>
      <button
        class="shell-icon-btn"
        bind:this={closeBtn}
        type="button"
        aria-label={$t('about.close')}
        on:click={close}
      >
        <X />
      </button>
    </header>

    <div class="ds-body shell-body">
      {#each groups as group, gi (group.titleKey)}
        <section aria-labelledby={`dsGroup${gi}`}>
          <h3 class="ds-group-title" id={`dsGroup${gi}`}>{$t(group.titleKey)}</h3>
          <div class="ds-chips">
            {#each group.items as item (item.id)}
              <button
                type="button"
                class="ds-chip"
                class:off={!controls[item.id]}
                aria-pressed={controls[item.id]}
                aria-label={chipLabel(item)}
                on:click={() => toggle(item.id)}
              >
                <span class="ds-chip-main">
                  {#if item.id === 'displayMode'}
                    <span class="ds-density-icons"><LayoutList /><StretchHorizontal /></span>
                  {:else}
                    <svelte:component this={item.icon} />
                    <span>{$t(item.labelKey)}</span>
                  {/if}
                </span>
                <span class="ds-eye">
                  {#if controls[item.id]}<Eye />{:else}<EyeOff />{/if}
                </span>
              </button>
            {/each}
          </div>
        </section>
      {/each}
    </div>

    <div class="ds-foot shell-foot">
      <span class="ds-hint">{$t('device.displaySettings.hint')}</span>
      <div class="ds-actions">
        <button
          class="btn ghost sm"
          bind:this={showAllBtn}
          type="button"
          disabled={allVisible}
          on:click={showAll}
        >
          {$t('device.displaySettings.showAll')}
        </button>
        <button
          class="btn ghost sm"
          type="button"
          disabled={allHidden}
          on:click={hideAll}
        >
          {$t('device.displaySettings.hideAll')}
        </button>
      </div>
    </div>
  </div>
</div>
