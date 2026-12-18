import { writable, derived, get } from 'svelte/store';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { getVersion } from '@tauri-apps/api/app';
import { listen } from '@tauri-apps/api/event';
import { BUILTIN_DEFAULTS, migrateInputModes, migrateToggleKeys } from './defaults';
import { buildArgs, mergeParams, mergeParamsForApp, normalizeAppOpenSource } from './command';
import { validateParams, validateOverrideValues, type ParamErrors } from './validate';
import {
  applyAppearance,
  installSystemThemeWatcher,
  DEFAULT_ACCENT,
  DEFAULT_THEME,
} from './theme';
import { applyFontStacks, writeFontCache } from './fonts';
import { applyUiScale, DEFAULT_UI_SCALE, isUiScale } from './scale';
import { readSidebarCollapsed } from './navPrefs';
import {
  DEFAULT_APP_SORT_DIRECTIONS,
  readAppSortPreference,
  readCachedApps,
  removeCachedApps,
  writeAppSortPreference,
  writeCachedApps,
  type AppSortDirections,
  type AppSortMode,
} from './appListCache';
import {
  applyLanguage,
  DEFAULT_LANGUAGE,
  isLanguagePref,
  resolvedLang,
  translateNow,
  type MessageKey,
} from './i18n';
import {
  readAppPins,
  readAppUsage,
  withAppLaunch,
  withPin,
  withoutDevicePins,
  withoutDeviceUsage,
  writeAppPins,
  writeAppUsage,
  type AppPins,
  type AppUsage,
} from './appActivity';
import { decideCloseAction } from './closeAction';
import { sortDevices } from './deviceSort';
import { acceptStatusSequence, reduceDeviceList } from './deviceSnapshot';
import {
  getConfig,
  saveConfig,
  getCompatStatus,
  getDeviceStatus,
  listSystemFonts,
  addDevice as addDeviceCmd,
  renameDevice as renameDeviceCmd,
  setWifiPort as setWifiPortCmd,
  deleteDevice as deleteDeviceCmd,
  setDeviceSortMode,
  setDeviceSortDirection,
  reorderDevices as reorderDevicesCmd,
  getEnvStatus,
  setScrcpyDir,
  getProxyList,
  addProxyAddress,
  removeProxyAddress,
  connectDevice as connectDeviceCmd,
  connectAll as connectAllCmd,
  disconnectDevice as disconnectDeviceCmd,
  disconnectSession as disconnectSessionCmd,
  disconnectAll as disconnectAllCmd,
  listDeviceApps,
  openApp as openAppCmd,
  listSessions,
  getSessionLog,
  clearSessionLog as clearSessionLogCmd,
  bringMainWindowToFront as bringMainWindowToFrontCmd,
  checkAppUpdate,
  getTrayStatus,
  getLocalControlStatus,
  setTrayIconStyle as setTrayIconStyleCmd,
  setTrayMenuLabels,
  setTrayHidden,
  markAppExiting,
  getControllerState,
  toggleDeviceController as toggleDeviceControllerCmd,
  setControllerLocked as setControllerLockedCmd,
  EVENT_CONTROLLER_NOTICE,
  EVENT_CONTROLLER_STATE,
  EVENT_DEVICE_STATUS,
  EVENT_LOCAL_CONTROL_STATUS,
  EVENT_SESSION_CHANGED,
  EVENT_TRAY_QUIT,
} from './api';
import { messageText } from './message';
import {
  DEFAULT_LOCK_AFTER,
  createPasswordRecord,
  idleThresholdMs,
  isAccessEnabled,
  shouldLockOnIdle,
  shouldLockOnStart,
  shouldLockOnTrayHide,
  verifyPassword,
} from './accessLock';
import type {
  AccessPrefs,
  AppConfig,
  AppEntry,
  AppOpenMode,
  AppParamEntry,
  AppUpdateCheck,
  CompatStatus,
  ConnectRequest,
  ConnectResult,
  ControllerButtonId,
  ControllerPrefs,
  ControllerRuntimeState,
  Defaults,
  Device,
  DeviceListDensity,
  DeviceListPrefs,
  DevicePageControlId,
  DeviceListSnapshot,
  DeviceStatus,
  DeviceStatusPayload,
  DeviceStatusView,
  EnvStatus,
  ExternalControlPrefs,
  LocalControlRuntimeStatus,
  LockAfter,
  OpenAppResult,
  OverrideEntry,
  ProxyList,
  SessionInfo,
  SortDirection,
  SortMode,
  SystemFont,
  TrayIconStyle,
  TrayPrefs,
  UiPrefs,
  UpdateFrequency,
  UpdatePrefs,
  UserError,
  UserMessage,
} from './types';
import {
  DEFAULT_DEVICE_PAGE_CONTROLS,
  DEVICE_PAGE_CONTROL_IDS,
  allDevicePageControlsHidden,
  allDevicePageControlsVisible,
  resolveDevicePageControls,
} from './devicePageControls';
import {
  DEFAULT_CONTROLLER_PREFS,
  isControllerDock,
  resolveControllerPrefs,
} from './controllerPrefs';

export const config = writable<AppConfig | null>(null);

// ── 外观偏好（界面语言 / 主题模式 / 主题色 / 界面缩放 / 设备列表密度）──────────
//
// 生效方式：配置一到就应用（模块加载时先应用出厂默认 —— 与 CSS 的
// `prefers-color-scheme` 兜底同一结果，配置读完后换成盘上的取值）。
// 同一份取值只应用一次：设备写命令会整体替换 config，但 ui 段没变，不必重复写样式。
//
// 语言例外：配置尚未到达时**不要**应用 PENDING_UI.language —— 首帧应沿用
// i18n 模块读到的本机快照 / 系统语言，等配置到达后再以 ui.language 为准。
const PENDING_UI: UiPrefs = {
  language: DEFAULT_LANGUAGE,
  theme: DEFAULT_THEME,
  accent: DEFAULT_ACCENT,
  uiScale: DEFAULT_UI_SCALE,
  deviceListDensity: 'detailed',
  devicePageControls: { ...DEFAULT_DEVICE_PAGE_CONTROLS },
  uiFont: null,
  codeFont: null,
};

function uiOf(c: AppConfig | null): UiPrefs {
  return c?.ui ?? PENDING_UI;
}

let appliedUiKey = '';
/**
 * 已应用的字体键；用 `null` 而不是空串作初始值：空列表的键也是空串，
 * 若从空串起步，配置首次到达为「空列表」时不会清掉 `main.ts` 读过的首帧缓存。
 */
let appliedFontsKey: string | null = null;
let appliedLanguageKey = '';
/** 已应用的缩放档位；`applyUiScale` 自身也幂等，这里只是让订阅少一次函数调用。 */
let appliedScaleKey = '';
config.subscribe((c) => {
  const ui = uiOf(c);
  const key = `${ui.theme}|${ui.accent}`;
  if (key !== appliedUiKey) {
    appliedUiKey = key;
    applyAppearance(ui);
  }
  if (!c) return;
  // 界面缩放：配置到达后覆盖首帧缓存的那一份；同档位时 `applyUiScale` 自己会直接返回。
  const scale = isUiScale(ui.uiScale) ? ui.uiScale : DEFAULT_UI_SCALE;
  if (scale !== appliedScaleKey) {
    appliedScaleKey = scale;
    void applyUiScale(scale);
  }
  // 字体：只在配置到达后应用；配置为空时保留 `main.ts` 读过的那份首帧缓存。
  const uiFont = ui.uiFont ?? null;
  const codeFont = ui.codeFont ?? null;
  const fontsKey = `${uiFont ?? ''}\u0000${codeFont ?? ''}`;
  if (fontsKey !== appliedFontsKey) {
    appliedFontsKey = fontsKey;
    applyFontStacks({ uiFont, codeFont });
    writeFontCache({ uiFont, codeFont });
  }
  const language = isLanguagePref(ui.language) ? ui.language : DEFAULT_LANGUAGE;
  if (language === appliedLanguageKey) return;
  appliedLanguageKey = language;
  applyLanguage(language);
});

// 系统深浅色变化：只有当前为「跟随系统」时才会真正重算并重挂 data-theme。
installSystemThemeWatcher(() => uiOf(get(config)));

/** 主题模式（设置页）：改配置 → 订阅立即应用 → 去抖落盘。 */
export function setThemeMode(theme: UiPrefs['theme']): void {
  config.update((c) => (c ? { ...c, ui: { ...uiOf(c), theme } } : c));
  scheduleSave();
}

/**
 * 主题色（设置页）：调用方负责给出合法的小写 `#rrggbb`（预设值或 RGB 归一化结果）。
 * 与其它设置同一条写入路径：改配置 → 订阅立即应用 → 去抖落盘。
 */
export function setAccent(accent: string): void {
  config.update((c) => (c ? { ...c, ui: { ...uiOf(c), accent } } : c));
  scheduleSave();
}

/**
 * 界面缩放（设置页）：四档整体等比缩放，取值见 `scale.ts` 的 `SCALES`。
 * 与其它外观偏好同一条写入路径：改配置 → 订阅立即应用 → 去抖落盘。
 */
export function setUiScale(uiScale: UiPrefs['uiScale']): void {
  config.update((c) => (c ? { ...c, ui: { ...uiOf(c), uiScale } } : c));
  scheduleSave();
}

/**
 * 设备显示模式（设备页工具栏，存储键沿用 `deviceListDensity`）：改配置 → 订阅立即应用 → 去抖落盘。
 *
 * 与其它外观偏好同一条写入路径；不进入 `deviceList` 快照，避免纯视图状态参与
 * 设备域的修订号合并。
 */
export function setDeviceListDensity(deviceListDensity: DeviceListDensity): void {
  config.update((c) =>
    c ? { ...c, ui: { ...uiOf(c), deviceListDensity } } : c,
  );
  scheduleSave();
}

/**
 * 设备页入口显隐（设备页显示设置）：改配置 → 订阅立即生效 → 去抖落盘。
 *
 * 只写 `ui.devicePageControls`；排序方式 / 方向与显示模式值各自另有字段，不在此触碰。
 * 值未变化时不写、不调度保存。
 */
export function setDevicePageControlVisible(
  id: DevicePageControlId,
  visible: boolean,
): void {
  const current = resolveDevicePageControls(uiOf(get(config)).devicePageControls);
  if (current[id] === visible) return;
  config.update((c) =>
    c
      ? {
          ...c,
          ui: {
            ...uiOf(c),
            devicePageControls: { ...current, [id]: visible },
          },
        }
      : c,
  );
  scheduleSave();
}

/** 「全部显示」：把全部显隐键恢复为 `true`；全显时无操作。 */
export function showAllDevicePageControls(): void {
  const current = resolveDevicePageControls(uiOf(get(config)).devicePageControls);
  if (allDevicePageControlsVisible(current)) return;
  config.update((c) =>
    c
      ? {
          ...c,
          ui: {
            ...uiOf(c),
            devicePageControls: { ...DEFAULT_DEVICE_PAGE_CONTROLS },
          },
        }
      : c,
  );
  scheduleSave();
}

/** 「全部隐藏」：把全部显隐键设为 `false`；全隐时无操作；显示设置入口与添加设备不受影响。 */
export function hideAllDevicePageControls(): void {
  const current = resolveDevicePageControls(uiOf(get(config)).devicePageControls);
  if (allDevicePageControlsHidden(current)) return;
  const hidden = { ...DEFAULT_DEVICE_PAGE_CONTROLS };
  for (const id of DEVICE_PAGE_CONTROL_IDS) hidden[id] = false;
  config.update((c) =>
    c ? { ...c, ui: { ...uiOf(c), devicePageControls: hidden } } : c,
  );
  scheduleSave();
}

