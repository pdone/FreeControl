import { invoke } from '@tauri-apps/api/core';
import type {
  AppConfig,
  AppEntry,
  AppUpdateCheck,
  AppUpdateOutcome,
  AppUpdateProgress,
  CompatStatus,
  ConnectRequest,
  ConnectResult,
  ControllerRuntimeState,
  ControllerSessionInfo,
  Device,
  DeviceListSnapshot,
  DeviceStatusPayload,
  DiscoveredDevice,
  EnvStatus,
  LocalControlRuntimeStatus,
  InstallOutcome,
  JoinRequest,
  OpenAppRequest,
  OpenAppResult,
  PairRequest,
  PairingTarget,
  ProxyList,
  ScreenshotResult,
  SessionInfo,
  SystemFont,
  UpdateInfo,
  WirelessJoin,
  WirelessScan,
} from './types';

// 与 src-tauri/src 中 `#[tauri::command]` 函数一一对应。

export const getConfig = (): Promise<AppConfig> => invoke('get_config');
export const saveConfig = (config: AppConfig): Promise<void> =>
  invoke('save_config', { config });

/**
 * 本机可用字体族（「设置」页「字体」卡）。
 * `refresh = true` 绕过端口进程缓存重扫，供安装新字体后的刷新按钮使用。
 */
export const listSystemFonts = (refresh = false): Promise<SystemFont[]> =>
  invoke('list_system_fonts', { refresh });

export const getCompatStatus = (): Promise<CompatStatus> =>
  invoke('get_compat_status');

export const getScrcpyDir = (): Promise<string> => invoke('get_scrcpy_dir');
export const openScrcpyDir = (): Promise<void> => invoke('open_scrcpy_dir');
/** 设置自定义运行环境目录；`null` 表示恢复约定目录。返回落盘后的完整配置。 */
export const setScrcpyDir = (path: string | null): Promise<AppConfig> =>
  invoke('set_scrcpy_dir', { path });
/** 运行环境状态：目录 + 就绪判定 + 缺失清单（首启引导与「重新检测」共用）。 */
export const getEnvStatus = (): Promise<EnvStatus> => invoke('get_env_status');

// ── 设备实时状态（Group 6 / tasks 6.3）──

/** 状态推送事件名（与后端 `device::EVENT_DEVICE_STATUS` 对齐）。 */
export const EVENT_DEVICE_STATUS = 'device-status';
/**
 * 状态快照。事件只在**变化时**推送，故启动时先取一次快照 ——
 * 否则首次推送若早于前端注册监听，界面会一直停在「检测中」。
 */
export const getDeviceStatus = (): Promise<DeviceStatusPayload> => invoke('get_device_status');
/**
 * 设备写命令（tasks 5.3）：返回**落盘后的完整配置**，前端整体替换自己的副本。
 * 只用设备列表做增量更新会漏掉后端连带改动的覆盖表（删除设备要清覆盖）。
 */
export const addDevice = (device: Device): Promise<AppConfig> =>
  invoke('add_device', { device });
/** 只改别名：不发送整份设备对象，避免覆盖同时更新的连接标识。 */
export const renameDevice = (id: string, alias: string): Promise<AppConfig> =>
  invoke('rename_device', { id, alias });
/** 手动修改无线设备的连接端口：只改 port，返回落盘后的完整配置。 */
export const setWifiPort = (id: string, port: number): Promise<AppConfig> =>
  invoke('set_wifi_port', { id, port });
export const deleteDevice = (id: string): Promise<AppConfig> =>
  invoke('delete_device', { id });

/** 切换排序方式（只改偏好，不改手动顺序）。 */
export const setDeviceSortMode = (mode: string): Promise<DeviceListSnapshot> =>
  invoke('set_device_sort_mode', { mode });
/** 设置某种自动排序的升降序（手动模式没有方向）。 */
export const setDeviceSortDirection = (
  mode: string,
  direction: string,
): Promise<DeviceListSnapshot> =>
  invoke('set_device_sort_direction', { mode, direction });
