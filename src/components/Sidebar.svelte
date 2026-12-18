<script lang="ts">
  import { onDestroy } from 'svelte';
  import { page, collapsed, openAboutDialog } from '../lib/store';
  import {
    TabletSmartphone,
    Monitor,
    Video,
    Volume2,
    Gamepad2,
    Disc,
    AppWindow,
    CircleEllipsis,
    MonitorCog,
    ChevronDown,
    Container,
    Settings,
    Info,
    ChevronsLeft,
  } from 'lucide-svelte';
  import Brand from './Brand.svelte';
  import { t, type MessageKey } from '../lib/i18n';
  import { tip } from '../lib/tooltip';
  import { readGroupExpanded, writeGroupExpanded, writeSidebarCollapsed } from '../lib/navPrefs';

  // 一级入口 5 个（设备 / 全局参数组头 / 运行环境 / 设置 / 关于）+ 7 个二级参数页入口。
  // 「全局参数」组头不是页面入口，不参与页键与选中态；页面入口仍是原来的 11 个。
  type NavItem = { key: string; labelKey: MessageKey; icon: typeof Monitor; dialog?: true };

  const devicesItem: NavItem = { key: 'devices', labelKey: 'nav.devices', icon: TabletSmartphone };
  const paramItems: NavItem[] = [
    { key: 'source', labelKey: 'nav.source', icon: Monitor },
    { key: 'video', labelKey: 'nav.video', icon: Video },
    { key: 'audio', labelKey: 'nav.audio', icon: Volume2 },
    { key: 'control', labelKey: 'nav.control', icon: Gamepad2 },
    { key: 'record', labelKey: 'nav.record', icon: Disc },
    { key: 'window', labelKey: 'nav.window', icon: AppWindow },
    { key: 'advanced', labelKey: 'nav.advanced', icon: CircleEllipsis },
  ];
  const tailItems: NavItem[] = [
    { key: 'environment', labelKey: 'nav.environment', icon: Container },
    { key: 'settings', labelKey: 'nav.settings', icon: Settings },
    // 末位：不是页面，只开「关于」弹窗（`aboutOpen` 是它与品牌行共用的开关）
    { key: 'about', labelKey: 'nav.about', icon: Info, dialog: true },
  ];

  let sidebarEl: HTMLElement | undefined;
  let groupHeadEl: HTMLDivElement | undefined;
  let flyoutEl: HTMLDivElement | undefined;

  let groupOpen = readGroupExpanded();
  let flyoutOpen = false;
  let flyoutPinned = false;
  let flyoutLeft = 0;
  let flyoutTop = 0;
  let flyoutCloseTimer: ReturnType<typeof setTimeout> | undefined;

  $: groupActive = paramItems.some((it) => it.key === $page);
  $: headExpanded = $collapsed ? flyoutOpen : groupOpen;
  $: if (!$collapsed && flyoutOpen) closeFlyout();

  function select(it: NavItem) {
    if (it.dialog) {
      openAboutDialog();
      return;
    }
    page.set(it.key);
  }
  function onItemKeydown(e: KeyboardEvent, it: NavItem) {
    if (e.key === 'Enter' || e.key === ' ') {
      e.preventDefault();
      select(it);
    }
  }
  function toggle() {
    const next = !$collapsed;
    if (!next) closeFlyout();
    collapsed.set(next);
    writeSidebarCollapsed(next);
  }

  function setGroupOpen(open: boolean, persist = true) {
    groupOpen = open;
    if (persist) writeGroupExpanded(open);
  }
  function clearFlyoutTimer() {
    if (flyoutCloseTimer !== undefined) {
      clearTimeout(flyoutCloseTimer);
      flyoutCloseTimer = undefined;
    }
  }
  function positionFlyout() {
    if (!sidebarEl || !groupHeadEl) return;
    flyoutLeft = sidebarEl.getBoundingClientRect().right + 6;
    flyoutTop = groupHeadEl.getBoundingClientRect().top;
  }
  function openFlyout() {
    if (!$collapsed) return;
    positionFlyout();
    flyoutOpen = true;
  }
  function closeFlyout() {
    flyoutPinned = false;
    clearFlyoutTimer();
    flyoutOpen = false;
  }
  function scheduleFlyoutClose() {
    if (flyoutPinned) return;
    clearFlyoutTimer();
    flyoutCloseTimer = setTimeout(() => {
      flyoutCloseTimer = undefined;
      closeFlyout();
    }, 160);
  }
  function toggleGroupHead() {
    if (!$collapsed) {
      setGroupOpen(!groupOpen);
      return;
    }
    if (!flyoutOpen) {
      flyoutPinned = true;
      openFlyout();
    } else if (flyoutPinned) {
      closeFlyout();
    } else {
      // 悬停已打开时首次点击先钉住，避免「刚看到就关掉」
      flyoutPinned = true;
      clearFlyoutTimer();
    }
  }
  function onGroupHeadKeydown(e: KeyboardEvent) {
    if (e.key === 'Enter' || e.key === ' ') {
      e.preventDefault();
      toggleGroupHead();
    }
  }
  function onGroupHeadEnter() {
    if (!$collapsed) return;
    clearFlyoutTimer();
    openFlyout();
  }
  function onGroupHeadLeave() {
    if ($collapsed) scheduleFlyoutClose();
  }
  function onFlyoutEnter() {
    clearFlyoutTimer();
  }
  function onFlyoutLeave() {
    scheduleFlyoutClose();
  }
  function onFlyoutSelect(it: NavItem) {
    closeFlyout();
    select(it);
  }
  function onFlyoutItemKeydown(e: KeyboardEvent, it: NavItem) {
    if (e.key === 'Enter' || e.key === ' ') {
      e.preventDefault();
      onFlyoutSelect(it);
    }
  }
  function onDocClick(e: MouseEvent) {
    if (!flyoutOpen) return;
    const target = e.target;
    if (!(target instanceof Node)) return;
    if (groupHeadEl?.contains(target) || flyoutEl?.contains(target)) return;
    closeFlyout();
  }
  function onWindowKeydown(e: KeyboardEvent) {
    if (e.key === 'Escape' && flyoutOpen) closeFlyout();
  }
  function onWindowResize() {
    if (flyoutOpen) closeFlyout();
  }

  onDestroy(() => clearFlyoutTimer());