// ── 悬浮控制器偏好（设置页 / 功能配置弹窗）────────────────────────

function controllerOf(c: AppConfig | null): ControllerPrefs {
  return resolveControllerPrefs(c?.controller);
}

/** 连接后自动显示；只影响之后建立的会话，不加事务地走同一条去抖保存路径。 */
export function setControllerAutoShow(autoShow: boolean): void {
  config.update((c) =>
    c ? { ...c, controller: { ...controllerOf(c), autoShow } } : c,
  );
  scheduleSave();
}

/** 吸附位置：左 / 右 / 下；吸附位置与按钮配置改动会立即作用到已打开控制器。 */
export function setControllerDock(dock: ControllerPrefs['dock']): void {
  if (!isControllerDock(dock)) return;
  config.update((c) =>
    c ? { ...c, controller: { ...controllerOf(c), dock } } : c,
  );
  scheduleSave();
}

/** 按钮配置（顺序 + 显隐）：先按后端同一口径归一化，再写入并去抖落盘。 */
export function applyControllerPrefs(prefs: ControllerPrefs): void {
  const normalized = resolveControllerPrefs(prefs);
  config.update((c) => (c ? { ...c, controller: normalized } : c));
  scheduleSave();
}

/** 控制器按钮目录的测试与组件辅助：返回当前归一化后的偏好。 */
export function currentControllerPrefs(): ControllerPrefs {
  return controllerOf(get(config));
}

/** 重新读取控制器运行期状态（设备卡入口）。 */
export async function refreshControllerRuntime(): Promise<void> {
  try {
    applyControllerRuntime(await getControllerState());
  } catch (e) {
    console.error('读取控制器状态失败', e);
  }
}

/** 设备卡切换：显示 / 隐藏该设备主屏会话的控制器。 */
export async function toggleDeviceController(deviceId: string): Promise<void> {
  applyControllerRuntime(await toggleDeviceControllerCmd(deviceId));
}

/** 界面语言（设置页）：改配置 → 订阅立即应用 → 去抖落盘。 */
export function setUiLanguage(language: UiPrefs['language']): void {
  config.update((c) => (c ? { ...c, ui: { ...uiOf(c), language } } : c));
  scheduleSave();
}

/**
 * 界面字体（设置页）：`null` 表示系统默认。
 * 与其它外观偏好同一条写入路径：改配置 → 订阅立即应用 → 去抖落盘。
 */
export function setUiFont(uiFont: string | null): void {
  config.update((c) => (c ? { ...c, ui: { ...uiOf(c), uiFont } } : c));
  scheduleSave();
}

/** 代码字体（设置页）：`null` 表示系统默认。 */
export function setCodeFont(codeFont: string | null): void {
  config.update((c) => (c ? { ...c, ui: { ...uiOf(c), codeFont } } : c));
  scheduleSave();
}

// ── 托盘偏好（app-tray）────────────────────────────────────
//
// 本次只有 Windows 创建托盘；字段与界面语义保持平台无关，macOS / Linux 后续接入时复用。
// 两项都落在 `config.tray`，复用既有去抖保存；托盘是否可用由后端在运行期给出，
// 前端不读平台名 —— 设置卡片与关闭决策都以这个信号为判据。

const DEFAULT_TRAY: TrayPrefs = { iconStyle: 'color', closeToTray: false };
const DEFAULT_EXTERNAL_CONTROL: ExternalControlPrefs = {
  fuyuEnabled: false,
};

/** 托盘是否真的可用（Windows 且创建成功才为 true）。 */
export const trayReady = writable(false);

function trayOf(c: AppConfig | null): TrayPrefs {
  return c?.tray ?? DEFAULT_TRAY;
}

/** 原生菜单文案随生效语言下发；托盘不可用时后端空操作。 */
async function syncTrayMenuLabels(): Promise<void> {
  try {
    await setTrayMenuLabels(translateNow('tray.menu.show'), translateNow('tray.menu.quit'));
  } catch (e) {
    console.error('同步托盘菜单文案失败', e);
  }
}

resolvedLang.subscribe(() => void syncTrayMenuLabels());

/** 启动时读取托盘能力并同步一次菜单文案。 */
export async function initTray(): Promise<void> {
  try {
    trayReady.set(await getTrayStatus());
  } catch (e) {
    console.error('读取托盘状态失败', e);
  }
  await syncTrayMenuLabels();
}

export const localControlStatus = writable<LocalControlRuntimeStatus>({
  status: 'disabled',
});

export async function initLocalControl(): Promise<void> {
  try {
    await listen<LocalControlRuntimeStatus>(EVENT_LOCAL_CONTROL_STATUS, (e) =>
      localControlStatus.set(e.payload),
    );
    localControlStatus.set(await getLocalControlStatus());
  } catch (e) {
    console.error('初始化本地控制状态失败', e);
  }
}

function externalControlOf(c: AppConfig | null): ExternalControlPrefs {
  return c?.externalControl ?? DEFAULT_EXTERNAL_CONTROL;
}

export function setFuyuEnabled(enabled: boolean): void {
  config.update((c) =>
    c
      ? {
          ...c,
          externalControl: { ...externalControlOf(c), fuyuEnabled: enabled },
        }
      : c,
  );
  scheduleSave();
}

/**
 * 图标样式（设置页）：改配置 → 立即换图 → 去抖落盘。
 *
 * 换图失败时把配置改回原值并落盘，避免界面显示一种、托盘却是另一种。
 * `trayIconSeq` 防止连续点击时先失败的那次把后一次的取值回滚。
 */
let trayIconSeq = 0;
export async function setTrayIconStyle(iconStyle: TrayIconStyle): Promise<void> {
  const current = trayOf(get(config)).iconStyle;
  if (current === iconStyle) return;
  const seq = ++trayIconSeq;
  config.update((c) => (c ? { ...c, tray: { ...trayOf(c), iconStyle } } : c));
  scheduleSave();
  try {
    await setTrayIconStyleCmd(iconStyle);
  } catch (e) {
    if (seq !== trayIconSeq) return;
    config.update((c) =>
      c ? { ...c, tray: { ...trayOf(c), iconStyle: current } } : c,
    );
    scheduleSave();
    console.error('切换托盘图标失败，已恢复原样式', e);
  }
}

/** 关闭窗口时的行为（设置页）：改配置 → 下次关闭生效 → 去抖落盘。 */
export function setCloseToTray(closeToTray: boolean): void {
  config.update((c) =>
    c ? { ...c, tray: { ...trayOf(c), closeToTray } } : c,
  );
  scheduleSave();
}

// ── 访问密码与锁定（add-access-lock）────────────────────────
//
// 锁定只限制本程序界面：投屏会话与本地服务不受影响；密码只以加盐哈希随配置保存。
// 启动首帧锁定用 localStorage 的布尔缓存（不存密码），配置到达后按配置校正。
// 无操作时长按挂钟差值判定，隐藏期间定时器若被节流，回到前台时补判。

const DEFAULT_ACCESS: AccessPrefs = {
  passwordHash: null,
  salt: null,
  lockAfter: DEFAULT_LOCK_AFTER,
};

const LOCK_ON_START_CACHE_KEY = 'freecontrol-access-lock-on-start';

function accessOf(c: AppConfig | null): AccessPrefs {
  return c?.access ?? DEFAULT_ACCESS;
}

function readLockOnStartCache(): boolean {
  try {
    return localStorage.getItem(LOCK_ON_START_CACHE_KEY) === '1';
  } catch {
    return false;
  }
}

function writeLockOnStartCache(lock: boolean): void {
  try {
    if (lock) localStorage.setItem(LOCK_ON_START_CACHE_KEY, '1');
    else localStorage.removeItem(LOCK_ON_START_CACHE_KEY);
  } catch {
    // 存储不可用只是下次启动少一次首帧遮罩，不影响配置里的真实判定。
  }
}

/** 主窗口是否处于锁定态。启动时先按缓存给出初值，配置到达后校正。 */
export const locked = writable<boolean>(readLockOnStartCache());

// 访问锁是前端状态；控制器是独立窗口，必须显式通知后端在锁定时隐藏。
// 首次订阅会立刻同步一次当前值，覆盖「启动即锁定」的情形。
let controllerLockSynced: boolean | null = null;
locked.subscribe((value) => {
  if (value === controllerLockSynced) return;
  controllerLockSynced = value;
  void setControllerLockedCmd(value)
    .then(applyControllerRuntime)
    .catch((e) => console.error('同步控制器锁定状态失败', e));
});

let lastActivity = Date.now();
let idleTimer: ReturnType<typeof setTimeout> | null = null;
let accessLockInitialized = false;

function clearIdleTimer(): void {
  if (idleTimer !== null) {
    clearTimeout(idleTimer);
    idleTimer = null;
  }
}

function armIdleTimer(): void {
  clearIdleTimer();
  if (get(locked)) return;
  const access = accessOf(get(config));
  const threshold = idleThresholdMs(access.lockAfter);
  if (!isAccessEnabled(access) || threshold === null) return;
  const remaining = threshold - (Date.now() - lastActivity);
  if (remaining <= 0) {
    locked.set(true);
    return;
  }
  idleTimer = setTimeout(() => {
    idleTimer = null;
    if (get(locked)) return;
    if (shouldLockOnIdle(accessOf(get(config)), Date.now() - lastActivity)) {
      locked.set(true);
    } else {
      armIdleTimer();
    }
  }, remaining + 20);
}

function markActivity(): void {
  lastActivity = Date.now();
  armIdleTimer();
}

function maybeLockForIdle(): void {
  if (!get(locked) && shouldLockOnIdle(accessOf(get(config)), Date.now() - lastActivity)) {
    locked.set(true);
  }
}

/** 保存密码 / 改时机后刷新启动缓存并重置计时（不改变当前锁定态）。 */
function refreshAccessRuntime(): void {
  writeLockOnStartCache(shouldLockOnStart(accessOf(get(config))));
  lastActivity = Date.now();
  armIdleTimer();
}

/** 保存访问密码：生成盐与哈希后才写入配置并落盘（输入过程中不写）。 */
export async function saveAccessPassword(password: string): Promise<void> {
  const record = await createPasswordRecord(password);
  config.update((c) =>
    c ? { ...c, access: { ...accessOf(c), ...record } } : c,
  );
  refreshAccessRuntime();
  scheduleSave();
}

/** 清除访问密码：立即解除锁定态，并清掉启动锁定缓存。 */
export function clearAccessPassword(): void {
  config.update((c) =>
    c
      ? {
          ...c,
          access: { ...accessOf(c), passwordHash: null, salt: null },
        }
      : c,
  );
  locked.set(false);
  refreshAccessRuntime();
  scheduleSave();
}

/** 锁定时机（设置页）：改配置 → 下次触发按新时机 → 去抖落盘。 */
export function setLockAfter(lockAfter: LockAfter): void {
  config.update((c) =>
    c ? { ...c, access: { ...accessOf(c), lockAfter } } : c,
  );
  refreshAccessRuntime();
  scheduleSave();
}

/** 解锁：密码正确后解除遮罩并重置计时；配置未就绪或未启用时不解锁。 */
export async function unlockWithPassword(password: string): Promise<boolean> {
  const current = get(config);
  if (!current) return false;
  const access = accessOf(current);
  if (!isAccessEnabled(access) || !access.passwordHash || !access.salt) {
    return false;
  }
  const ok = await verifyPassword(password, access.salt, access.passwordHash);
  if (ok) {
    locked.set(false);
    lastActivity = Date.now();
    armIdleTimer();
  }
  return ok;
}

/** 顶栏「立即锁定」：不等待任何时机，立刻锁定并清掉在途计时器。 */
export function lockNow(): void {
  clearIdleTimer();
  locked.set(true);
}