/** 拖动 / 键盘重排：提交完整排列，保存为手动顺序并切到手动模式。 */
export const reorderDevices = (orderedIds: string[]): Promise<DeviceListSnapshot> =>
  invoke('reorder_devices', { orderedIds });

// ── 无线配对与发现（spec `device-management` 的三条新增要求）──
//
// 全部是**用户触发**的一次性动作：没有定时器、没有后台轮询，只有命令被调用的那几秒里
// 才有网络活动（与「空闲时不发起探测」的既有性质一致）。

/** 多播发现：窗口内累积服务表，返回当前可连的无线设备。多播不可用时 `mdnsError` 非空。 */
export const scanWireless = (): Promise<WirelessScan> => invoke('scan_wireless');
/** 5555 网段扫描（兜底）：只对 TCP 探测通过的候选发起连接。 */
export const scanWirelessPorts = (): Promise<DiscoveredDevice[]> =>
  invoke('scan_wireless_ports');
/** 查找正在等待配对的设备（设备侧「使用配对码配对设备」弹窗打开期间才存在）。 */
export const scanPairingTargets = (): Promise<PairingTarget[]> =>
  invoke('scan_pairing_targets');
/** 取消进行中的扫描（发现窗与网段扫描都会在下一拍退出）。 */
export const cancelWirelessScan = (): Promise<void> => invoke('cancel_wireless_scan');
/** 配对并连接：配对成功后自动解析连接端口，再建链并登记。 */
export const pairWireless = (request: PairRequest): Promise<WirelessJoin> =>
  invoke('pair_wireless', { request });
/** 把扫描结果里的一台设备连上并登记（不涉及配对）。 */
export const joinWireless = (request: JoinRequest): Promise<WirelessJoin> =>
  invoke('join_wireless', { request });
// ── 会话控制（Group 9 / tasks 9.1–9.4）──

/** 会话列表变化事件名（与后端 `session::EVENT_SESSION_CHANGED` 对齐）。 */
export const EVENT_SESSION_CHANGED = 'session-changed';

/**
 * 会话列表（含已结束的会话，供查看输出）。
 *
 * 事件只在会话变化时推送，故启动时先取一次 —— 与设备状态同理，避免「首次推送早于
 * 前端注册监听」让设置页的「会话输出」一直显示空列表。
 */
export const listSessions = (): Promise<SessionInfo[]> => invoke('list_sessions');
/**
 * 连接单台设备；`args` 由前端按该设备自己的生效参数拼装。
 * 失败时抛出（原因直接用于提示用户），不静默降级。
 */
export const connectDevice = (request: ConnectRequest): Promise<ConnectResult> =>
  invoke('connect_device', { request });
/** 全部连接（tasks 9.2）：逐台回传结果；离线设备不会被尝试连接。 */
export const connectAll = (requests: ConnectRequest[]): Promise<ConnectResult> =>
  invoke('connect_all', { requests });
/** 断开单台设备（结束该设备全部窗口），返回最新的会话列表。 */
export const disconnectDevice = (deviceId: string): Promise<SessionInfo[]> =>
  invoke('disconnect_device', { deviceId });
/** 结束单条会话（设置页按窗口结束）。 */
export const disconnectSession = (sessionId: string): Promise<SessionInfo[]> =>
  invoke('disconnect_session', { sessionId });
/** 全部断开（tasks 9.2），返回最新的会话列表。 */
export const disconnectAll = (): Promise<SessionInfo[]> => invoke('disconnect_all');
/** 某个会话的完整输出（tasks 9.4）。 */
export const getSessionLog = (sessionId: string): Promise<string> =>
  invoke('get_session_log', { sessionId });
/**
 * 清空某个会话已保留的输出。设置页「会话输出」的「清空」按钮走这里 —— 删的是后端那份缓冲，
 * 不是前端视图：只清视图的话 2 秒一轮的自动刷新会把旧行原样带回来。
 */
export const clearSessionLog = (sessionId: string): Promise<void> =>
  invoke('clear_session_log', { sessionId });