</script>

<svelte:window on:keydown={onWindowKeydown} on:resize={onWindowResize} />
<svelte:document on:click={onDocClick} />

<aside class="sidebar" bind:this={sidebarEl}>
  <Brand />
  <nav class="nav">
    <!-- 收起态下只剩图标，hover（或键盘聚焦）时以自绘提示显示该入口的标题（规格 `hover-tooltip`）；
         取值复用与下方 nav-text 同一个 label，不另立一份标题表。展开态传空即不挂这条提示。
         提示落到栏外（`placement: 'right'`）—— 侧边栏自身会横向裁剪，提示层挂在应用级才不被裁。 -->
    <div
      class="nav-item"
      class:active={$page === devicesItem.key}
      use:tip={$collapsed ? { text: $t(devicesItem.labelKey), placement: 'right' } : null}
      on:click={() => select(devicesItem)}
      on:keydown={(e) => onItemKeydown(e, devicesItem)}
      role="button"
      tabindex="0"
    >
      <svelte:component this={devicesItem.icon} />
      <span class="nav-text">{$t(devicesItem.labelKey)}</span>
    </div>

    <!-- 全局参数二级分组：组头非页面入口，只切换分组展开/收起；收起态组头改为在右侧弹式子菜单 -->
    <div class="nav-group" class:open={groupOpen} class:has-active={groupActive}>
      <div
        class="nav-item nav-group-head"
        bind:this={groupHeadEl}
        role="button"
        tabindex="0"
        aria-expanded={headExpanded}
        aria-controls="navGlobalParams"
        on:click={toggleGroupHead}
        on:keydown={onGroupHeadKeydown}
        on:mouseenter={onGroupHeadEnter}
        on:mouseleave={onGroupHeadLeave}
      >
        <MonitorCog />
        <span class="nav-text">{$t('nav.globalParams')}</span>
        <ChevronDown class="nav-caret" />
      </div>
      <div class="nav-sub-wrap">
        <div class="nav-sub" id="navGlobalParams" inert={!groupOpen || $collapsed}>
          {#each paramItems as it (it.key)}
            <div
              class="nav-item"
              class:active={$page === it.key}
              use:tip={$collapsed ? { text: $t(it.labelKey), placement: 'right' } : null}
              on:click={() => select(it)}
              on:keydown={(e) => onItemKeydown(e, it)}
              role="button"
              tabindex="0"
            >
              <svelte:component this={it.icon} />
              <span class="nav-text">{$t(it.labelKey)}</span>
            </div>
          {/each}
        </div>
      </div>
    </div>

    <div class="nav-sep"></div>
    {#each tailItems as it (it.key)}
      <div
        class="nav-item"
        class:active={!it.dialog && $page === it.key}
        use:tip={$collapsed ? { text: $t(it.labelKey), placement: 'right' } : null}
        on:click={() => select(it)}
        on:keydown={(e) => onItemKeydown(e, it)}
        role="button"
        tabindex="0"
      >
        <svelte:component this={it.icon} />
        <span class="nav-text">{$t(it.labelKey)}</span>
      </div>
    {/each}
  </nav>
  <button class="collapse-btn" on:click={toggle}>
    <ChevronsLeft />
    <span class="nav-text">{$t('sidebar.collapse')}</span>
  </button>
</aside>

{#if $collapsed}
  <div
    class="nav-flyout"
    class:open={flyoutOpen}
    bind:this={flyoutEl}
    style:left={`${flyoutLeft}px`}
    style:top={`${flyoutTop}px`}
    inert={!flyoutOpen}
    role="menu"
    tabindex="-1"
    aria-label={$t('nav.globalParams')}
    on:mouseenter={onFlyoutEnter}
    on:mouseleave={onFlyoutLeave}
  >
    <div class="nav-flyout-title">{$t('nav.globalParams')}</div>
    {#each paramItems as it (it.key)}
      <div
        class="nav-item"
        class:active={$page === it.key}
        role="menuitem"
        tabindex="0"
        on:click={() => onFlyoutSelect(it)}
        on:keydown={(e) => onFlyoutItemKeydown(e, it)}
      >
        <svelte:component this={it.icon} />
        <span class="nav-text">{$t(it.labelKey)}</span>
      </div>
    {/each}
  </div>
{/if}