/** 收进托盘前调用：仅「收进托盘后」一档立即置锁。 */
function lockForTrayHide(): void {
  if (shouldLockOnTrayHide(accessOf(get(config)))) locked.set(true);
}

/**
 * 启动后初始化锁定运行时（配置到达时调用一次）：
 * 按配置校正缓存给出的初始锁定态，挂交互监听，并按当前时机布好计时器。
 */
export function initAccessLock(): void {
  const access = accessOf(get(config));
  const bootLocked = shouldLockOnStart(access);
  locked.set(bootLocked);
  writeLockOnStartCache(bootLocked);
  lastActivity = Date.now();
  if (accessLockInitialized) {
    armIdleTimer();
    return;
  }
  accessLockInitialized = true;
  const onActivity = (): void => markActivity();
  document.addEventListener('pointerdown', onActivity, { capture: true, passive: true });
  document.addEventListener('keydown', onActivity, { capture: true, passive: true });
  document.addEventListener('wheel', onActivity, { capture: true, passive: true });
  // 隐藏 / 最小化期间定时器若被节流：回到前台时用挂钟差值补判。
  window.addEventListener('focus', () => maybeLockForIdle());
  document.addEventListener('visibilitychange', () => {
    if (!document.hidden) maybeLockForIdle();
  });
  // 配置变化后重排计时器；这里不改变锁定态，避免保存密码或改时机时当场锁屏。
  config.subscribe(() => armIdleTimer());
  armIdleTimer();
}

// ── 字体候选列表（设置页两个字段共用）────────────────────────
//
// 同一份本机字体列表服务「界面字体」与「代码字体」两个字段；菜单首次打开时读取，
// 后端另有进程缓存，所以第二个字段打开时不会重复扫描。刷新按钮绕过缓存重扫。

export const systemFonts = writable<SystemFont[]>([]);
export const systemFontsLoading = writable(false);
export const systemFontsError = writable<string | null>(null);
export const systemFontsLoaded = writable(false);

let systemFontsInFlight: Promise<void> | null = null;

/** 读取 / 刷新本机字体列表；并发调用复用同一次在途请求。 */
export function loadSystemFonts(refresh = false): Promise<void> {
  if (systemFontsInFlight) return systemFontsInFlight;
  if (!refresh && get(systemFontsLoaded)) return Promise.resolve();

  systemFontsLoading.set(true);
  systemFontsError.set(null);
  const run = listSystemFonts(refresh)
    .then((list) => {
      systemFonts.set(list);
      systemFontsLoaded.set(true);
    })
    .catch((e) => {
      console.error('读取本机字体失败', e);
      systemFontsError.set(e instanceof Error ? e.message : String(e));
    })
    .finally(() => {
      systemFontsLoading.set(false);
      systemFontsInFlight = null;
    });
  systemFontsInFlight = run;
  return run;
}

// ── 更新检查偏好（add-app-self-update）────────────────────────
//
// 开关与频率由设置页写入；上次检查时间由 `runAppUpdateCheck` 在每次检查结束时写入。
// 三者都落在 `config.update`，复用既有去抖保存路径，不另立状态文件。

const DEFAULT_UPDATE: UpdatePrefs = {
  autoCheck: false,
  frequency: 'launch',
  lastCheckedAt: null,
};

function updateOf(c: AppConfig | null): UpdatePrefs {
  return c?.update ?? DEFAULT_UPDATE;
}

export function setAutoUpdate(autoCheck: boolean): void {
  config.update((c) =>
    c ? { ...c, update: { ...updateOf(c), autoCheck } } : c,
  );
  scheduleSave();
}

export function setUpdateFrequency(frequency: UpdateFrequency): void {
  config.update((c) =>
    c ? { ...c, update: { ...updateOf(c), frequency } } : c,
  );
  scheduleSave();
}

/** 本次运行内是否完成过检查：`launch` 频率据此判断这个启动是否已经查过。 */
let checkedAtThisSession: number | null = null;

export function hasCheckedThisSession(): boolean {
  return checkedAtThisSession !== null;
}

/**
 * 上次检查时间（Unix 毫秒）：手动与自动、成功与失败共用这一处。
 *
 * 失败也算一次检查并顺延下一个间隔（用户确认的口径）；失败原因由后端写日志，
 * 这里只更新时间。
 */
export function markUpdateChecked(at = Date.now()): void {
  checkedAtThisSession = at;
  config.update((c) =>
    c ? { ...c, update: { ...updateOf(c), lastCheckedAt: at } } : c,
  );
  scheduleSave();
}

let appUpdateCheckInFlight: Promise<AppUpdateCheck> | null = null;

/**
 * 应用更新的唯一检查入口：手动（关于 / 设置）与自动调度共用。
 *
 * 单飞：在途时直接返回同一个 Promise。无论成功或失败，结束都记录 `lastCheckedAt`
 * 并走去抖保存；失败原因由后端写日志，前端不额外提示。
 */
export function runAppUpdateCheck(): Promise<AppUpdateCheck> {
  if (appUpdateCheckInFlight) return appUpdateCheckInFlight;
  const run = (async () => {
    try {
      return await checkAppUpdate();
    } finally {
      markUpdateChecked();
    }
  })();
  appUpdateCheckInFlight = run;
  // 只为清在途标记；调用方仍拿到 `run` 本身的结果。
  void run
    .finally(() => {
      if (appUpdateCheckInFlight === run) appUpdateCheckInFlight = null;
    })
    .catch(() => {
      /* 失败已由调用方处理；这里避免清理链产生未处理拒绝。 */
    });
  return run;
}

export const devices = writable<Device[]>([]);
/**
 * 设备运行期状态表（design D13）：由后端统一判定后经事件下发，前端只渲染。
 * 设备列表与顶部指示读的是**同一份**数据，不各自计算。
 */
export const deviceStatus = writable<Record<string, DeviceStatus>>({});
/** 状态元信息：是否成功探测过、是否沿用上次结果（tasks 6.3）。 */
export const deviceStatusMeta = writable<{
  probed: boolean;
  stale: boolean;
  error: UserError | null;
}>({ probed: false, stale: false, error: null });

const EMPTY_DEVICE_LIST: DeviceListPrefs = {
  sortMode: 'manual',
  directions: { status: 'asc', name: 'asc', lastConnected: 'desc' },
  manualOrder: [],
  revision: 0,
};

/** 排序方式与手动顺序（后端权威；前端只渲染并提交改动）。 */
export const deviceListPrefs = writable<DeviceListPrefs>(EMPTY_DEVICE_LIST);
/** 当前排序方式。 */
export const sortMode = derived(deviceListPrefs, ($p): SortMode => $p.sortMode);
/** 当前每种自动排序各自记住的方向（箭头显示用）。 */
export const sortDirections = derived(
  deviceListPrefs,
  ($p): DeviceListPrefs['directions'] => $p.directions,
);

/**
 * 显示顺序：按当前排序方式派生，**不写回** `devices`。
 *
 * 原始 `devices` 保持设备登记顺序 —— 批量连接与窗口槽位仍按它走。
 */
export const sortedDevices = derived(
  [devices, deviceStatus, deviceListPrefs, resolvedLang],
  ([$devices, $status, $prefs, $lang]): Device[] =>
    sortDevices($devices, $status, $prefs, $lang),
);

/** 已接收的设备域快照；`null` 表示尚未收到任何带修订号的快照。 */
let deviceSnapshot: DeviceListSnapshot | null = null;
/** 已应用的状态快照序号（运行态防回退）。 */
let statusSequence = -1;

/**
 * 原子接收设备列表 + 排序偏好。返回是否接收（旧修订号会被拒绝）。
 *
 * 这是设备域的**唯一**入口：配置回执、状态事件、主动查询与初始化都走这里，
 * 不能在合并全局配置时另写一份设备数组。
 */
export function applyDeviceListSnapshot(snap: DeviceListSnapshot): boolean {
  const { next, accepted } = reduceDeviceList(deviceSnapshot, snap);
  if (!accepted) return false;
  deviceSnapshot = next;
  devices.set(next.devices);
  deviceListPrefs.set(next.deviceList);
  config.update((c) =>
    c ? { ...c, devices: next.devices, deviceList: next.deviceList } : c,
  );
  // 已被删除的设备不能继续留在选中态（否则命令预览会指向一台不存在的设备）。
  selectedDeviceId.update((id) =>
    id && next.devices.some((d) => d.id === id) ? id : null,
  );
  return true;
}
/**
 * 设备计数的**唯一来源**：只有顶栏的设备概况读它（设备页不再回显同一份计数，
 * 见 app-shell 规格「顶部状态指示」与 device-management 规格「设备列表汇总」），不各自 `filter`。
 *
 * - `total`：已登记设备数；
 * - `online`：在线数，**含已连接**（状态为 `connected` 或 `idle`），离线设备不计入；
 * - `connected`：已连接数，恒不大于 `online`。
 *
 * 尚未探测出状态的设备（状态表里没有该项）不计入任何一项 —— 界面把它们显示为「检测中…」。
 */
export const deviceCounts = derived(
  [devices, deviceStatus],
  ([$devices, $status]): { total: number; online: number; connected: number } => {
    let online = 0;
    let connected = 0;
    for (const d of $devices) {
      const s = $status[d.id];
      if (s === 'connected') {
        connected += 1;
        online += 1;
      } else if (s === 'idle') {
        online += 1;
      }
    }
    return { total: $devices.length, online, connected };
  },
);
/** 当前选中的设备（命令预览的目标，Group 8 使用）。 */
export const selectedDeviceId = writable<string | null>(null);
/**
 * 会话列表（Group 9）：含**已结束**的会话 —— 它们的输出保留下来供排查（tasks 9.4）。
 * 进程与槽位的事实在后端，前端只渲染。
 */
export const sessions = writable<SessionInfo[]>([]);
/** 设置页「会话输出」里当前查看的会话（会话 id）。 */
export const selectedSessionId = writable<string | null>(null);
/**
 * 设备卡「日志」按钮 → 设置页「会话输出」的一次性滚动信号。
 *
 * 设置页消费后复位；用信号而不是从设备页直接查 DOM，避免跨组件查询与「section 刚切到
 * 可见、布局尚未生效」的时序问题。会话输出卡在设置页底部，普通点击「设置」入口不置位。
 */
export const revealSessionOutput = writable(false);
/**
 * 会话相关的一次性提示（批量连接结果、窗口排列降级等）。
 *
 * 存结构化数据而不是成品字符串：切换语言时仍显示的回执会跟着重译。
 */
export type SessionNotice =
  | { kind: 'warning'; warning: UserMessage }
  | { kind: 'connectAll'; result: ConnectResult }
  | { kind: 'disconnectAll'; before: number; after: number }
  | { kind: 'error'; labelKey: MessageKey; error: unknown };

export const sessionNotice = writable<SessionNotice | null>(null);
/**
 * 每台设备的连接附加提示（当前：会话已启动但最近启动时间未保存）。
 *
 * 与 `sessionNotice`（批量/排列降级的整行提示）分开：这条要贴在对应设备卡上。
 * 下次对该设备发起连接时重置。
 */
export const deviceNotices = writable<Record<string, UserError>>({});

/** 悬浮控制器的设备级运行期状态（设备卡入口据此显示可用性与开关态）。 */
export const controllerRuntime = writable<ControllerRuntimeState | null>(null);

/** 应用级轻提示（控制器截图 / 动作反馈等）。 */
export type ToastKind = 'info' | 'error';
export interface ToastItem {
  id: number;
  kind: ToastKind;
  text: string;
}
export const toasts = writable<ToastItem[]>([]);
let toastSeq = 0;
const toastTimers = new Map<number, ReturnType<typeof setTimeout>>();
/** 悬停 / 聚焦暂停后剩余的停留时长（毫秒），以及原始截止时刻。 */
const toastRemaining = new Map<number, number>();
const toastDeadlines = new Map<number, number>();