// ── 应用列表与打开（app-list-launch）──

/** 读取设备上的可启动应用；首次可能较慢。 */
export const listDeviceApps = (deviceId: string): Promise<AppEntry[]> =>
  invoke('list_device_apps', { deviceId });
/** 打开应用：`main` 在主屏会话中打开，`virtual` 新建虚拟窗口；`--start-app` 只在本次生效。 */
export const openApp = (request: OpenAppRequest): Promise<OpenAppResult> =>
  invoke('open_app', { request });

// ── 运行环境获取（Group 4 / tasks 4.1–4.9）──

export const getProxyList = (): Promise<ProxyList> => invoke('get_proxy_list');
/** 追加代理地址；格式非法或重复由后端拒绝并返回提示。 */
export const addProxyAddress = (url: string): Promise<ProxyList> =>
  invoke('add_proxy_address', { url });
/** 删除代理地址；列表内一律可删（含出厂默认的两条）。 */
export const removeProxyAddress = (url: string): Promise<ProxyList> =>
  invoke('remove_proxy_address', { url });

export const checkUpdate = (): Promise<UpdateInfo> => invoke('check_update');

/**
 * 开始获取运行环境。
 * - `bestFit`：首启缺失引导与「下载最佳适配版本」共用 —— 获取构建期锁定的受支持版本；
 * - `latest`：「下载最新版本」 —— 获取官方最新发布版本（查询失败时后端会回退到 bestFit）。
 */
export const startScrcpyInstall = (
  mode: 'bestFit' | 'latest',
): Promise<InstallOutcome> => invoke('start_scrcpy_install', { mode });
/** 确认「未经官方校验仍继续安装」（tasks 4.5）。 */
export const confirmScrcpyInstall = (): Promise<InstallOutcome> =>
  invoke('confirm_scrcpy_install');
/**
 * 中断当前通道的尝试、改用下一条（下载阶段可用）。
 *
 * 后端返回的 `Err` 只在「当前没有进行中的获取」时出现 —— 界面状态过期才会看到。
 */
export const switchScrcpyChannel = (): Promise<void> => invoke('switch_scrcpy_channel');
/**
 * 停止这次获取：中断在途下载/校验，并丢弃待确认的中间态。
 *
 * 两件事都幂等 —— 没有在途安装、没有待确认态时是空操作，因此「下载中的取消」与
 * 「未校验弹窗里的放弃」共用这一个命令。
 */
export const cancelScrcpyInstall = (): Promise<void> => invoke('cancel_scrcpy_install');

// ── 「关于」弹窗（about-page / tasks 5.1）──

/**
 * 用系统默认浏览器打开「关于」弹窗里的某个外链。
 *
 * 只传**语义键**、不传地址：地址表在 `src-tauri/src/links.rs`（全仓唯一来源），
 * 前端既拿不到地址、也无法请求打开任意 URL。未知键由后端拒绝，并回一句可直接展示的原因。
 */
export const openExternalLink = (
  link: 'repo' | 'license' | 'website' | 'shortcuts',
): Promise<void> => invoke('open_external_link', { link });

// ── 应用自身更新（app-update）──

/** 更新进度事件名（与后端 `app_update::PROGRESS_EVENT` 对齐，和运行环境下载分开）。 */
export const EVENT_APP_UPDATE_PROGRESS = 'app-update-progress';

/** 打开更新视图即调用：后端负责查询发行、比较版本与判断是否有待应用的包。 */
export const checkAppUpdate = (): Promise<AppUpdateCheck> => invoke('check_app_update');
/** 下载并校验当前平台资产；返回 `ready`（已就绪）或 `canceled`（用户取消）。 */
export const startAppUpdate = (): Promise<AppUpdateOutcome> => invoke('start_app_update');
/** 中断在途下载；已校验完成的待应用包保留。 */
export const cancelAppUpdate = (): Promise<void> => invoke('cancel_app_update');
/** 中断当前更新下载通道，改用下一条可用通道从零重下（下载阶段可用）。 */
export const switchAppUpdateChannel = (): Promise<void> =>
  invoke('switch_app_update_channel');
