<script lang="ts">
  // 「设置」页（spec `app-preferences`）：本程序自身的外观、更新、外部控制与日志内容。
  // 页键 `settings`、入口名「设置」、组件文件名三处一致（页面身份三件套）。
  //
  // 外观两个字段走 setThemeMode / setAccent（改 `config.ui`），视觉由 theme.ts 的订阅立即应用；
  // 自动更新走 setAutoUpdate / setUpdateFrequency（改 `config.update`），上次检查时间由检查包装写入。
  // 两者都复用既有去抖保存，不碰 `defaults.*`。右列是自动更新 + 托盘两张卡叠放，
  // 外观跨其高度；托盘卡只在后端报告可用时渲染（非 Windows 不出现）。
  // 字体与外部控制同排；日志内容由 `SettingsLogCards` 渲染：运行日志参数 / 日志文件同排在前，
  // 会话输出独占整行放在页面底部。界面语言是本次新增的第三个外观字段：改 `config.ui.language`，
  // 由 i18n 订阅立即应用。外部控制走独立 `config.externalControl`，服务状态由后端事件同步。
  import { tick } from 'svelte';
  import {
    config,
    openUpdateDialog,
    localControlStatus,
    setAccent,
    setAutoUpdate,
    setCloseToTray,
    setCodeFont,
    setFuyuEnabled,
    clearAccessPassword,
    saveAccessPassword,
    setLockAfter,
    setThemeMode,
    setTrayIconStyle,
    setUiFont,
    setUiLanguage,
    setUiScale,
    setUpdateFrequency,
    trayReady,
    setControllerAutoShow,
    setControllerDock,
  } from '../lib/store';
  import {
    ACCENTS,
    DEFAULT_ACCENT,
    DEFAULT_THEME,
    inkFor,
    normalizeHex,
    type ThemeMode,
  } from '../lib/theme';
  import { openFuyuProjectPage, openLocalControlDocs } from '../lib/api';
  import { errorTextOf } from '../lib/message';
  import { DEFAULT_UI_SCALE, SCALES } from '../lib/scale';
  import { segSlide } from '../lib/segSlide';
  import HelpTip from './HelpTip.svelte';
  import FontPicker from './FontPicker.svelte';
  import LockAfterSelect from './LockAfterSelect.svelte';
  import SettingsLogCards from './SettingsLogCards.svelte';
  import ControllerButtonsDialog from './ControllerButtonsDialog.svelte';
  import { Check, Eye, EyeOff, RefreshCw } from 'lucide-svelte';
  import {
    CONTROLLER_DOCKS,
    enabledControllerCount,
    resolveControllerPrefs,
  } from '../lib/controllerPrefs';
  import { CONTROLLER_DOCK_META } from '../lib/controllerCatalog';
  import { DEFAULT_LANGUAGE, t, type MessageKey } from '../lib/i18n';
  import type {
    AccessPrefs,
    LanguagePref,
    LockAfter,
    TrayIconStyle,
    UpdateFrequency,
    UpdatePrefs,
  } from '../lib/types';

  const THEMES: Array<{ value: ThemeMode; labelKey: MessageKey }> = [
    { value: 'system', labelKey: 'settings.theme.system' },
    { value: 'dark', labelKey: 'settings.theme.dark' },
    { value: 'light', labelKey: 'settings.theme.light' },
  ];

  const UPDATES: Array<{ value: UpdateFrequency; labelKey: MessageKey }> = [
    { value: 'launch', labelKey: 'settings.update.freq.launch' },
    { value: 'daily', labelKey: 'settings.update.freq.daily' },
    { value: 'weekly', labelKey: 'settings.update.freq.weekly' },
    { value: 'monthly', labelKey: 'settings.update.freq.monthly' },
  ];

  const LANGUAGES: Array<{ value: LanguagePref; labelKey: MessageKey }> = [
    { value: 'system', labelKey: 'settings.language.followSystem' },
    { value: 'zh', labelKey: 'settings.language.zh' },
    { value: 'en', labelKey: 'settings.language.en' },
  ];

  const TRAY_STYLES: Array<{ value: TrayIconStyle; labelKey: MessageKey }> = [
    { value: 'color', labelKey: 'settings.tray.icon.color' },
    { value: 'white', labelKey: 'settings.tray.icon.white' },
    { value: 'black', labelKey: 'settings.tray.icon.black' },
  ];

  const TRAY_CLOSE_MODES: Array<{ value: boolean; labelKey: MessageKey }> = [
    { value: false, labelKey: 'settings.tray.close.exit' },
    { value: true, labelKey: 'settings.tray.close.hide' },
  ];

  const DEFAULT_UPDATE_PREFS: UpdatePrefs = {
    autoCheck: false,
    frequency: 'launch',
    lastCheckedAt: null,
  };

  const LOCK_AFTER_OPTIONS: Array<{ value: LockAfter; labelKey: MessageKey }> = [
    { value: 'never', labelKey: 'settings.access.lockAfter.never' },
    { value: 'restart', labelKey: 'settings.access.lockAfter.restart' },
    { value: 'tray', labelKey: 'settings.access.lockAfter.tray' },
    { value: '1m', labelKey: 'settings.access.lockAfter.min1' },
    { value: '5m', labelKey: 'settings.access.lockAfter.min5' },
    { value: '15m', labelKey: 'settings.access.lockAfter.min15' },
    { value: '30m', labelKey: 'settings.access.lockAfter.min30' },
    { value: '1h', labelKey: 'settings.access.lockAfter.hour1' },
    { value: '4h', labelKey: 'settings.access.lockAfter.hour4' },
  ];

  const DEFAULT_ACCESS: AccessPrefs = {
    passwordHash: null,
    salt: null,
    lockAfter: 'never',
  };

  $: language = $config?.ui?.language ?? DEFAULT_LANGUAGE;
  $: theme = ($config?.ui?.theme ?? DEFAULT_THEME) as ThemeMode;
  // 配置里的主题色已是合法 #rrggbb（后端归一化过）；这里再小写一次只为让「选中的预设」
  // 与色块取值逐字相等，不引入第二套判定。
  $: accent = ($config?.ui?.accent ?? DEFAULT_ACCENT).toLowerCase();
  // 当前主题色不与任何预设重合 ⇒ 算「自定义」，自定义色块显示选中标记。
  $: isCustom = !ACCENTS.some((a) => a.value === accent);
  // 界面缩放：配置里的取值已由后端归一化过，缺字段时按出厂 100%。
  $: uiScale = $config?.ui?.uiScale ?? DEFAULT_UI_SCALE;

  // 更新检查偏好：与外观同处「设置」，但独立落在 config.update。
  $: updatePrefs = $config?.update ?? DEFAULT_UPDATE_PREFS;
  // 托盘偏好：只在后端报告托盘可用时渲染卡片（非 Windows 或创建失败都不出现）。
  $: trayIconStyle = $config?.tray?.iconStyle ?? 'color';
  $: closeToTray = $config?.tray?.closeToTray ?? false;
  $: lastChecked = updatePrefs.lastCheckedAt
    ? formatTimestamp(updatePrefs.lastCheckedAt)
    : '';
  // 访问密码：两项都在才算已设置；输入只在「保存」时写配置。
  $: access = $config?.access ?? DEFAULT_ACCESS;
  $: accessEnabled = Boolean(access.passwordHash && access.salt);
  $: lockAfter = access.lockAfter ?? 'never';
  let passwordInput = '';
  let showPassword = false;
  let savingPassword = false;
  let accessError: unknown = null;
  let passwordEl: HTMLInputElement | null = null;
  $: fuyuEnabled = $config?.externalControl?.fuyuEnabled ?? false;
  $: controllerPrefs = resolveControllerPrefs($config?.controller);
  $: controllerButtonCount = enabledControllerCount(controllerPrefs);
  let controllerDialogOpen = false;
  $: externalStatus = $localControlStatus;
  $: externalRunning = fuyuEnabled && externalStatus.status === 'running';
  $: externalStarting =
    fuyuEnabled && !externalRunning && externalStatus.status !== 'error';
  $: externalAddress = externalRunning
    ? (externalStatus.baseUrl?.replace(/^https?:\/\//, '') ?? '')
    : '';

  let apiDocsOpenErr: unknown = null;
  let fuyuOpenErr: unknown = null;

  function onFuyuToggle(e: Event): void {
    setFuyuEnabled((e.currentTarget as HTMLInputElement).checked);
  }

  function onControllerAutoShowToggle(e: Event): void {
    setControllerAutoShow((e.currentTarget as HTMLInputElement).checked);
  }

  /** 保存访问密码：输入去空白后为空不提交；写入配置时才生成盐与哈希。 */
  async function savePassword(): Promise<void> {
    if (savingPassword || !passwordInput.trim()) return;
    savingPassword = true;
    accessError = null;
    try {
      await saveAccessPassword(passwordInput);
      // 保存后保留本次输入并以掩码呈现，眼睛可查看；要修改直接覆盖这段输入再保存。
      showPassword = false;
    } catch (e) {
      accessError = e;
    } finally {
      savingPassword = false;
    }
  }

  function onPasswordKeydown(e: KeyboardEvent): void {
    if (e.key === 'Enter') {
      e.preventDefault();
      void savePassword();
    }
  }

  function clearPassword(): void {
    accessError = null;
    passwordInput = '';
    clearAccessPassword();
  }

  /** 显隐切换会改变输入框 `type`，故用单向绑定而不是 `bind:value`（Svelte 不允许动态 type 配双向绑定）。 */
  function onPasswordInput(e: Event): void {
    passwordInput = (e.currentTarget as HTMLInputElement).value;
  }

  /**
   * 眼睛切换：切换 `type` 可能重置光标位置；记下选区，切回后把焦点与光标还给原处。
   * 入口在 mousedown 阶段阻止默认行为（模板里），指针点击不会把焦点从输入框抢走。
   */
  async function togglePasswordVisible(): Promise<void> {
    const el = passwordEl;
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

  function onTimingChange(e: CustomEvent<LockAfter>): void {
    setLockAfter(e.detail);
  }

  async function openApiDocs(): Promise<void> {
    apiDocsOpenErr = null;
    try {
      await openLocalControlDocs();
    } catch (e) {
      apiDocsOpenErr = e;
    }
  }

  async function openFuyu(): Promise<void> {
    fuyuOpenErr = null;
    try {
      await openFuyuProjectPage();
    } catch (e) {
      fuyuOpenErr = e;
    }
  }

  function pickPreset(value: string): void {
    setAccent(value);
  }

  function onAutoToggle(e: Event): void {
    setAutoUpdate((e.currentTarget as HTMLInputElement).checked);
  }

  /** 上次检查时间：本地 YYYY-MM-DD HH:mm；从未检查时由模板显示「尚未检查」。 */
  function formatTimestamp(at: number): string {
    const d = new Date(at);
    const pad = (n: number): string => String(n).padStart(2, '0');
    return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())} ${pad(d.getHours())}:${pad(d.getMinutes())}`;
  }

  /**
   * 自定义取色：控件的值由内核/系统取色器给出，形状本就是 `#rrggbb`。
   * 只在 `change`（确认）时写入 —— 拖动取色器时它自己会预览，不必每一帧都改配置。
   */
  function applyCustom(e: Event): void {
    const hex = normalizeHex((e.currentTarget as HTMLInputElement).value);
    if (hex) setAccent(hex);
  }
</script>

<div class="sec-head">
  <h2>{$t('nav.settings')}</h2>
  <p>{$t('settings.subtitle')}</p>
</div>

<div class="grid">
  <div class="card">
    <h3>{$t('settings.appearance.title')}</h3>
    <div class="field">
      <span class="flabel">{$t('settings.language.label')}<HelpTip title={$t('settings.language.helpTitle')} label={$t('settings.language.helpLabel')}>
          <span class="fhelp-p">{$t('settings.language.help')}</span>
        </HelpTip></span
      >
      <div class="seg" use:segSlide>
        {#each LANGUAGES as l (l.value)}
          <button class:active={language === l.value} on:click={() => setUiLanguage(l.value)}
            >{$t(l.labelKey)}</button
          >
        {/each}
      </div>
    </div>

    <div class="field">
      <span class="flabel">{$t('settings.theme.label')}<HelpTip title={$t('settings.theme.helpTitle')} label={$t('settings.theme.helpLabel')}>
          <span class="fhelp-p">{$t('settings.theme.help')}</span>
        </HelpTip></span
      >
      <!-- 主题组与其他组一致：药丸滑动与整页交叉淡入同时发生。 -->
      <div class="seg" use:segSlide>
        {#each THEMES as m (m.value)}
          <button class:active={theme === m.value} on:click={() => setThemeMode(m.value)}
            >{$t(m.labelKey)}</button
          >
        {/each}
      </div>
    </div>

    <div class="field">
      <span class="flabel">{$t('settings.accent.label')}<HelpTip title={$t('settings.accent.helpTitle')} label={$t('settings.accent.helpLabel')}>
          <span class="fhelp-p">{$t('settings.accent.help1')}</span>
          <span class="fhelp-p">{$t('settings.accent.help2')}</span>
        </HelpTip></span
      >
      <div class="swatches">
        {#each ACCENTS as a (a.value)}
          <button
            type="button"
            class="swatch"
            class:sel={accent === a.value}
            style:background={a.value}
            style:color={inkFor(a.value)}
            aria-label={$t(a.labelKey)}
            aria-pressed={accent === a.value}
            on:click={() => pickPreset(a.value)}
          >
            {#if accent === a.value}<Check />{/if}
          </button>
        {/each}
      </div>
      <div class="color-row">
        <!-- 原生取色控件：点击打开 WebView2/Chromium 的取色器（含色相/明度面板与吸管），
             值本就是 #rrggbb；只在 change（确认）时写入，拖动中由取色器自己预览。
             当前色不是任何预设时，这个色块承担「自定义」的选中标记（外环 + 对号）。 -->
        <label class="color-pick">
          <span>{$t('settings.accent.custom')}</span>
          <span class="color-swatch-wrap" class:sel={isCustom} style:color={inkFor(accent)}>
            <input
              type="color"
              value={accent}
              on:change={applyCustom}
              aria-label={$t('settings.accent.custom')}
            />
            {#if isCustom}<Check />{/if}
          </span>
        </label>
        <code class="accent-hex">{accent}</code>
      </div>
    </div>

    <div class="field">
      <span class="flabel">{$t('settings.uiScale.label')}<HelpTip title={$t('settings.uiScale.helpTitle')} label={$t('settings.uiScale.helpLabel')}>
          <span class="fhelp-p">{$t('settings.uiScale.help')}</span>
        </HelpTip></span
      >
      <div class="seg" use:segSlide>
        {#each SCALES as s (s.value)}
          <button
            class:active={uiScale === s.value}
            on:click={() => setUiScale(s.value)}
            >{s.label}</button
          >
        {/each}
      </div>
    </div>
  </div>

  <div class="card-stack">
    <div class="card">
      <h3>{$t('settings.update.title')}</h3>
      <div class="field">
        <div class="toggle">
          <span class="t-label"
            >{$t('settings.update.autoCheck')}<HelpTip title={$t('settings.update.helpTitle')} label={$t('settings.update.helpLabel')}>
              <span class="fhelp-p">{$t('settings.update.help')}</span>
            </HelpTip></span
          >
          <label class="switch">
            <input type="checkbox" checked={updatePrefs.autoCheck} on:change={onAutoToggle} />
            <span class="slider"></span>
          </label>
        </div>
      </div>
      <div class="field">
        <span class="flabel">{$t('settings.update.frequency')}</span>
        <div class="seg" use:segSlide>
          {#each UPDATES as f (f.value)}
            <button
              class:active={updatePrefs.frequency === f.value}
              disabled={!updatePrefs.autoCheck}
              on:click={() => setUpdateFrequency(f.value)}
              >{$t(f.labelKey)}</button
            >
          {/each}
        </div>
      </div>
      <div class="field">
        <div class="path-row auto-update-status">
          <button class="btn sm" on:click={() => openUpdateDialog()}>
            <RefreshCw />{$t('settings.update.check')}
          </button>
          <span class="hint">
            {updatePrefs.lastCheckedAt
              ? $t('settings.update.lastChecked', { time: lastChecked })
              : $t('settings.update.neverChecked')}
          </span>
        </div>
      </div>
    </div>

    {#if $trayReady}
      <div class="card">
        <h3>{$t('settings.tray.title')}</h3>
        <div class="field">
          <span class="flabel">{$t('settings.tray.icon.label')}<HelpTip title={$t('settings.tray.icon.helpTitle')} label={$t('settings.tray.icon.helpLabel')}>
              <span class="fhelp-p">{$t('settings.tray.icon.help')}</span>
            </HelpTip></span
          >
          <div class="seg" use:segSlide>
            {#each TRAY_STYLES as s (s.value)}
              <button
                class:active={trayIconStyle === s.value}
                on:click={() => void setTrayIconStyle(s.value)}
                >{$t(s.labelKey)}</button
              >
            {/each}
          </div>
        </div>
        <div class="field">
          <span class="flabel">{$t('settings.tray.close.label')}<HelpTip title={$t('settings.tray.close.helpTitle')} label={$t('settings.tray.close.helpLabel')}>
              <span class="fhelp-p">{$t('settings.tray.close.help')}</span>
            </HelpTip></span
          >
          <div class="seg" use:segSlide>
            {#each TRAY_CLOSE_MODES as m (m.value)}
              <button
                class:active={closeToTray === m.value}
                on:click={() => setCloseToTray(m.value)}
                >{$t(m.labelKey)}</button
              >
            {/each}
          </div>
        </div>
      </div>
    {/if}
  </div>

  <div class="card">
    <h3>{$t('settings.fonts.title')}</h3>
    <div class="field">
      <span class="flabel"
        >{$t('settings.fonts.ui.label')}<HelpTip title={$t('settings.fonts.ui.helpTitle')} label={$t('settings.fonts.ui.helpLabel')}>
          <span class="fhelp-p">{$t('settings.fonts.ui.help')}</span>
        </HelpTip></span
      >
      <FontPicker
        label={$t('settings.fonts.ui.label')}
        value={$config?.ui?.uiFont ?? null}
        on:change={(e) => setUiFont(e.detail)}
      />
      <div class="font-preview">
        <span class="font-preview-label">{$t('settings.fonts.preview')}</span>
        <span style:font-family="var(--font-sans)"
          >{$t('settings.fonts.previewText')}</span
        >
      </div>
    </div>

    <div class="field">
      <span class="flabel"
        >{$t('settings.fonts.code.label')}<HelpTip title={$t('settings.fonts.code.helpTitle')} label={$t('settings.fonts.code.helpLabel')}>
          <span class="fhelp-p">{$t('settings.fonts.code.help')}</span>
        </HelpTip></span
      >
      <FontPicker
        label={$t('settings.fonts.code.label')}
        value={$config?.ui?.codeFont ?? null}
        showMonoBadge
        on:change={(e) => setCodeFont(e.detail)}
      />
      <div class="font-preview">
        <span class="font-preview-label">{$t('settings.fonts.preview')}</span>
        <span style:font-family="var(--font-mono)"
          >{$t('settings.fonts.codePreviewText')}</span
        >
      </div>
    </div>
  </div>

  <div class="card">
    <h3>{$t('settings.external.title')}</h3>
    <div class="field">
      <div class="toggle">
        <span class="t-label"
          >{$t('settings.external.fuyu')}<HelpTip
            title={$t('settings.external.helpTitle')}
            label={$t('settings.external.helpLabel')}
          >
            <span class="fhelp-p">{$t('settings.external.help1')}</span>
            <span class="fhelp-p">{$t('settings.external.help2')}</span>
            <span class="fhelp-p">{$t('settings.external.help3')}</span>
          </HelpTip></span
        >
        <label class="switch">
          <input type="checkbox" checked={fuyuEnabled} on:change={onFuyuToggle} />
          <span class="slider"></span>
        </label>
      </div>
      {#if externalStarting}
        <div
          class="ext-loading"
          role="status"
          aria-label={$t('settings.external.starting')}
        >
          <span class="ext-spinner" aria-hidden="true"></span>
        </div>
      {:else if externalAddress}
        <div class="ext-line">
          <span class="ext-addr">{externalAddress}</span>
          <span class="ext-sep" aria-hidden="true">·</span>
          <button type="button" class="ext-link" on:click={() => void openApiDocs()}>
            {$t('settings.external.docs.label')}
          </button>
        </div>
      {/if}
      {#if apiDocsOpenErr}
        <div class="hint dl-error">{errorTextOf(apiDocsOpenErr, $t)}</div>
      {/if}
    </div>

    <div class="field">
      <div class="toggle">
        <span class="t-label"
          >{$t('settings.external.adapted.label')}<HelpTip
            title={$t('settings.external.adapted.helpTitle')}
            label={$t('settings.external.adapted.helpLabel')}
          >
            <span class="fhelp-p">{$t('settings.external.adapted.help1')}</span>
            <span class="fhelp-p">{$t('settings.external.adapted.help2')}</span>
          </HelpTip></span
        >
      </div>
      <div class="ext-tag-row">
        <button type="button" class="tag soft ext-tag" on:click={() => void openFuyu()}>
          {$t('settings.external.adapted.tag')}
        </button>
      </div>
      {#if fuyuOpenErr}
        <div class="hint dl-error">{errorTextOf(fuyuOpenErr, $t)}</div>
      {/if}
    </div>
  </div>

  <div class="card">
    <h3>{$t('settings.controller.title')}</h3>
    <div class="field">
      <div class="toggle">
        <span class="t-label"
          >{$t('settings.controller.autoShow')}<HelpTip
            title={$t('settings.controller.autoShowHelpTitle')}
            label={$t('settings.controller.autoShowHelpLabel')}
          >
            <span class="fhelp-p">{$t('settings.controller.autoShowHelp')}</span>
          </HelpTip></span
        >
        <label class="switch">
          <input
            type="checkbox"
            checked={controllerPrefs.autoShow}
            on:change={onControllerAutoShowToggle}
          />
          <span class="slider"></span>
        </label>
      </div>
    </div>

    <div class="field">
      <span class="flabel"
        >{$t('settings.controller.dock')}<HelpTip
          title={$t('settings.controller.dockHelpTitle')}
          label={$t('settings.controller.dockHelpLabel')}
        >
          <span class="fhelp-p">{$t('settings.controller.dockHelp')}</span>
        </HelpTip></span
      >
      <div class="seg" use:segSlide>
        {#each CONTROLLER_DOCKS as d (d)}
          <button
            class:active={controllerPrefs.dock === d}
            on:click={() => setControllerDock(d)}
            >{$t(CONTROLLER_DOCK_META[d].labelKey)}</button
          >
        {/each}
      </div>
    </div>

    <div class="field">
      <span class="flabel"
        >{$t('settings.controller.buttons')}<HelpTip
          title={$t('settings.controller.buttonsHelpTitle')}
          label={$t('settings.controller.buttonsHelpLabel')}
        >
          <span class="fhelp-p">{$t('settings.controller.buttonsHelp')}</span>
        </HelpTip></span
      >
      <div class="path-row">
        <span class="hint"
          >{$t('settings.controller.buttonsCount', { count: controllerButtonCount })}</span
        >
        <button class="btn sm" on:click={() => (controllerDialogOpen = true)}>
          {$t('settings.controller.configure')}
        </button>
      </div>
    </div>
  </div>

  {#if controllerDialogOpen}
    <ControllerButtonsDialog on:close={() => (controllerDialogOpen = false)} />
  {/if}

  <div class="card">
    <h3>{$t('settings.access.title')}</h3>
    <div class="access-grid">
      <div class="field">
        <span class="flabel"
          >{$t('settings.access.password.label')}<HelpTip
            title={$t('settings.access.password.helpTitle')}
            label={$t('settings.access.password.helpLabel')}
          >
            <span class="fhelp-p">{$t('settings.access.password.help1')}</span>
            <span class="fhelp-p">{$t('settings.access.password.help2')}</span>
            <span class="fhelp-p">{$t('settings.access.password.help3')}</span>
          </HelpTip></span
        >
        <div class="access-row">
          <div class="access-input-wrap">
            <input
              class="access-input"
              type={showPassword ? 'text' : 'password'}
              value={passwordInput}
              bind:this={passwordEl}
              on:input={onPasswordInput}
              placeholder={$t('settings.access.password.placeholder')}
              autocomplete="new-password"
              spellcheck="false"
              aria-label={$t('settings.access.password.label')}
              on:keydown={onPasswordKeydown}
            />
            <button
              type="button"
              class="access-eye"
              aria-label={showPassword
                ? $t('settings.access.password.hide')
                : $t('settings.access.password.show')}
              aria-pressed={showPassword}
              on:mousedown|preventDefault
              on:click={() => void togglePasswordVisible()}
            >
              {#if showPassword}<EyeOff />{:else}<Eye />{/if}
            </button>
          </div>
          <button
            class="btn sm"
            type="button"
            disabled={savingPassword || !passwordInput.trim()}
            on:click={() => void savePassword()}
          >
            {$t('settings.access.save')}
          </button>
          <button
            class="btn sm ghost"
            type="button"
            disabled={!accessEnabled}
            on:click={clearPassword}
          >
            {$t('settings.access.clear')}
          </button>
        </div>
        <div class="hint">
          {accessEnabled
            ? $t('settings.access.password.set')
            : $t('settings.access.password.unset')}
        </div>
        {#if accessError}
          <div class="hint dl-error">{errorTextOf(accessError, $t)}</div>
        {/if}
      </div>

      <div class="field">
        <span class="flabel"
          >{$t('settings.access.timing.label')}<HelpTip
            title={$t('settings.access.timing.helpTitle')}
            label={$t('settings.access.timing.helpLabel')}
          >
            <span class="fhelp-p">{$t('settings.access.timing.help')}</span>
          </HelpTip></span
        >
        <LockAfterSelect
          value={lockAfter}
          options={LOCK_AFTER_OPTIONS.map((option) => ({
            value: option.value,
            label: $t(option.labelKey),
          }))}
          label={$t('settings.access.timing.label')}
          on:change={onTimingChange}
        />
        {#if !accessEnabled}
          <div class="hint">{$t('settings.access.timing.inactive')}</div>
        {/if}
      </div>
    </div>
  </div>

  <SettingsLogCards />
</div>