export function pushToast(
  kind: ToastKind,
  text: string,
  timeoutMs = kind === 'error' ? 6000 : 4000,
): void {
  if (!text) return;
  toastSeq += 1;
  const id = toastSeq;
  toasts.update((list) => [...list, { id, kind, text }]);
  toastDeadlines.set(id, Date.now() + timeoutMs);
  const timer = setTimeout(() => {
    toastTimers.delete(id);
    toastDeadlines.delete(id);
    toastRemaining.delete(id);
    toasts.update((list) => list.filter((item) => item.id !== id));
  }, timeoutMs);
  toastTimers.set(id, timer);
}

/** 悬停或聚焦提示时暂停自动消失。 */
export function pauseToast(id: number): void {
  const timer = toastTimers.get(id);
  if (!timer) return;
  clearTimeout(timer);
  toastTimers.delete(id);
  const deadline = toastDeadlines.get(id);
  if (deadline != null) toastRemaining.set(id, Math.max(0, deadline - Date.now()));
}

/** 离开提示后按剩余时长继续计时。 */
export function resumeToast(id: number): void {
  if (toastTimers.has(id)) return;
  const remaining = toastRemaining.get(id);
  if (remaining == null) return;
  toastDeadlines.set(id, Date.now() + remaining);
  const timer = setTimeout(() => {
    toastTimers.delete(id);
    toastDeadlines.delete(id);
    toastRemaining.delete(id);
    toasts.update((list) => list.filter((item) => item.id !== id));
  }, remaining);
  toastTimers.set(id, timer);
}

export function dismissToast(id: number): void {
  const timer = toastTimers.get(id);
  if (timer) clearTimeout(timer);
  toastTimers.delete(id);
  toastDeadlines.delete(id);
  toastRemaining.delete(id);
  toasts.update((list) => list.filter((item) => item.id !== id));
}

function applyControllerRuntime(state: ControllerRuntimeState): void {
  controllerRuntime.set(state);
}

/** 控制器截图 / 动作的后端提示 → 统一提示层。 */
async function listenControllerNotices(): Promise<void> {
  await listen<unknown>(EVENT_CONTROLLER_NOTICE, (event) => {
    const payload = event.payload;
    const text = messageText(payload as UserMessage | UserError);
    if (!text) return;
    const isError =
      typeof payload === 'object' &&
      payload !== null &&
      (payload as { code?: string }).code?.includes('Failed') === true;
    pushToast(isError ? 'error' : 'info', text);
  });
}

/** 把连接结果里按设备的警告同步到设备卡提示位。 */
function applyConnectWarnings(outcomes: ConnectResult['outcomes']): void {
  const map = { ...get(deviceNotices) };
  for (const o of outcomes) {
    if (o.warning) map[o.deviceId] = o.warning;
    else delete map[o.deviceId];
  }
  deviceNotices.set(map);
}
export const compat = writable<CompatStatus | null>(null);
/** scrcpy 运行环境状态（Group 3）：目录 · 就绪 · 缺失清单。 */
export const envStatus = writable<EnvStatus | null>(null);
/**
 * 运行环境目录。唯一来源是后端下发的 `envStatus.dir`，前端不自行拼路径，
 * 也就不会出现「界面上的路径 ≠ 实际检测的路径」。
 */
export const scrcpyDir = derived(envStatus, ($e): string => $e?.dir ?? '');
/** 首启缺失引导在本会话内是否已被用户关闭（不持久化：环境仍缺失时下次启动会再提示）。 */
export const envGuideDismissed = writable<boolean>(false);
/**
 * 下载通道列表：`direct` 是后端下发的只读首行（GitHub 直连，纯展示、不可点击），`proxies` 是
 * 配置文件里的代理地址（出厂默认 + 用户追加，一律可删）。前端不声明任何地址 —— 增删只看配置。
 */
export const proxies = writable<ProxyList>({ direct: '', proxies: [] });

/**
 * 同步代理列表并回写 config store。
 *
 * 后端增删代理时已直接落盘，这里必须同步更新 `config`，否则随后的去抖保存会用
 * 前端过期的 `channels.proxies` 覆盖掉后端的改动。
 */
function syncProxies(list: ProxyList): void {
  proxies.set(list);
  config.update((c) =>
    c ? { ...c, channels: { ...c.channels, proxies: list.proxies } } : c,
  );
}

export async function loadProxies(): Promise<void> {
  syncProxies(await getProxyList());
}

/**
 * 用后端返回的配置整体替换前端副本（tasks 5.3）。
 *
 * 设备写命令可能连带改动覆盖表（删除设备要清覆盖），所以必须整体替换而不是只更新 `devices`：
 * 否则随后的去抖保存会把前端残留的旧覆盖写回盘上，被删设备的覆盖又「复活」。
 */
function applyConfig(c: AppConfig): void {
  // 设备一侧经唯一入口按修订号接收；迟到的旧设备快照不会覆盖已保存的排序或时间。
  applyDeviceListSnapshot({ devices: c.devices, deviceList: c.deviceList });
  const acceptedDevices = get(devices);
  const acceptedPrefs = get(deviceListPrefs);
  // 去抖窗口内可能已有未落盘的用户改动（默认参数、某台设备的覆盖取值，以及外观 / 日志 /
  // 更新偏好）。设备写命令返回的是后端那份配置，直接整体替换会把这次改动吞掉，故按
  // 「保留本地」处理：
  //   · 默认参数：整体保留本地那份；
  //   · 覆盖表：只保留**新配置里仍然存在**的设备 —— 被删设备的覆盖必须以后端为准
  //     （后端已连带清除），留下就是「复活」；
  //   · ui / logging / update / tray：前端写入的偏好，后端返回的配置尚未包含去抖窗口里的
  //     改动，整体保留本地副本。
  // 其余字段（通道、运行环境目录）一律以后端为准 —— 后端已落盘。
  const local = get(config);
  if (dirty && local) {
    const alive = new Set(acceptedDevices.map((d) => d.id));
    const overrides: Record<string, OverrideEntry> = { ...c.overrides };
    for (const [id, entry] of Object.entries(local.overrides ?? {})) {
      if (alive.has(id)) overrides[id] = entry;
    }
    config.set({
      ...c,
      devices: acceptedDevices,
      deviceList: acceptedPrefs,
      defaults: local.defaults,
      overrides,
      // 应用参数同为前端拥有的第三层取值，去抖窗口内保留本地副本。
      appParams: local.appParams,
      // 前端拥有的迁移标记同样保留本地：与 defaults 一样，后端返回的快照可能落后于去抖窗口。
      migrations: local.migrations,
      ui: local.ui,
      logging: local.logging,
      update: local.update,
      tray: local.tray,
      // 控制器偏好同属前端写入，去抖窗口内保留本地副本。
      controller: resolveControllerPrefs(local.controller),
    });
  } else {
    config.set({
      ...c,
      devices: acceptedDevices,
      deviceList: acceptedPrefs,
      controller: resolveControllerPrefs(c.controller),
    });
  }
}

/**
 * 应用一份设备状态快照（tasks 6.3）：状态、元信息与设备列表一起更新。
 *
 * 设备一侧按修订号接收；运行态另按 `statusSequence` 门控 —— 即使设备元数据没有变化，
 * 一份更旧的主动查询结果也不能把「已连接」回退成「在线」。
 */
export function applyDeviceStatus(payload: DeviceStatusPayload): void {
  applyDeviceListSnapshot({
    devices: payload.devices,
    deviceList: payload.deviceList,
  });
  if (!acceptStatusSequence(statusSequence, payload.statusSequence)) return;
  statusSequence = payload.statusSequence;
  deviceStatus.set(payload.statuses);
  deviceStatusMeta.set({
    probed: payload.probed,
    stale: payload.stale,
    error: payload.error,
  });
}

/**
 * 主动取一次设备状态快照。
 *
 * 事件是主通道，但无线配对 / 发现完成后界面要立刻反映新设备与新端口 —— 不能干等事件：
 * 事件只在**变化时**推送，且与命令返回的先后顺序不确定。
 */
export async function refreshDeviceStatus(): Promise<void> {
  applyDeviceStatus(await getDeviceStatus());
}

/** 新增设备（tasks 5.3 / 6.1）：id 由后端分配，故新设备要从更新后的列表里认。 */
export async function addDevice(device: Device): Promise<Device | null> {
  const before = new Set(get(devices).map((d) => d.id));
  const c = await addDeviceCmd(device);
  applyConfig(c);
  const created = c.devices.find((d) => !before.has(d.id)) ?? null;
  if (created) selectedDeviceId.set(created.id);
  return created;
}

/** 重命名（tasks 6.2）：只改别名，不重发整份设备对象（避免覆盖并发更新的连接标识）。 */
export async function renameDevice(id: string, alias: string): Promise<void> {
  applyConfig(await renameDeviceCmd(id, alias));
}

/** 手动修改无线设备的连接端口（写回连接标识，不自动建链）。 */
export async function setWifiPort(id: string, port: number): Promise<void> {
  applyConfig(await setWifiPortCmd(id, port));
}

/** 切换排序方式（不触碰手动顺序）。 */
export async function setSortMode(mode: SortMode): Promise<void> {
  applyDeviceListSnapshot(await setDeviceSortMode(mode));
}

/** 设置某种自动排序的升降序；后端拒绝手动模式与非法取值。 */
export async function setSortDirection(
  mode: SortMode,
  direction: SortDirection,
): Promise<void> {
  applyDeviceListSnapshot(await setDeviceSortDirection(mode, direction));
}

/** 有效拖放 / 键盘确认后提交完整排列，并切到手动模式。 */
export async function reorderDevices(orderedIds: string[]): Promise<void> {
  applyDeviceListSnapshot(await reorderDevicesCmd(orderedIds));
}

/** 删除设备（tasks 6.5）：别名映射、参数覆盖与覆盖开关由后端一并清除。 */
export async function deleteDevice(id: string): Promise<void> {
  applyConfig(await deleteDeviceCmd(id));
  selectedDeviceId.update((sel) => (sel === id ? null : sel));
  forgetDeviceApps(id);
  deviceNotices.update((map) => {
    if (!(id in map)) return map;
    const next = { ...map };
    delete next[id];
    return next;
  });
}

/** 追加代理地址；格式非法或重复时由后端拒绝，异常信息直接用于提示用户。 */
export async function addProxy(url: string): Promise<void> {
  syncProxies(await addProxyAddress(url));
}

/** 删除代理地址（列表内一律可删，含出厂默认的两条）。 */
export async function removeProxy(url: string): Promise<void> {
  syncProxies(await removeProxyAddress(url));
}

// ── 会话控制（Group 9 / tasks 9.1–9.4）──────────────────────────
//
// 分工：**参数在前端拼装**（8 组字段模型归前端所有，见 `params.ts` / `command.ts`），
// 后端只补 `-s <连接标识>` 与自动排列的 `--window-x` / `--window-y`（design D6）。
// 每台设备用**它自己的**生效参数，而不是当前选中设备的 —— 批量连接时每台设备的命令
// 必须各自成立（覆盖优先、非法值不参与拼装，与命令预览完全同源）。

/** 会话列表落地（事件与主动取快照共用）。 */
function applySessions(list: SessionInfo[]): void {
  sessions.set(list);
  // 选中的会话不存在了（记录被裁剪 / 设备被删除）就清空选择，避免日志面板指向不存在的会话。
  selectedSessionId.update((id) => (id && list.some((s) => s.id === id) ? id : null));
}