/** 应用更新：Windows / AppImage 替换并重启；deb 交给系统安装器。 */
export const applyAppUpdate = (): Promise<void> => invoke('apply_app_update');

// ── 日志持久化（log-persistence / tasks 6.1）──

/**
 * 在系统文件管理器中定位日志目录（`%APPDATA%/FreeControl2/logs`，不存在时后端先创建）。
 *
 * 与 `openScrcpyDir` 同款；**没有**对应的「取日志目录路径」命令 —— 界面只给这一个入口，
 * 不展示目录路径与当前日志文件名（见 design D10）。
 */
export const openLogDir = (): Promise<void> => invoke('open_log_dir');

/**
 * 把主窗口显示到前台（app-shell 规格「用户断开最后一个设备后主窗口回到前台」）。
 *
 * 窗口调用（`show` / `unminimize` / `set_focus` / 置顶兜底）都在 Rust 侧这个命令里，
 * 故前端**不需要**任何额外的窗口权限声明；前台化结果由后端写入日志文件。
 */
export const bringMainWindowToFront = (): Promise<void> => invoke('bring_main_window_to_front');

// ── Windows 托盘（app-tray）──

/** 托盘是否真的可用（本次只在 Windows 且创建成功时为 true）。 */
export const getTrayStatus = (): Promise<boolean> => invoke('get_tray_status');
/** 切换托盘图标样式；只传取值，图标资产由后端按取值选择。 */
export const setTrayIconStyle = (style: string): Promise<void> =>
  invoke('set_tray_icon_style', { style });
/** 托盘菜单文案随界面语言更新（原生菜单不能读前端字典，故由前端按当前语言下发）。 */
export const setTrayMenuLabels = (show: string, quit: string): Promise<void> =>
  invoke('set_tray_menu_labels', { show, quit });
/** 记录「主窗口已被用户主动收进托盘」，供启动兜底、再次启动与自动前台化判断。 */
export const setTrayHidden = (hidden: boolean): Promise<void> =>
  invoke('set_tray_hidden', { hidden });
/** 真退出分支开始处调用：覆盖「落盘到销毁」之间的空窗，避免再次启动把窗口拉回前台。 */
export const markAppExiting = (): Promise<void> => invoke('mark_app_exiting');
/** 托盘「退出」请求（后端发出，前端复用同一次落盘与退出分支）。 */
export const EVENT_TRAY_QUIT = 'tray-quit-requested';

// ── 悬浮控制器（floating-controller）──

export const EVENT_CONTROLLER_STATE = 'controller-state';
export const EVENT_CONTROLLER_UPDATE = 'controller:update';
export const EVENT_CONTROLLER_NOTICE = 'controller-notice';

export const getControllerState = (): Promise<ControllerRuntimeState> =>
  invoke('controller_get_state');
export const toggleDeviceController = (deviceId: string): Promise<ControllerRuntimeState> =>
  invoke('controller_toggle_device', { deviceId });
export const setControllerLocked = (locked: boolean): Promise<ControllerRuntimeState> =>
  invoke('controller_set_locked', { locked });
export const controllerSelfSession = (): Promise<ControllerSessionInfo | null> =>
  invoke('controller_self_session');
export const controllerPainted = (): Promise<void> => invoke('controller_painted');
export const controllerKey = (sessionId: string, buttonId: string): Promise<void> =>
  invoke('controller_key', { sessionId, buttonId });
export const controllerScreenshot = (sessionId: string): Promise<ScreenshotResult> =>
  invoke('controller_screenshot', { sessionId });

export const EVENT_LOCAL_CONTROL_STATUS = 'local-control-status';
export const getLocalControlStatus = (): Promise<LocalControlRuntimeStatus> =>
  invoke('get_local_control_status');
export const openLocalControlDocs = (): Promise<void> =>
  invoke('open_local_control_docs');
export const openFuyuProjectPage = (): Promise<void> =>
  invoke('open_fuyu_project_page');
