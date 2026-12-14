<script lang="ts">
  // 「关于」弹窗（spec `about-page` + `app-update`）。它**不是页面**：没有页键、不切页、
  // 不参与顶部标题，两个入口（侧边栏末位的「关于」与顶部品牌行）共用 `store` 的 `aboutOpen`。
  //
  // 面板是一个固定壳（关闭键 / 品牌图形 / 产品名）+ 两个内容视图：
  // - 关于视图：版本行、技术栈、三颗外链 + 「检查更新」；
  // - 更新视图：打开即检查，按结果切换到已是最新 / 发现新版 / 下载中 / 可重启 / 失败。
  // 两个视图叠在同一栅格里；隐藏的那个脱离栅格流，避免把弹窗撑到另一视图的高度。
  // 宽高由脚本按当前视图内容定值（`animateModalHeight`），与原型同一套观感。
  //
  // 类名与版式与原型 `ui-design/launcher-prototype.html` 逐一同名（`about-*` / `update-*`）；
  // 弹出 / 关闭动画仍用 Svelte 过渡（原型用 CSS keyframes）。
  import { onDestroy, onMount, tick } from 'svelte';
  import { get } from 'svelte/store';
  import { fade } from 'svelte/transition';
  import { listen } from '@tauri-apps/api/event';
  import {
    aboutOpen,
    appVersion,
    appUpdateBusy,
    compat,
    deviceCounts,
    proxies,
    pushToast,
    runAppUpdateCheck,
    toasts,
    updateOpenIntent,
  } from '../lib/store';
  import {
    applyAppUpdate,
    cancelAppUpdate,
    openExternalLink,
    startAppUpdate,
    switchAppUpdateChannel,
    EVENT_APP_UPDATE_PROGRESS,
  } from '../lib/api';
  import { backdropClose } from '../lib/backdrop';
  import type { AppUpdateCheck, AppUpdateProgress, ChannelView } from '../lib/types';
  import { copyText } from '../lib/clipboard';
  import { channelLabel } from '../lib/channel';
  import { errorTextOf } from '../lib/message';
  import { DIALOG_FADE, DIALOG_SCALE, dialogScale } from '../lib/motion';
  import { t, type MessageKey } from '../lib/i18n';
  import { tip } from '../lib/tooltip';
  import logoMark from '../../assets/icons/desktop/256x256.png';
  import {
    X,
    Copy,
    Check,
    Github,
    Scale,
    Globe,
    Cpu,
    FileCode,
    Shapes,
    RefreshCw,
    CircleCheck,
    CircleAlert,
    CloudDownload,
    RotateCw,
  } from 'lucide-svelte';

  /** 值未就绪时的占位：不是空值，也不是一个错误版本号。 */
  const PLACEHOLDER = '—';
  /** 复制成功反馈时长 —— 与 `LaunchBar` 的命令复制同一档（同一套反馈，不新造第二套）。 */
  const COPIED_MS = 1400;

  // 入场与关闭：遮罩淡入 + 面板缩放 —— 与添加设备 / 设备参数同一份参数（`src/lib/motion.ts`，
  // 2026-11-12 定稿 B：位移仅限过渡播放期间，播完 transform 被移除，内容静止在布局位置）。

  $: appVer = $appVersion ?? PLACEHOLDER;
  $: scrcpyVer = $compat?.bestFit ?? PLACEHOLDER;

  // ── 复制版本号（spec「版本行的复制入口」）──
  let copiedKey = '';
  let copyTimer: ReturnType<typeof setTimeout> | null = null;
  let copyErr: unknown = null;

  async function copyVersion(key: string, text: string): Promise<void> {
    if (!text || text === PLACEHOLDER) return;
    copyErr = null;
    try {
      await copyText(text);
    } catch (e) {
      copiedKey = '';
      copyErr = e;
      return;
    }
    copiedKey = key;
    if (copyTimer) clearTimeout(copyTimer);
    copyTimer = setTimeout(() => {
      copiedKey = '';
      copyTimer = null;
    }, COPIED_MS);
  }

  function onRowKeydown(e: KeyboardEvent, key: string, text: string): void {
    if (e.key === 'Enter' || e.key === ' ') {
      e.preventDefault();
      void copyVersion(key, text);
    }
  }

  // ── 外链：只传语义键，地址在后端 `links.rs`（全仓唯一来源）──
  let linkErr: unknown = null;

  async function openLink(link: 'repo' | 'license' | 'website'): Promise<void> {
    linkErr = null;
    try {
      await openExternalLink(link);
    } catch (e) {
      linkErr = e;
    }
  }

  // ── 视图切换 ─────────────────────────────────────────────
  type View = 'about' | 'update';
  type UpdateKind =
    | 'checking'
    | 'upToDate'
    | 'installedNewer'
    | 'available'
    | 'downloading'
    | 'ready'
    | 'failed';
  type FailureKind = 'check' | 'download' | 'noAsset' | 'write';

  interface UpdateModel {
    kind: UpdateKind;
    current: string;
    latest: string;
    percent: number;
    channel: ChannelView | null;
    phase: 'download' | 'verify';
    failure: FailureKind | null;
  }

  const FAILURE_COPY: Record<
    FailureKind,
    { title: MessageKey; desc: MessageKey }
  > = {
    check: { title: 'about.failure.check.title', desc: 'about.failure.check.desc' },
    download: {
      title: 'about.failure.download.title',
      desc: 'about.failure.download.desc',
    },
    noAsset: {
      title: 'about.failure.noAsset.title',
      desc: 'about.failure.noAsset.desc',
    },
    write: {
      title: 'about.failure.write.title',
      desc: 'about.failure.write.desc',
    },
  };

  function initialUpdate(current: string): UpdateModel {
    return {
      kind: 'checking',
      current,
      latest: '',
      percent: 0,
      channel: null,
      phase: 'download',
      failure: null,
    };
  }

  function modelFromCheck(res: AppUpdateCheck): UpdateModel {
    const kind: UpdateKind =
      res.state === 'updateAvailable'
        ? 'available'
        : res.state === 'ready'
          ? 'ready'
          : res.state === 'installedNewer'
            ? 'installedNewer'
            : 'upToDate';
    return {
      kind,
      current: res.current,
      latest: res.latest,
      percent: 0,
      channel: null,
      phase: 'download',
      failure: null,
    };
  }

  // 打开意图由 store 传入：`check` = 手动入口，`result` = 自动检查已得到的结果。
  // 读一次即消费，避免下次从关于入口打开时残留更新视图。
  const openIntent = get(updateOpenIntent);
  updateOpenIntent.set(null);

  let view: View = openIntent ? 'update' : 'about';
  let update: UpdateModel =
    openIntent?.mode === 'result'
      ? modelFromCheck(openIntent.result)
      : initialUpdate('');
  let modalEl: HTMLDivElement;
  let updateViewEl: HTMLDivElement;
  let updateInnerEl: HTMLDivElement;
  let disposed = false;
  let downloading = false;
  let checkSeq = 0;
  let unlistenProgress: (() => void) | null = null;

  $: currentLabel = update.current || appVer;
  $: latestLabel =
    update.kind === 'checking' ? $t('about.update.latestPending') : update.latest || PLACEHOLDER;
  $: failureCopy = update.failure ? FAILURE_COPY[update.failure] : FAILURE_COPY.check;
  $: channelText = $t('about.update.channel', {
    channel: update.channel ? channelLabel(update.channel, $t) : $t('about.update.channelConnecting'),
  });
  /** 候选通道数 = GitHub 直连 + 运行环境页配置的代理地址（与运行环境页同一算法）。 */
  $: channelCount = $proxies.proxies.length + 1;
  /** 只在下载资产阶段、且确实有别的通道可换时提供切换；校验阶段与只剩直连时不出现。 */
  $: canSwitchChannel =
    update.kind === 'downloading' && update.phase === 'download' && channelCount > 1;
  $: hasActions =
    update.kind === 'available' ||
    update.kind === 'downloading' ||
    update.kind === 'ready' ||
    update.kind === 'checking' ||
    update.kind === 'upToDate' ||
    update.kind === 'installedNewer' ||
    (update.kind === 'failed' && update.failure !== 'write');

  /**
   * 把弹窗高度从当前值平滑过渡到更新内容所需高度。
   *
   * 高度直接由 `.update-inner` 量出：不量整个面板，是因为品牌图形 / 产品名的收起过渡
   * 还在进行中，量面板会读到中间值、把更新视图留出一截空白。
   * 26 + 22 是弹窗上下内边距，1 + 1 是边框，14 是更新视图顶部内边距，最后 1px 防亚像素裁边。
   */
  async function animateModalHeight(): Promise<void> {
    await tick();
    if (!modalEl || !updateInnerEl) return;
    const next = updateInnerEl.offsetHeight + 26 + 22 + 1 + 1 + 14 + 1;
    modalEl.style.height = `${next}px`;
  }

  async function setUpdate(next: UpdateModel): Promise<void> {
    update = next;
    await animateModalHeight();
  }

  function errorKind(e: unknown, fallback: FailureKind): FailureKind {
    const kind = (e as { kind?: unknown } | null)?.kind;
    return kind === 'check' || kind === 'download' || kind === 'noAsset' || kind === 'write'
      ? kind
      : fallback;
  }

  function close(): void {
    // 下载中关闭即取消（与原型一致）；已校验完成的包由后端保留。
    // 取消反馈在这里统一发一次：关闭键与「取消下载」都经由本函数关闭。
    if (downloading) {
      void cancelAppUpdate().catch(() => {});
      pushToast('info', $t('about.update.canceled'));
    }
    aboutOpen.set(false);
  }

  /** 低意图手势（遮罩 / Escape）在下载中不关闭，只提示停止入口；关闭键仍是明确的取消路径。 */
  function guardedClose(): void {
    if (downloading) {
      // 页面级气泡不去重：同一提示还在显示时再次误触不应叠加。
      const text = $t('about.update.closeBlocked');
      if (!get(toasts).some((item) => item.text === text)) pushToast('info', text);
      return;
    }
    close();
  }

  function onKeydown(e: KeyboardEvent): void {
    if (e.key === 'Escape' && $aboutOpen) guardedClose();
  }

  function hideImg(e: Event): void {
    (e.target as HTMLImageElement).remove();
  }

  // ── 更新流程 ─────────────────────────────────────────────

  async function applyCheck(res: AppUpdateCheck): Promise<void> {
    await setUpdate(modelFromCheck(res));
  }

  async function runCheck(): Promise<void> {
    const seq = ++checkSeq;
    const current = appVer === PLACEHOLDER ? '' : appVer;
    await setUpdate(initialUpdate(current));
    try {
      const res = await runAppUpdateCheck();
      if (disposed || seq !== checkSeq) return;
      await applyCheck(res);
    } catch (e) {
      if (disposed || seq !== checkSeq) return;
      await setUpdate({
        ...initialUpdate(current),
        kind: 'failed',
        failure: errorKind(e, 'check'),
      });
    }
  }

  /** 「检查更新」入口：先锁住关于视图的高度，再切视图并立即发起检查。 */
  async function openUpdate(): Promise<void> {
    if (modalEl) modalEl.style.height = `${modalEl.offsetHeight}px`;
    view = 'update';
    await animateModalHeight();
    updateViewEl?.focus({ preventScroll: true });
    void runCheck();
  }

  function recheck(): void {
    void runCheck();
  }

  async function beginDownload(): Promise<void> {
    if (downloading) return;
    downloading = true;
    appUpdateBusy.set(true);
    await setUpdate({ ...update, kind: 'downloading', percent: 0, channel: null, phase: 'download' });
    try {
      const outcome = await startAppUpdate();
      downloading = false;
      if (disposed) return;
      if (outcome.status === 'ready') {
        await setUpdate({
          ...update,
          kind: 'ready',
          latest: outcome.version || update.latest,
          percent: 100,
          phase: 'verify',
        });
      } else {
        close();
      }
    } catch (e) {
      downloading = false;
      if (disposed) return;
      await setUpdate({ ...update, kind: 'failed', failure: errorKind(e, 'download') });
    } finally {
      appUpdateBusy.set(false);
    }
  }

  function retry(): void {
    if (update.failure === 'download') {
      void beginDownload();
    } else {
      void runCheck();
    }
  }

  function cancelDownload(): void {
    close();
  }

  /**
   * 「切换通道」：只发命令，不改界面状态。
   *
   * 切换后的进度与通道由后端重发的进度事件驱动；命令失败通常表示下载已经结束，
   * 此时把界面置为失败态反而会盖掉真实状态，故只保持现状。
   */
  async function switchChannel(): Promise<void> {
    try {
      await switchAppUpdateChannel();
    } catch {
      // 状态以后端事件为准，这里不把一次陈旧点击呈现成更新失败。
    }
  }

  async function applyUpdate(): Promise<void> {
    appUpdateBusy.set(true);
    try {
      await applyAppUpdate();
      // exe / AppImage 会在后端重启进程；deb 已交给系统安装器，界面停在可重启。
    } catch (e) {
      if (disposed) return;
      await setUpdate({ ...update, kind: 'failed', failure: errorKind(e, 'write') });
    } finally {
      appUpdateBusy.set(false);
    }
  }

  // ── 生命周期 ─────────────────────────────────────────────

  onMount(() => {
    // 直接以更新视图打开时，首帧就按更新内容定高并把焦点移进去；
    // 预置结果不再发起第二次检查，手动入口才调用 `runCheck`。
    appUpdateBusy.set(false);
    if (view === 'update') {
      void animateModalHeight();
      updateViewEl?.focus({ preventScroll: true });
      if (openIntent?.mode === 'check') void runCheck();
    }

    let active = true;
    void listen<AppUpdateProgress>(EVENT_APP_UPDATE_PROGRESS, (e) => {
      if (!active || update.kind !== 'downloading') return;
      update = {
        ...update,
        percent: e.payload.percent,
        channel: e.payload.channelView ?? null,
        phase: e.payload.phase,
      };
    }).then((unlisten) => {
      if (active) unlistenProgress = unlisten;
      else unlisten();
    });
    return () => {
      active = false;
    };
  });

  onDestroy(() => {
    disposed = true;
    if (copyTimer) clearTimeout(copyTimer);
    unlistenProgress?.();
    unlistenProgress = null;
    if (downloading) void cancelAppUpdate().catch(() => {});
  });

  let primaryLabel = '';
  $: primaryLabel =
    update.kind === 'ready'
      ? $t('about.update.restartApply')
      : update.kind === 'available'
        ? $t('about.update.apply')
        : '';