/** 取一次会话列表（启动时用：事件只在变化时推，首推可能早于前端注册监听）。 */
export async function loadSessions(): Promise<void> {
  applySessions(await listSessions());
}

/**
 * 某台设备的生效参数：`enabled ? merge(默认参数, 覆盖取值) : 默认参数`（design D5）。
 *
 * 与 `effectiveParams` 同源同规则，只是把「哪台设备」作为显式参数 —— 连接时用的是
 * 该设备自己的参数，与当前选中哪台无关。
 */
function mergeForDevice(c: AppConfig | null, d: Defaults, deviceId: string | null): Defaults {
  const entry = deviceId ? c?.overrides?.[deviceId] : undefined;
  return mergeParams(
    d as unknown as Record<string, unknown>,
    isOverrideEnabled(entry) ? (entry?.values as Record<string, unknown>) : null,
  );
}

/** 任意设备的生效参数。 */
export function paramsForDevice(deviceId: string): Defaults {
  return mergeForDevice(get(config), get(defaults), deviceId);
}

/** 覆盖取值里的字段地址（`group.key`）：只有用户真正改过的键才在 `values` 里。 */
export function overrideFieldKeys(values: Record<string, unknown> | null | undefined): string[] {
  const out: string[] = [];
  for (const [group, fields] of Object.entries(values ?? {})) {
    if (!fields || typeof fields !== 'object' || Array.isArray(fields)) continue;
    for (const key of Object.keys(fields as Record<string, unknown>)) out.push(`${group}.${key}`);
  }
  return out;
}

/** 某台设备的覆盖键集合；覆盖停用或没有取值时为空集。 */
function overrideKeysOf(entry: OverrideEntry | undefined): ReadonlySet<string> {
  return new Set(isOverrideEnabled(entry) ? overrideFieldKeys(entry?.values) : []);
}

// ── 应用级参数（第三层作用域，design D1/D2）──────────────────────────
//
// 数据模型：`appParams[package] = { values }`，按包名全局保存、跨设备复用；
// 合并规则为「应用参数 > 设备参数 > 全局参数」。

/** 应用参数表（包名 → { values }）。 */
export const appParams = derived(
  config,
  ($c): Record<string, AppParamEntry> => $c?.appParams ?? {},
);

/** 某应用的应用参数取值；未启用或未设置时为空对象。 */
export function appParamsFor(packageName: string): Record<string, unknown> {
  const entry = get(config)?.appParams?.[packageName];
  if (entry?.enabled !== true) return {};
  return (entry.values as Record<string, unknown>) ?? {};
}

/** 应用参数是否启用（缺省 / 无条目均为未启用）。 */
export function isAppParamsEnabled(entry: AppParamEntry | undefined): boolean {
  return entry?.enabled === true;
}

/** 应用参数是否启用（缺省 / 无条目均为未启用）；应用列表参数按钮圆点据此显示。 */
export function isAppParamsActive(entry: AppParamEntry | undefined): boolean {
  return isAppParamsEnabled(entry);
}

/** 写入某应用参数的一项；写入后去抖落盘。 */
export function setAppParamValue(
  packageName: string,
  group: string,
  key: string,
  value: unknown,
): void {
  config.update((c) => {
    if (!c) return c;
    const prev = c.appParams?.[packageName];
    const values = {
      ...((prev?.values as Record<string, Record<string, unknown>>) ?? {}),
    };
    values[group] = { ...(values[group] ?? {}), [key]: value };
    return {
      ...c,
      appParams: {
        ...c.appParams,
        [packageName]: { enabled: prev?.enabled === true, values },
      },
    };
  });
  scheduleSave();
}

/** 整体写入某应用参数；保留原有启用状态。 */
export function setAppParams(packageName: string, values: Record<string, unknown>): void {
  config.update((c) => {
    if (!c) return c;
    const enabled = c.appParams?.[packageName]?.enabled === true;
    const next = { ...c.appParams };
    if (Object.keys(values).length === 0 && !enabled) delete next[packageName];
    else next[packageName] = { enabled, values };
    return { ...c, appParams: next };
  });
  scheduleSave();
}

/** 启用 / 停用某应用参数；停用不清值，条目仍然保留。 */
export function setAppParamsEnabled(packageName: string, enabled: boolean): void {
  config.update((c) => {
    if (!c) return c;
    const prev = c.appParams?.[packageName];
    const values = (prev?.values as Record<string, unknown>) ?? {};
    const next = { ...c.appParams };
    if (!enabled && Object.keys(values).length === 0) delete next[packageName];
    else next[packageName] = { enabled, values };
    return { ...c, appParams: next };
  });
  scheduleSave();
}

/** 清空某应用的全部参数（恢复默认）。 */
export function resetAppParams(packageName: string): void {
  config.update((c) => {
    if (!c?.appParams || !(packageName in c.appParams)) return c;
    const next = { ...c.appParams };
    delete next[packageName];
    return { ...c, appParams: next };
  });
  scheduleSave();
}

/** 某设备 + 某应用的生效参数：设备生效参数再叠应用参数（应用可蕴含虚拟显示器）。 */
export function paramsForApp(deviceId: string, packageName: string): Defaults {
  return mergeParamsForApp(paramsForDevice(deviceId), appParamsFor(packageName));
}

/** 该设备打开某应用时要下发的参数：受保护键 = 设备覆盖键 ∪ 应用覆盖键 ∪ 归一键。 */
function argsForApp(deviceId: string, packageName: string): string[] {
  const c = get(config);
  const appValues = appParamsFor(packageName);
  const keys = new Set<string>([
    ...overrideKeysOf(c?.overrides?.[deviceId]),
    ...overrideFieldKeys(appValues),
  ]);
  const params = paramsForApp(deviceId, packageName);
  // 应用列表只有一个「打开」，始终以虚拟显示器启动（design D7 / D8）：
  // 显示源归一把 Flex 之外的显示模式改为普通虚拟显示器，视频源归为显示源并关闭无窗口。
  // 被改写的 ref 计入受保护集合，确保 `--display-id`、`--video-source=camera`
  // 与 `--no-window` 不再下发；取值仍保留在配置里。
  for (const key of normalizeAppOpenSource(params)) keys.add(key);
  const errors = validateParams(params as unknown as Record<string, Record<string, unknown>>);
  return buildArgs(params, errors, keys);
}

/** 任意设备生效参数上的字段错误（拼装时据此剔除非法值，tasks 7.3）。 */
export function errorsForDevice(deviceId: string): ParamErrors {
  return validateParams(paramsForDevice(deviceId) as unknown as Record<string, Record<string, unknown>>);
}

/** 该设备本次要下发的参数（与命令预览同一条拼装路径）。 */
function argsForDevice(deviceId: string): string[] {
  const entry = get(config)?.overrides?.[deviceId];
  return buildArgs(
    paramsForDevice(deviceId),
    errorsForDevice(deviceId),
    overrideKeysOf(entry),
  );
}

/** 连接一台设备（tasks 9.1）；失败原因由调用方展示（不吞错）。 */
export async function connectDevice(deviceId: string): Promise<ConnectResult> {
  const request: ConnectRequest = { deviceId, args: argsForDevice(deviceId) };
  const res = await connectDeviceCmd(request);
  applySessions(res.sessions);
  applyConnectWarnings(res.outcomes);
  sessionNotice.set(res.warning ? { kind: 'warning', warning: res.warning } : null);
  return res;
}

/**
 * 一台设备在当前状态下是否可发起连接（设备卡上的「连接」入口据此判定）。
 *
 * 在线且未连接的设备直接连；**离线的无线设备**也可以连 —— 它的连接流程会先建立链路
 * （见 specs `device-management` 的「无线设备的链路建立」）；离线的 USB 设备不行，
 * 它的在线与否由物理接入决定，应用不对它做连接尝试。
 *
 * 「全部连接」不用这一判定：它只作用于在线且未连接的设备（见 [`connectAll`]）。
 */
export function canConnect(d: Device, status: DeviceStatusView | undefined): boolean {
  if (!d.connectionId) return false;
  return status === 'idle' || (status === 'offline' && d.kind === 'wifi');
}

/**
 * 连接入口被禁用时的原因文案；可连接时返回空串。
 *
 * 设备卡片上的「连接」与命令条上的连接按钮共用这一份 —— 两个入口不再各写一份措辞。
 * 判定以 [`canConnect`] 为准，其后按状态给原因，顺序与设备页原有 tooltip 一致
 * （connected → unknown → 连接标识待检测 → 离线 USB），保证两处逐字相同。
 */
export function connectBlockedReason(
  d: Device,
  status: DeviceStatusView | undefined,
): MessageKey | '' {
  if (canConnect(d, status)) return '';
  if (status === 'connected') return 'device.connectBlocked.connected';
  if (status === 'unknown' || status === undefined) return 'device.connectBlocked.checking';
  if (!d.connectionId) return 'device.connectBlocked.noId';
  if (status === 'offline') return 'device.connectBlocked.offline';
  return '';
}

/**
 * 全部连接（tasks 9.2）：只把**在线且未连接**的设备（状态值 `idle`，即界面上的「在线」）
 * 提交上去 —— 离线设备不提交，后端还会再拦一次（「离线设备不被尝试连接」这条不依赖前端筛选是否可靠）。
 */
export async function connectAll(): Promise<ConnectResult> {
  const statuses = get(deviceStatus);
  const requests: ConnectRequest[] = get(devices)
    .filter((d) => statuses[d.id] === 'idle' && !!d.connectionId)
    .map((d) => ({ deviceId: d.id, args: argsForDevice(d.id) }));
  if (requests.length === 0) {
    const notice: UserMessage = { code: 'session.noConnectableDevices' };
    sessionNotice.set({ kind: 'warning', warning: notice });
    return { outcomes: [], sessions: get(sessions), degraded: false, warning: notice };
  }
  const res = await connectAllCmd(requests);
  applySessions(res.sessions);
  applyConnectWarnings(res.outcomes);
  sessionNotice.set(res.warning ? { kind: 'warning', warning: res.warning } : null);
  return res;
}

/** 断开一台设备（tasks 9.1）：会话结束、槽位释放，设备回到在线（未连接）。 */
export async function disconnectDevice(deviceId: string): Promise<void> {
  applySessions(await disconnectDeviceCmd(deviceId));
}

/** 结束单条会话（设置页按窗口结束）。 */
export async function disconnectSession(sessionId: string): Promise<void> {
  applySessions(await disconnectSessionCmd(sessionId));
}

/** 全部断开（tasks 9.2）；返回结束后的会话列表。 */
export async function disconnectAll(): Promise<SessionInfo[]> {
  const list = await disconnectAllCmd();
  applySessions(list);
  return list;
}

// ── 应用列表与打开（app-list-launch）────────────────────────

export type { AppSortMode } from './appListCache';

/** 应用清单缓存：内存为事实来源，读取成功的清单同时写入界面本地存储（跨重启保留）。 */
export const appLists = writable<Record<string, AppEntry[]>>({});
export const appListLoading = writable<Record<string, boolean>>({});
export const appListErrors = writable<Record<string, unknown>>({});
const sortPreference = readAppSortPreference();
/** 排序是展示偏好，跨应用重启保持（界面本地存储）。按名称 / 按包名各自记方向。 */
export const appSortMode = writable<AppSortMode>(sortPreference?.mode ?? 'default');
export const appSortDirections = writable<AppSortDirections>(
  sortPreference?.directions ?? { ...DEFAULT_APP_SORT_DIRECTIONS },
);

/** 固定与打开记录：按设备存放在界面本地存储，启动时读一次。 */
export const appPins = writable<AppPins>(readAppPins());
export const appUsage = writable<AppUsage>(readAppUsage());

/** 切换某个应用的固定状态：先更新内存，再回写本地；写入失败保持本次运行内有效。 */
export function setAppFixed(deviceId: string, pkg: string, fixed: boolean): void {
  const next = withPin(get(appPins), deviceId, pkg, fixed);
  appPins.set(next);
  writeAppPins(next);
}

/** 一次成功打开：累加该设备该应用的次数并写入最近打开时间。 */
export function recordAppLaunch(deviceId: string, pkg: string, now = Date.now()): void {
  const next = withAppLaunch(get(appUsage), deviceId, pkg, now);
  appUsage.set(next);
  writeAppUsage(next);
}

/** 切换排序的唯一入口：同时更新 store 与本地缓存。 */
export function setAppSort(mode: AppSortMode, directions: AppSortDirections): void {
  appSortMode.set(mode);
  appSortDirections.set(directions);
  writeAppSortPreference(mode, directions);
}

const appInFlight = new Map<string, Promise<AppEntry[]>>();

/** 读取应用清单；内存或本地缓存命中且未要求刷新时直接返回。同一设备的在途读取会复用。 */
export async function loadDeviceApps(deviceId: string, refresh = false): Promise<AppEntry[]> {
  const cached = get(appLists)[deviceId];
  if (!refresh && cached) return cached;
  const running = appInFlight.get(deviceId);
  if (running) return running;

  if (!refresh) {
    const persisted = readCachedApps(deviceId);
    if (persisted) {
      appLists.update((m) => ({ ...m, [deviceId]: persisted }));
      return persisted;
    }
  }

  appListLoading.update((m) => ({ ...m, [deviceId]: true }));
  appListErrors.update((m) => {
    const next = { ...m };
    delete next[deviceId];
    return next;
  });
  const task = listDeviceApps(deviceId)
    .then((list) => {
      appLists.update((m) => ({ ...m, [deviceId]: list }));
      writeCachedApps(deviceId, list);
      return list;
    })
    .catch((e) => {
      // 刷新失败保留上一次成功清单；首次失败由弹窗显示错误。
      appListErrors.update((m) => ({ ...m, [deviceId]: e }));
      throw e;
    })
    .finally(() => {
      appInFlight.delete(deviceId);
      appListLoading.update((m) => ({ ...m, [deviceId]: false }));
    });
  appInFlight.set(deviceId, task);
  return task;
}

/** 设备删除时丢弃其内存与本地缓存（清单、固定与打开记录）。 */
export function forgetDeviceApps(deviceId: string): void {
  appLists.update((m) => {
    const next = { ...m };
    delete next[deviceId];
    return next;
  });
  removeCachedApps(deviceId);
  const pins = withoutDevicePins(get(appPins), deviceId);
  appPins.set(pins);
  writeAppPins(pins);
  const usage = withoutDeviceUsage(get(appUsage), deviceId);
  appUsage.set(usage);
  writeAppUsage(usage);
}

/**
 * 打开应用：`main` 用设备 / 全局参数在主屏会话中打开（已有主屏会话时仅设备侧启动）；
 * `virtual` 始终按「应用参数 > 设备参数 > 全局参数」以虚拟显示器启动。
 * 后端只注入一次性 `--start-app`，不写回配置，也不向已有会话注入。
 */
export async function openDeviceApp(
  deviceId: string,
  packageName: string,
  mode: AppOpenMode,
): Promise<OpenAppResult> {
  const res = await openAppCmd({
    deviceId,
    packageName,
    mode,
    args: mode === 'virtual' ? argsForApp(deviceId, packageName) : argsForDevice(deviceId),
  });
  // 打开成功才记账；失败在 openAppCmd 抛出，走到这里的都已启动。
  recordAppLaunch(deviceId, packageName);
  applySessions(res.sessions);
  if (res.warning) {
    deviceNotices.update((m) => ({ ...m, [deviceId]: res.warning! }));
  }
  return res;
}

/**
 * 把主窗口显示到前台（app-shell 规格「最后一个设备离开已连接状态后主窗口回到前台」）。
 *
 * **窗口调用全在 Rust 侧**（`main.rs` 的 `bring_main_window_to_front`）：先把窗口显示出来、
 * 从最小化恢复、再取前台；取不到焦点时（Windows 前台锁会静默拒绝，前端连失败都判不出来）
 * 由后端改用 **topmost 翻转** 把窗口抬到其它窗口之前。这样前端不需要任何窗口权限声明，
 * 而且前台化结果会写进日志文件 —— release 产物的 `console` 里看不到任何东西，日志是唯一的复核出口。
 *
 * 失败只向上抛一次：由 `watchLastDisconnect` 的 catch 兜住 —— 规格要求
 * 「前台化失败 MUST NOT 报错、MUST NOT 影响结束会话的结果」。
 */
async function bringMainWindowToFront(): Promise<void> {
  await bringMainWindowToFrontCmd();
}

/**
 * 监视「最后一个设备离开已连接状态」，据此把主窗口带回前台（app-shell 规格）。
 *
 * **为什么订阅状态而不是在各条界面路径上埋点**：会话可能因为用户点「断开」、在设置页结束、
 * **直接关掉投屏窗口（scrcpy 自行退出）**、异常退出、设备掉线、删除设备而结束 —— 埋点只能覆盖
 * 走前端动作的那几条，而「关掉投屏窗口」恰恰是最常见的用法。`deviceCounts` 是设备计数的
 * **唯一来源**（与顶栏设备概况、设备列表同源），它的跃迁正是规格要的「前后对比」。
 *
 * 两处必须守住：
 * - **基线**：以订阅那一刻的计数为基线（`last`），因此「启动时本来就是 0」不会被当成一次跃迁；
 * - **退出中不触发**：应用退出会结束全部会话、已连接数同样归零，但那一刻用户要的是退出
 *   （`quitting` 是真退出分支已经开始的标志，见 `quitApplication`）。
 *
 * 用户主动收进托盘时这里照常调用；Rust 侧按 `USER_HIDDEN` 拒绝显示并写日志 ——
 * 判据只有一处，前端不必再维护一份隐藏状态。
 *
 * 前台化失败只落控制台：真正的复核出口是 Rust 侧写进日志的那一行。
 */
export function watchLastDisconnect(): void {
  let last = get(deviceCounts).connected;
  deviceCounts.subscribe((counts) => {
    const now = counts.connected;
    if (last > 0 && now === 0 && !quitting) {
      void bringMainWindowToFront().catch((e) => console.error('把主窗口带回前台失败', e));
    }
    last = now;
  });
}

/** 某个会话的输出（tasks 9.4）。 */
export function sessionLog(sessionId: string): Promise<string> {
  return getSessionLog(sessionId);
}

/**
 * 清空某个会话已保留的输出（设置页「会话输出」的「清空」）。
 *
 * 清的是后端那份缓冲而不是前端视图 —— 只清视图的话，2 秒一轮的自动刷新会把旧行原样带回来。
 * 会话记录本身（运行状态、退出码、实际命令）不受影响，其它会话的输出也不受牵连。
 */
export function clearSessionLog(sessionId: string): Promise<void> {
  return clearSessionLogCmd(sessionId);
}

/**
 * 当前页面 key。
 *
 * 注意**入口数与页键数不是同一个数**：侧边栏有 11 个入口（末尾是「关于」），而页键只有 10 个 ——
 * 「关于」不是页面，点它只开弹窗、不切页（见 app-shell 规格「统一导航入口」）。
 */
export const page = writable<string>('devices');
/** 侧边栏是否收起。初始值取本地界面状态记忆（不写入 config.json），首帧即为上次状态。 */
export const collapsed = writable<boolean>(readSidebarCollapsed());

// ── 自绘标题栏（app-shell 规格「自定义标题栏」）──

/**
 * 主窗口是否带**系统装饰**（系统标题栏）。
 *
 * 判据取窗口的**事实**（`isDecorated()`），前端不另写一份平台清单：Windows 上后端在 `setup`
 * 里把装饰关掉（`main.rs::disable_system_decorations`），这里读到的就是 `false`；Linux 保持系统
 * 标题栏，读到 `true`。「要不要画那条自绘标题栏」与「系统画不画标题栏」因此是同一个事实的两面。
 *
 * 默认取 `true`（＝有系统装饰 → 不画自绘控件）：查询失败时停在与改动前一致的观感上，不会凭空
 * 多出三枚控件 —— 那种情况下窗口仍可用任务栏与 `Alt+F4` 关闭。
 */
export const windowDecorated = writable(true);

/** 主窗口当前是否最大化。最大化控件的图形（最大化 ↔ 向下还原）与它同源。 */
export const windowMaximized = writable(false);

/**
 * 初始化标题栏所需的窗口状态（挂载时调用一次）。
 *
 * 最大化状态**订阅窗口尺寸变化**，而不是只在本控件被点击时翻转：双击标题栏、系统快捷键、拖到
 * 屏幕边缘同样会改变最大化状态，只按点击历史推断会让图标与窗口对不上。最大化 / 还原必然伴随
 * 客户区尺寸变化，事件频率也低，不必节流。
 */
export async function initWindowChrome(): Promise<void> {
  const win = getCurrentWindow();
  try {
    windowDecorated.set(await win.isDecorated());
  } catch (e) {
    console.error('读取窗口装饰状态失败，将不呈现自绘标题栏', e);
  }
  const syncMaximized = async (): Promise<void> => {
    try {
      windowMaximized.set(await win.isMaximized());
    } catch (e) {
      console.error('读取窗口最大化状态失败', e);
    }
  };
  await syncMaximized();
  try {
    await win.onResized(() => void syncMaximized());
  } catch (e) {
    console.error('订阅窗口尺寸变化失败，最大化状态将不再自动同步', e);
  }
}

/** 最小化主窗口（自绘标题栏的最小化键）。 */
export async function minimizeWindow(): Promise<void> {
  try {
    await getCurrentWindow().minimize();
  } catch (e) {
    console.error('最小化窗口失败', e);
  }
}

/** 在最大化与向下还原之间切换（自绘标题栏的最大化键）。 */
export async function toggleWindowMaximize(): Promise<void> {
  try {
    await getCurrentWindow().toggleMaximize();
  } catch (e) {
    console.error('切换窗口最大化失败', e);
  }
}

/**
 * 关闭主窗口（自绘标题栏的关闭键）。
 *
 * 走的就是系统关闭按钮那条路：`close()` 触发 `close-requested`，由 `registerFlushOnClose`
 * 拦下、先落盘，再按 `tray.closeToTray` 收进托盘或 `destroy()` 退出。
 * **不引入第二套退出逻辑，也不加二次确认**。
 */
export async function closeWindow(): Promise<void> {
  try {
    await getCurrentWindow().close();
  } catch (e) {
    console.error('关闭窗口失败', e);
  }
}

// ── 「关于」弹窗（about-page / tasks 5.2）──

/**
 * 「关于」弹窗是否打开。
 *
 * 放在 store 而不是弹窗组件内部：它的两个入口分处不同组件（侧边栏末位的「关于」与顶部的品牌行），
 * 需要一份共享开关；弹窗本身挂在应用级，与 `EnvGuide` / `UnverifiedConfirm` 同处。
 */
export const aboutOpen = writable<boolean>(false);

/** 应用更新下载 / 应用进行中；自动调度据此跳过本轮。 */
export const appUpdateBusy = writable<boolean>(false);

/** 更新视图的打开意图：手动检查或自动检查结果。 */
export type UpdateOpenIntent =
  | { mode: 'check' }
  | { mode: 'result'; result: AppUpdateCheck };

export const updateOpenIntent = writable<UpdateOpenIntent | null>(null);

/** 打开关于视图（清掉可能残留的更新意图）。 */
export function openAboutDialog(): void {
  updateOpenIntent.set(null);
  aboutOpen.set(true);
}