</script>

<svelte:window on:keydown={onKeydown} />

<div class="overlay about-overlay show" transition:fade={DIALOG_FADE}>
  <div class="overlay-backdrop" role="presentation" use:backdropClose={guardedClose} />
  <div
    class="modal about-modal"
    class:update-mode={view === 'update'}
    transition:dialogScale={DIALOG_SCALE}
    role="dialog"
    aria-modal="true"
    aria-label={view === 'about' ? $t('about.dialogLabel') : $t('about.updateLabel')}
    bind:this={modalEl}
  >
    <div class="about-drag-strip" data-tauri-drag-region="deep" aria-hidden="true"></div>
    <button class="about-close" aria-label={$t('about.close')} on:click={close}><X /></button>

    <div class="modal-drag-head" data-tauri-drag-region="deep">
      <div class="about-logo"><img src={logoMark} alt="FreeControl" on:error={hideImg} />F</div>
      <div class="about-name">FreeControl</div>
    </div>

    <div class="about-views">
      <!-- 关于视图 -->
      <div
        class="about-view"
        class:is-hidden={view === 'update'}
        aria-hidden={view === 'update'}
      >
        <div class="about-ver">
          <div
            class="about-ver-row"
            role="button"
            tabindex="0"
            use:tip={appVer === PLACEHOLDER ? $t('about.versionPending') : $t('about.copyVersion')}
            aria-label={copiedKey === 'app' ? $t('about.copiedAppVersion') : $t('about.copyAppVersion')}
            on:click={() => copyVersion('app', appVer)}
            on:keydown={(e) => onRowKeydown(e, 'app', appVer)}
          >
            <span class="about-ver-name">FreeControl<span class="about-ver-tag">{$t('about.appTag')}</span></span>
            <span class="about-ver-val">{appVer}</span>
            <span class="about-copy" class:ok={copiedKey === 'app'} aria-hidden="true">
              {#if copiedKey === 'app'}<Check />{:else}<Copy />{/if}
            </span>
          </div>
          <div
            class="about-ver-row"
            role="button"
            tabindex="0"
            use:tip={scrcpyVer === PLACEHOLDER ? $t('about.versionPending') : $t('about.copyVersion')}
            aria-label={copiedKey === 'scrcpy' ? $t('about.copiedScrcpyVersion') : $t('about.copyScrcpyVersion')}
            on:click={() => copyVersion('scrcpy', scrcpyVer)}
            on:keydown={(e) => onRowKeydown(e, 'scrcpy', scrcpyVer)}
          >
            <span class="about-ver-name">scrcpy<span class="about-ver-tag">{$t('about.scrcpyTag')}</span></span>
            <span class="about-ver-val">{scrcpyVer}</span>
            <span class="about-copy" class:ok={copiedKey === 'scrcpy'} aria-hidden="true">
              {#if copiedKey === 'scrcpy'}<Check />{:else}<Copy />{/if}
            </span>
          </div>
        </div>

        <div class="about-chips-title">{$t('about.stack')}</div>
        <div class="chips">
          <span class="chip"><Cpu />Rust + Tauri 2</span>
          <span class="chip"><FileCode />Svelte + Vite + TypeScript</span>
          <span class="chip"><Shapes />{$t('about.lucide')}</span>
        </div>

        <!-- 三颗外链 + 一颗应用内动作；「更新日志」已由「检查更新」取代。 -->
        <div class="about-links">
          <button class="btn" on:click={() => openLink('website')}><Globe />{$t('about.website')}</button>
          <button class="btn" on:click={() => openLink('repo')}><Github />GitHub</button>
          <button class="btn" on:click={openUpdate}><RefreshCw />{$t('about.updateLabel')}</button>
          <button class="btn" on:click={() => openLink('license')}><Scale />{$t('about.license')}</button>
        </div>
        {#if linkErr}
          <div class="hint dl-error">{errorTextOf(linkErr, $t)}</div>
        {/if}
        {#if copyErr}
          <div class="hint dl-error">{$t('about.copyFailed', { reason: errorTextOf(copyErr, $t) })}</div>
        {/if}

        <div class="about-foot">© 2026 pdone</div>
      </div>

      <!-- 更新视图 -->
      <div
        class="about-view about-view-update"
        class:is-hidden={view !== 'update'}
        aria-hidden={view !== 'update'}
        tabindex="-1"
        aria-live="polite"
        bind:this={updateViewEl}
      >
        <div class="update-inner" bind:this={updateInnerEl}>
          <div class="update-drag-head" data-tauri-drag-region="deep">
            <div
              class="update-icon"
              class:checking={update.kind === 'checking'}
              class:ok={update.kind === 'upToDate' || update.kind === 'installedNewer' || update.kind === 'ready'}
              class:accent={update.kind === 'available' || update.kind === 'downloading'}
              class:warn={update.kind === 'failed'}
              aria-hidden="true"
            >
              {#if update.kind === 'failed'}
                <CircleAlert />
              {:else if update.kind === 'upToDate' || update.kind === 'installedNewer' || update.kind === 'ready'}
                <CircleCheck />
              {:else if update.kind === 'checking'}
                <RefreshCw />
              {:else}
                <CloudDownload />
              {/if}
            </div>
            <div class="update-title">
              {#if update.kind === 'checking'}
                {$t('about.update.checkingTitle')}
              {:else if update.kind === 'upToDate'}
                {$t('about.update.upToDateTitle')}
              {:else if update.kind === 'installedNewer'}
                {$t('about.update.installedNewerTitle')}
              {:else if update.kind === 'available'}
                {$t('about.update.availableTitle', { version: update.latest })}
              {:else if update.kind === 'downloading'}
                {$t('about.update.downloadingTitle', { version: update.latest })}
              {:else if update.kind === 'ready'}
                {$t('about.update.readyTitle')}
              {:else}
                {$t(failureCopy.title)}
              {/if}
            </div>
          </div>

          {#if update.kind === 'checking'}
            <div class="update-desc">{$t('about.update.checkingDesc')}</div>
          {:else if update.kind === 'upToDate'}
            <div class="update-desc">{$t('about.update.upToDateDesc', { version: update.current })}</div>
          {:else if update.kind === 'installedNewer'}
            <div class="update-desc">
              {$t('about.update.installedNewerDesc', { current: update.current, latest: update.latest })}
            </div>
          {:else if update.kind === 'available'}
            <div class="update-desc">{$t('about.update.availableDesc')}</div>
          {:else if update.kind === 'downloading'}
            <div class="update-desc">{$t('about.update.downloadingDesc')}</div>
          {:else if update.kind === 'ready'}
            <div class="update-desc">{$t('about.update.readyDesc')}</div>
          {:else}
            <div class="update-desc">{$t(failureCopy.desc)}</div>
          {/if}

          <div class="update-versions" class:is-invisible={update.kind === 'failed'}>
            <div class="update-ver"><span>{$t('about.update.current')}</span><b>{currentLabel}</b></div>
            <div class="update-ver"><span>{$t('about.update.latest')}</span><b>{latestLabel}</b></div>
          </div>

          {#if update.kind === 'downloading'}
            <div class="update-progress">
              <div class="update-progress-head">
                <span>{update.phase === 'verify' ? $t('about.update.verifying') : $t('about.update.downloading')}</span>
                <span>{update.phase === 'verify' ? 100 : update.percent}%</span>
              </div>
              <div class="update-progress-track">
                <div
                  class="update-progress-bar"
                  style:width={`${update.phase === 'verify' ? 100 : update.percent}%`}
                />
              </div>
              <div class="update-channel">
                <span class="update-channel-text">{channelText}</span>
                {#if canSwitchChannel}
                  <button
                    class="update-switch"
                    type="button"
                    on:click={switchChannel}
                    use:tip={$t('about.update.switchChannelTip')}
                  >
                    {$t('about.update.switchChannel')}
                  </button>
                {/if}
              </div>
            </div>
          {/if}

          {#if hasActions}
            <div class="update-actions">
              {#if update.kind === 'available' || update.kind === 'ready'}
                <button class="btn primary" on:click={update.kind === 'available' ? beginDownload : applyUpdate}>
                  {#if update.kind === 'ready'}<RotateCw />{:else}<CloudDownload />{/if}{primaryLabel}
                </button>
              {:else if update.kind === 'downloading'}
                <button class="btn" on:click={cancelDownload}>{$t('about.update.cancelDownload')}</button>
              {:else if update.kind === 'checking'}
                <button class="btn" disabled><RefreshCw />{$t('about.update.recheck')}</button>
              {:else if update.kind === 'upToDate' || update.kind === 'installedNewer'}
                <button class="btn" on:click={recheck}><RefreshCw />{$t('about.update.recheck')}</button>
              {:else if update.kind === 'failed'}
                <button class="btn" on:click={retry}><RefreshCw />{$t('about.update.retry')}</button>
              {/if}
            </div>
          {/if}

          {#if update.kind === 'ready' && $deviceCounts.connected > 0}
            <div class="update-hint">
              {$deviceCounts.connected === 1
                ? $t('about.update.restartHint.one')
                : $t('about.update.restartHint.other', { count: $deviceCounts.connected })}
            </div>
          {/if}
        </div>
      </div>
    </div>
  </div>
</div>