/** 打开更新视图：默认手动检查；自动结果用 `{ mode: 'result', result }`。 */
export function openUpdateDialog(
  intent: UpdateOpenIntent = { mode: 'check' },
): void {
  updateOpenIntent.set(intent);
  aboutOpen.set(true);
}

/**
 * 应用自身版本（「关于」弹窗的版本行之一）。
 *
 * 唯一来源是构建期定义并打包进程序的版本（Tauri 的 `getVersion()`，即 `tauri.conf.json` 的
 * `version`）—— 界面里 MUST NOT 再写版本字面量。`null` 表示尚未取到，弹窗那一行显示占位。
 */
export const appVersion = writable<string | null>(null);

/**
 * 生效的默认参数（8 组）：以内置默认值打底，再盖上盘上的那份。
 *
 * 打底而不是「盘上有就整份用它」，是为了让字段模型新增的键（以及被手工删掉的键）
 * 也有值 —— 否则拼装时会取到 `undefined`，表现为某个 flag 莫名其妙地漏发或误发。
 */
export const defaults = derived(config, ($c): Defaults =>
  mergeParams(
    BUILTIN_DEFAULTS as unknown as Record<string, unknown>,
    ($c?.defaults ?? {}) as Record<string, unknown>,
  ),
);

/** 默认参数的字段错误（8 组），供参数页就地提示（tasks 7.3）。 */
export const defaultsErrors = derived(defaults, ($d): ParamErrors =>
  validateParams($d as unknown as Record<string, Record<string, unknown>>),
);

// ── 设备级参数覆盖（tasks 7.4–7.8 / design D5）──────────────────────────
//
// 数据模型：`overrides[deviceId] = { enabled, values }`，`values` 形如
// `{ video: { maxFps: 30 } }`。`enabled=false` 时取值**原样保留**但不参与合并。

/** 覆盖表（deviceId → { enabled, values }）。 */
export const overrides = derived(
  config,
  ($c): Record<string, OverrideEntry> => $c?.overrides ?? {},
);

/**
 * 设备参数取值里的项数（组内按键计），用于参数面板标题的「设备参数已停用（取值已保留）」判定。
 *
 * 该判据取「有取值」而非「有条目」：拨开开关后又关掉、一条值都没填的设备，不该在标题里
 * 报出一个空的禁用提示（用户看不到任何"已保留的取值"）。设备列表那枚标识已不再显示项数
 * （见 `isOverrideActive`）。
 */
export function countOverrideKeys(values: Record<string, unknown> | null | undefined): number {
  if (!values) return 0;
  let n = 0;
  for (const group of Object.values(values)) {
    if (group && typeof group === 'object' && !Array.isArray(group)) {
      n += Object.keys(group as Record<string, unknown>).length;
    }
  }
  return n;
}

/** 覆盖是否启用：只有显式 false 才算禁用（缺字段 / 新建条目均为启用）。 */
export function isOverrideEnabled(entry: OverrideEntry | undefined): boolean {
  return entry?.enabled !== false;
}

/**
 * 设备参数是否**已生效** —— 即设备列表那枚「已启用设备参数」标识的判据：
 * **至少有一项覆盖取值**，且**开关为启用**，两条缺一不可。
 *
 * MUST NOT 只调 `isOverrideEnabled`：它对 `undefined` 返回 true（缺字段即启用），而
 * `setOverrideEnabled` 拨一下开关就会写出 `{ enabled: true, values: {} }` —— 只调它会把
 * 这些"一条取值都没填"的设备也挂上标识。
 */
export function isOverrideActive(entry: OverrideEntry | undefined): boolean {
  return (
    isOverrideEnabled(entry) && countOverrideKeys(entry?.values as Record<string, unknown>) > 0
  );
}

/**
 * 写入设备覆盖的一项取值（tasks 7.8）。
 *
 * 新建条目时开关默认启用；写入后去抖落盘 —— 覆盖值与开关状态一并持久化（tasks 7.4）。
 */
export function setOverrideValue(
  deviceId: string,
  group: string,
  key: string,
  value: unknown,
): void {
  config.update((c) => {
    if (!c) return c;
    const prev = c.overrides?.[deviceId];
    const values = {
      ...((prev?.values as Record<string, Record<string, unknown>>) ?? {}),
    };
    values[group] = { ...(values[group] ?? {}), [key]: value };
    return {
      ...c,
      overrides: { ...c.overrides, [deviceId]: { enabled: isOverrideEnabled(prev), values } },
    };
  });
  scheduleSave();
}

/**
 * 覆盖启停开关（tasks 7.5 / 7.6）：禁用**不清值** —— 取值继续留在配置里，
 * 只是不再参与命令拼装；重新启用后立即恢复参与，设备列表的「已启用设备参数」标识同步恢复。
 */
export function setOverrideEnabled(deviceId: string, enabled: boolean): void {
  config.update((c) => {
    if (!c) return c;
    const prev = c.overrides?.[deviceId];
    return {
      ...c,
      overrides: {
        ...c.overrides,
        [deviceId]: { enabled, values: (prev?.values as Record<string, unknown>) ?? {} },
      },
    };
  });
  scheduleSave();
}

/** 各设备覆盖取值的字段错误（只校验覆盖中真正出现的键）。 */
export const overrideErrors = derived(config, ($c): Record<string, ParamErrors> => {
  const out: Record<string, ParamErrors> = {};
  for (const [id, entry] of Object.entries($c?.overrides ?? {})) {
    out[id] = validateOverrideValues(entry.values as Record<string, unknown>);
  }
  return out;
});

/**
 * 选中设备的生效参数：`enabled ? merge(默认参数, 覆盖取值) : 默认参数`（design D5）。
 * 命令预览与拼装都从这里取 —— 界面看到的与将要执行的是同一份。
 */
export const effectiveParams = derived(
  [defaults, config, selectedDeviceId],
  ([$d, $c, $id]): Defaults => mergeForDevice($c, $d, $id),
);

/** 生效参数上的字段错误：命令拼装据此剔除非法值（tasks 7.3）。 */
export const effectiveErrors = derived(effectiveParams, ($p): ParamErrors =>
  validateParams($p as unknown as Record<string, Record<string, unknown>>),
);

/**
 * 选中设备的覆盖键集合：与 `effectiveParams` 同一台设备、同一套启停口径。
 * 预览用它做跨来源去重；覆盖停用或没有取值时为空集（不去重）。
 */
export const effectiveOverrideKeys = derived(
  [config, selectedDeviceId],
  ([$c, $id]): ReadonlySet<string> => overrideKeysOf($id ? $c?.overrides?.[$id] : undefined),
);

/**
 * 去抖窗口（毫秒）。短于它的连续修改只落盘一次 —— 拖动滑块、连点开关时
 * 每次击键都写盘既无必要也会放大「写一半被打断」的机会。
 */
const SAVE_DEBOUNCE_MS = 400;

let saveTimer: ReturnType<typeof setTimeout> | null = null;
/** 是否有改动尚未落盘（仍处在去抖窗口里也算）。 */
let dirty = false;

/** 去抖保存配置（tasks 5.2：去抖在这里，原子写由后端保证）。 */
export function scheduleSave(): void {
  dirty = true;
  if (saveTimer) clearTimeout(saveTimer);
  saveTimer = setTimeout(() => {
    saveTimer = null;
    void flushSave();
  }, SAVE_DEBOUNCE_MS);
}

/**
 * 立即把未保存的改动落盘，并取消排队中的去抖任务（tasks 5.2 / 5.4）。
 *
 * 无改动时不做任何 IO。退出前必须走一次：最后一次修改可能还卡在去抖窗口里，
 * 直接关窗会让「改完就退出」的那次修改丢掉 —— 与「修改后重启应用仍生效」直接相关。
 */
export async function flushSave(): Promise<void> {
  if (saveTimer) {
    clearTimeout(saveTimer);
    saveTimer = null;
  }
  if (!dirty) return;
  dirty = false;
  const c = get(config);
  if (!c) return;
  try {
    await saveConfig(c);
  } catch (e) {
    dirty = true; // 下次仍有机会写出去
    console.error('保存配置失败', e);
  }
}

/** 本次关闭正在处理：防重复点击；隐藏成功后复位。 */
let closing = false;
/** 真退出已经开始：供 `watchLastDisconnect` 与托盘退出复用判断。 */
let quitting = false;
/** 销毁失败后放行一次原生关闭，避免窗口锁死（不再使用一次性闩锁）。 */
let allowNativeClose = false;
/** 关闭退出与托盘退出共用同一个在途退出动作，避免两套销毁流程并发。 */
let quitInFlight: Promise<void> | null = null;

/** 落盘上限：卡住窗口比丢一次改动更糟。 */
const FLUSH_TIMEOUT_MS = 800;

async function flushBeforeClose(): Promise<void> {
  await Promise.race([
    flushSave(),
    new Promise((resolve) => setTimeout(resolve, FLUSH_TIMEOUT_MS)),
  ]);
}

async function destroyWindow(): Promise<void> {
  const win = getCurrentWindow();
  try {
    await win.destroy();
  } catch (e) {
    // 退一步请求按原生方式关闭：放行后本回调不会再拦它。
    console.error('销毁窗口失败，改为请求原生关闭', e);
    allowNativeClose = true;
    await win.close().catch((err) => console.error('关闭窗口失败', err));
  }
}

/**
 * 真退出：置退出中 → 落盘 → 销毁。
 *
 * 关闭键的退出分支与托盘「退出」共用这一个在途 Promise；`markAppExiting` 在落盘前
 * 调用，覆盖「落盘到销毁」之间再次启动会把窗口拉回前台的空窗。
 */
function quitApplication(): Promise<void> {
  if (!quitInFlight) {
    quitInFlight = (async () => {
      quitting = true;
      try {
        await markAppExiting();
      } catch (e) {
        console.error('标记应用退出中失败', e);
      }
      await flushBeforeClose();
      await destroyWindow();
    })();
  }
  return quitInFlight;
}

/**
 * 关窗前刷一次未落盘的改动，再按偏好隐藏到托盘或退出（tasks 5.2 / app-tray）。
 *
 * 隐藏分支不置退出中，避免收进托盘被单例当成「正在退出」；隐藏失败时退回退出，
 * 不能把窗口留在关不掉的状态。
 *
 * **依赖能力声明**：`destroy` / `close` 都不在 `core:default` 里，必须由
 * `src-tauri/capabilities/default.json` 显式授予 `core:window:allow-destroy`。
 * 少了它，`event.preventDefault()` 生效而后续的销毁被拒绝 —— 表现为
 * 「点标题栏关闭按钮没反应、程序也不退出」（曾发生）。改动这份能力声明前请先读这里。
 */
async function registerFlushOnClose(): Promise<void> {
  const win = getCurrentWindow();
  await win.onCloseRequested(async (event) => {
    if (allowNativeClose) return;
    event.preventDefault();
    if (closing) return;
    closing = true;
    try {
      await flushBeforeClose();
      const action = decideCloseAction({
        closeToTray: trayOf(get(config)).closeToTray,
        trayReady: get(trayReady),
        quitting,
      });
      if (action === 'hide') {
        try {
          // 「收进托盘后」锁定：先置锁再隐藏，再次呈现时直接是遮罩。
          lockForTrayHide();
          await setTrayHidden(true);
          await win.hide();
          console.info('主窗口已收进托盘，投屏会话继续运行');
          return;
        } catch (e) {
          console.error('收进托盘失败，改为退出', e);
          await setTrayHidden(false).catch((err) =>
            console.error('清除托盘隐藏状态失败', err),
          );
        }
      }
      await quitApplication();
    } finally {
      closing = false;
    }
  });
}

/**
 * 启动期放主窗口出来。
 *
 * 主窗口以**隐藏方式**创建（`src-tauri/tauri.conf.json` 的 `visible: false`）：窗口先出现、
 * 界面后渲染的那段空档里，屏幕上只有一块 `--bg` 纯色，而这段空档**无法用 HTML/CSS 填充**
 * （实测：webview 的首个可绘制帧出现在外壳渲染完成之后，页面里放什么标记都赶不上那一帧）。
 * 于是反过来 —— 等外壳渲染完，再把窗口放出来。
 *
 * **为什么由前端发这个信号**：Svelte 4 的 `new App(...)` 是**同步渲染**，它返回时外壳已在
 * DOM 中，这是「界面已就绪」最直接的定义。它 **MUST NOT** 改成"等数据加载完" ——
 * 窗口只等外壳，不等数据。放到屏幕上的时机另由 `revealWindowWhenPainted` 把关。
 *
 * 一个曾经担心、后来被实测推翻的点：窗口隐藏期间，WebView2 里的页面**仍被判为可见**，
 * `requestAnimationFrame` 照常触发 —— 所以"等首帧真的画出来"这件事在隐藏状态下也做得到
 * （`revealWindowWhenPainted` 正是这么做的）。
 *
 * **依赖能力声明**：`show` **不在** `core:default` 里（该默认集只有窗口的只读命令），必须由
 * `src-tauri/capabilities/default.json` 显式授予 `core:window:allow-show`。少了它的表现是
 * 「每次启动都静默多等一次兜底超时」，界面本身看不出任何异常
 * （`src-tauri/src/main.rs` 有对应的不变量单测）。改动这份能力声明前请先读这里。
 *
 * 失败只记录：Rust 侧另有两条兜底期限，窗口不会因此不出现。
 */
export async function revealWindow(): Promise<void> {
  try {
    await getCurrentWindow().show();
  } catch (e) {
    console.error('显示窗口失败（将由兜底期限显示）', e);
  }
}

/**
 * 等界面**首帧真的画出来**之后再放窗口（启动期的调用点，见 `main.ts`）。
 *
 * 外壳进入 DOM（Svelte 同步渲染完）并不等于它已经亮出来：浏览器还要布局、绘制、提交那一帧。
 * 这中间可能跨好几个帧 —— 实测 release 下"进入 DOM → 首次内容绘制"约 99ms（主线程被外壳的
 * 布局与图标渲染占着）。所以**不能靠"等 N 帧"**：等两帧后实测窗口仍比首帧早约 52ms 上屏，
 * 那 3 帧里用户看到的就是纯色。这里改等**首次内容绘制（FCP）上报**：该条目一上报，
 * 含外壳的那一帧就已经提交，窗口亮出来就是界面本身。
 *
 * 启动期还有一件必须先于显示完成的事：**界面缩放**。WebView 的缩放因子不是 DOM 样式，
 * 不能像字体那样同步写进首帧；若等窗口亮出来之后再设，用户会看到一次「先小后大」的尺寸
 * 跳变。故 `main.ts` 把 `applyUiScaleFromCache()` 的 promise 交进来，这里在 `show()` 之前
 * 等它，上限 150ms。
 *
 * 兜底：FCP 若永远不来（平台异常）也不会把窗口锁死 —— Rust 侧另有两条期限（见 `main.rs`
 * 的 `spawn_reveal_fallback`），到点会无条件把窗口显示出来。缩放同理：IPC 挂住或失败时
 * 只等 150ms，窗口照常出现 —— 可见性优先于缩放正确性。
 */
export function revealWindowWhenPainted(beforeReveal?: Promise<unknown>): void {
  const painted = (entries: PerformanceEntryList): boolean =>
    entries.some((e) => e.name === 'first-contentful-paint');
  // `buffered: true`：FCP 若已经发生过，订阅时就会立刻收到那条历史条目，不会漏。
  const observer = new PerformanceObserver((list) => {
    if (painted(list.getEntries())) {
      observer.disconnect();
      void revealAfter(beforeReveal);
    }
  });
  observer.observe({ type: 'paint', buffered: true });
}

/** 首帧已提交：等启动期就绪项（界面缩放）再放窗口；超时或失败一律放行。 */
async function revealAfter(beforeReveal?: Promise<unknown>): Promise<void> {
  if (beforeReveal) {
    await Promise.race([
      beforeReveal.catch(() => {}),
      new Promise((resolve) => setTimeout(resolve, 150)),
    ]);
  }
  await revealWindow();
}

/**
 * 重新检测运行环境（tasks 3.4）：兼容性状态与就绪状态取自**同一次刷新**，
 * 保证顶部指示、环境卡片与命令预览读到的是同一份结果（design D13 同一份状态数据的要求）。
 * 失败时抛出，由调用方决定是静默记录（启动阶段）还是给出可见反馈（手动「重新检测」）。
 */
export async function refreshEnv(): Promise<void> {
  const [c, env] = await Promise.all([getCompatStatus(), getEnvStatus()]);
  compat.set(c);
  envStatus.set(env);
}

/**
 * 设置 / 清除自定义运行环境目录。
 *
 * 后端返回落盘后的完整配置：必须用它替换前端副本，否则下一次去抖保存会把旧目录写回盘上。
 * 随后刷新运行环境状态，让路径、就绪判定与版本探测同步到新目录。
 */
export async function updateScrcpyDir(path: string | null): Promise<void> {
  applyConfig(await setScrcpyDir(path));
  await refreshEnv();
}

/** 应用启动后拉取外壳所需的全部数据。 */
export async function initApp(): Promise<void> {
  // 关窗前刷未落盘改动的钩子（tasks 5.2）；注册失败只记录，不影响其它初始化。
  registerFlushOnClose().catch((e) => console.error('注册关窗保存钩子失败', e));
  // 托盘能力与原生菜单文案：与配置读取并行，不阻塞首屏。
  void initTray();
  void initLocalControl();
  // 托盘「退出」复用关闭流程的退出分支：落盘后再销毁窗口，不另立一套退出逻辑。
  void listen(EVENT_TRAY_QUIT, () => void quitApplication()).catch((e) =>
    console.error('订阅托盘退出事件失败', e),
  );
  // 标题栏所需的两处窗口状态（app-shell 规格「自定义标题栏」）：不等它 —— 外壳先上屏，
  // 查询通常在首帧绘制之前就回来（本地 IPC），因此不会出现控件后到的跳动。
  void initWindowChrome();
  try {
    const c = await getConfig();
    // 三个否定式 flag 的开关曾以正向键落盘（change `clarify-clipboard-sync-toggle`）：
    // 读入时换算成负向键，避免用户显式关掉过的项被静默改回默认。设备覆盖里手改过的
    // 旧键一并换算 —— 拼装读的是合并后的参数。换算幂等，只有真发生改动才回写一次。
    let migrated = migrateToggleKeys(c.defaults as unknown as Record<string, unknown>);
    for (const entry of Object.values(c.overrides ?? {})) {
      if (migrateToggleKeys(entry.values)) migrated = true;
    }
    // 输入模式旧 `uhid` 的一次性归一（change `fix-input-mode-defaults`）：旧版从未下发这些
    // 取值，归一为新的 scrcpy 默认值可保留升级前的实际行为；标记落下后用户再选 `uhid` 不会被改写。
    // 该函数在标记缺省时总会返回真（写入标记），因此与其它迁移共用同一次回写。
    if (migrateInputModes(c)) migrated = true;
    // 默认参数缺失（Null）时回落内置并回写（tasks 5.1 / 5.4：
    // 首次启动结束时盘上就是完整的默认参数，而不是一个空值）。
    if (!c.defaults || Object.keys(c.defaults).length === 0) {
      c.defaults = BUILTIN_DEFAULTS;
      await saveConfig(c);
    } else if (migrated) {
      // 回写失败只记录：迁移是纯读时归一化，下次启动会重跑，不影响本次使用。
      await saveConfig(c).catch((e) => console.error('迁移配置取值后回写失败', e));
    }
    c.controller = resolveControllerPrefs(c.controller);
    config.set(c);
    // 与后续事件同一入口：初始配置也带修订号，旧状态快照无法把它覆盖回去。
    applyDeviceListSnapshot({ devices: c.devices, deviceList: c.deviceList });
  } catch (e) {
    console.error('加载配置失败', e);
    config.set({
      schemaVersion: 1,
      scrcpyDir: null,
      devices: [],
      deviceList: EMPTY_DEVICE_LIST,
      defaults: BUILTIN_DEFAULTS,
      overrides: {},
      appParams: {},
      migrations: {},
      channels: { proxies: [] },
      // 读配置都失败时用的兜底快照：保留策略取出厂默认（`config::RETENTION_7D`），
      // 与后端「缺字段即 7 天」一致；外观偏好同理（跟随系统 + indigo）；
      // 更新检查偏好同理（关闭 + 每次启动 + 从未检查）。
      logging: { retention: '7d' },
      ui: {
        language: DEFAULT_LANGUAGE,
        theme: DEFAULT_THEME,
        accent: DEFAULT_ACCENT,
        uiScale: DEFAULT_UI_SCALE,
        deviceListDensity: 'detailed',
        devicePageControls: { ...DEFAULT_DEVICE_PAGE_CONTROLS },
        uiFont: null,
        codeFont: null,
      },
      update: DEFAULT_UPDATE,
      tray: DEFAULT_TRAY,
      access: DEFAULT_ACCESS,
      externalControl: DEFAULT_EXTERNAL_CONTROL,
      controller: { ...DEFAULT_CONTROLLER_PREFS },
    });
  }
  // 锁定运行时在配置（或兜底快照）就位后初始化一次：校正启动锁定态并布好无操作计时。
  initAccessLock();
  try {
    // 先订阅再取快照：后端只在状态**变化**时推送，若只订阅不取快照，
    // 首次推送早于本次订阅（启动竞态）就会让界面一直停在「检测中」。
    await listen<DeviceStatusPayload>(EVENT_DEVICE_STATUS, (e) =>
      applyDeviceStatus(e.payload),
    );
    applyDeviceStatus(await getDeviceStatus());
  } catch (e) {
    console.error('加载设备状态失败', e);
  }
  // 「最后一个设备离开已连接状态」的监视（app-shell 规格）：必须在上面那份**首帧快照之后**
  // 订阅 —— 订阅那一刻的计数即基线，否则启动时本来就是 0 的情形会被当成一次跃迁。
  watchLastDisconnect();
  try {
    // 先订阅再取列表（与设备状态同理：后端只在会话变化时推送）。
    await listen<SessionInfo[]>(EVENT_SESSION_CHANGED, (e) => applySessions(e.payload));
    await loadSessions();
  } catch (e) {
    console.error('加载会话列表失败', e);
  }
  void listenControllerNotices().catch((e) =>
    console.error('订阅控制器提示失败', e),
  );
  try {
    await listen<ControllerRuntimeState>(EVENT_CONTROLLER_STATE, (e) =>
      applyControllerRuntime(e.payload),
    );
    applyControllerRuntime(await getControllerState());
  } catch (e) {
    console.error('加载控制器状态失败', e);
  }
  try {
    await loadProxies();
  } catch (e) {
    console.error('加载代理地址列表失败', e);
  }
  try {
    // 应用版本（「关于」弹窗的版本行）：取 Tauri 打包时用的那个版本。
    // 失败只记录 —— 弹窗那一行停在占位，启动不受影响（与上面几处同法）。
    appVersion.set(await getVersion());
  } catch (e) {
    console.error('读取应用版本失败', e);
  }
  try {
    await refreshEnv();
  } catch (e) {
    console.error('检测运行环境失败', e);
  }
}
