//! 会话级悬浮控制器（change `floating-controller`）。
//!
//! 一条主屏会话最多对应一个控制器窗口；窗口的创建 / 关闭由 [`reconcile`] 统一收敛，
//! Windows 的位置跟随与投屏窗口状态由 `win32` 子模块的后台线程处理，其他平台由
//! `reconcile` 直接显示，位置交给用户拖动。
//!
//! 按钮动作与截图都走 adb（`-s <connectionId>`），因此不依赖投屏窗口是否取得焦点，
//! 也不会把动作发到其它设备。

#[cfg(windows)]
mod win32;

use crate::assets;
use crate::config::{self, ControllerPrefs, CONTROLLER_DOCK_BOTTOM};
use crate::download::run_blocking;
use crate::logger;
use crate::scrcpy;
use crate::session;
use crate::ui_message::{codes, UserError, UserMessage};
use crate::AppState;
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};

/// 会话 / 设备控制器状态变化事件（设备卡据此更新入口可用性与选中态）。
pub const EVENT_STATE: &str = "controller-state";
/// 控制器窗口配置变化事件（按钮 / 吸附位置 / 外观摘要）。
pub const EVENT_UPDATE: &str = "controller:update";
/// 截图与动作结果通知（主窗口提示层消费）。
pub const EVENT_NOTICE: &str = "controller-notice";

/// 面板厚度（逻辑像素，与 CSS 的 57px 对齐）。
pub const PANEL_THICKNESS: f64 = 57.0;
/// 单个按钮边长。
pub const BUTTON_SIZE: f64 = 35.0;
/// 相邻按钮间距。
pub const BUTTON_GAP: f64 = 4.0;
/// 面板内边距。
pub const PANEL_PADDING: f64 = 5.0;
/// 控制器与投屏内容区之间的间距（逻辑像素）。
pub const DOCK_GAP: f64 = 8.0;

/// 互斥 reconcile，避免会话启动、配置保存与锁定状态同时改窗口表。
static RECONCILE_GATE: Mutex<()> = Mutex::new(());
/// 截图落盘串行化：同一秒内多个会话同时截图时，重名判断与临时文件名必须互斥。
static SCREENSHOT_GATE: Mutex<()> = Mutex::new(());
static SCREENSHOT_SEQ: AtomicU64 = AtomicU64::new(0);

/// 控制器运行期状态，挂在 `AppState` 上。
#[derive(Default)]
pub struct ControllerState {
    /// 会话 id → 控制器窗口。
    pub windows: HashMap<String, ControllerWindow>,
    /// 设备卡的运行期覆盖；设备全部会话结束后清除。
    pub overrides: HashMap<String, bool>,
    /// 访问锁是否生效（由前端同步）。
    pub locked: bool,
    /// 已上报首帧完成的窗口标签。窗口可能在登记表插入前就完成挂载，
    /// 故按标签暂存，创建窗口时再回填 ready。
    pub ready_labels: HashSet<String>,
}

/// 每个连接标识复用一个常驻 `adb shell`，按键直接写 stdin。
///
/// 每次点击都启动一次 `adb -s … shell input keyevent` 要付出进程创建 + adb 连接
/// 的固定开销（实测数百毫秒）；常驻 shell 把这笔开销放在首次使用 / 控制器首帧预热，
/// 后续按键只剩一次 shell 往返。
#[derive(Default)]
pub struct ShellPool {
    handles: HashMap<String, ShellHandle>,
}

struct ShellHandle {
    stdin: ChildStdin,
    child: Child,
}

impl ShellPool {
    fn ensure(&mut self, connection_id: &str, dir: &Path) -> Result<&mut ShellHandle, UserError> {
        let alive = self
            .handles
            .get_mut(connection_id)
            .map(|h| matches!(h.child.try_wait(), Ok(None)))
            .unwrap_or(false);
        if !alive {
            self.remove(connection_id);
            let mut cmd = Command::new(dir.join(assets::ADB_BIN));
            cmd.args(["-s", connection_id, "shell"])
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped());
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                const CREATE_NO_WINDOW: u32 = 0x0800_0000;
                cmd.creation_flags(CREATE_NO_WINDOW);
            }
            let mut child = cmd.spawn().map_err(|e| {
                UserError::new(codes::CONTROLLER_ACTION_FAILED)
                    .with_detail(format!("启动常驻 adb shell 失败：{e}"))
            })?;
            let stdin = child.stdin.take().ok_or_else(|| {
                UserError::new(codes::CONTROLLER_ACTION_FAILED)
                    .with_detail("无法取得 adb shell 的输入管道")
            })?;
            if let Some(mut out) = child.stdout.take() {
                std::thread::spawn(move || {
                    let mut buf = [0u8; 4096];
                    while matches!(out.read(&mut buf), Ok(n) if n > 0) {}
                });
            }
            if let Some(mut err) = child.stderr.take() {
                std::thread::spawn(move || {
                    let mut text = String::new();
                    let _ = err.read_to_string(&mut text);
                    let text = text.trim();
                    if !text.is_empty() {
                        logger::warn("controller", format!("adb shell：{text}"));
                    }
                });
            }
            self.handles
                .insert(connection_id.to_string(), ShellHandle { stdin, child });
        }
        self.handles.get_mut(connection_id).ok_or_else(|| {
            UserError::new(codes::CONTROLLER_ACTION_FAILED)
                .with_detail("常驻 adb shell 不可用")
        })
    }

    fn remove(&mut self, connection_id: &str) {
        if let Some(mut handle) = self.handles.remove(connection_id) {
            let _ = handle.child.kill();
            let _ = handle.child.wait();
        }
    }

    /// 设备全部会话结束后关掉对应 shell，避免留下常驻进程。
    pub fn retain_connections(&mut self, keep: &HashSet<String>) {
        let stale: Vec<String> = self
            .handles
            .keys()
            .filter(|id| !keep.contains(*id))
            .cloned()
            .collect();
        for id in stale {
            self.remove(&id);
        }
    }

    pub fn kill_all(&mut self) {
        let keys: Vec<String> = self.handles.keys().cloned().collect();
        for id in keys {
            self.remove(&id);
        }
    }
}

#[derive(Clone, Debug)]
pub struct ControllerWindow {
    pub session_id: String,
    pub device_id: String,
    pub label: String,
    pub pid: u32,
    pub started_at: u64,
    /// 用户 / 自动显示 / 设备覆盖共同决定的目标可见性（不含锁定与投屏窗口状态）。
    pub allowed: bool,
    /// 前端首帧已绘制，可以显示。
    pub ready: bool,
    /// 当前实际是否可见（供调试与状态计算）。
    pub shown: bool,
    /// Windows 上一次下发的窗口矩形（位置 + 尺寸），用于拖动时去重 SetWindowPos。
    pub last_target: Option<(i32, i32, i32, i32)>,
    /// Windows 上解析到的投屏窗口句柄。
    pub scrcpy_hwnd: Option<isize>,
    /// Windows 上是否已把控制器挂成投屏窗口的 owned window。
    pub owner_set: bool,
}

/// 一个应存在的控制器（运行中的主屏会话）。
#[derive(Clone, Debug, PartialEq)]
pub struct DesiredController {
    pub session_id: String,
    pub device_id: String,
    pub label: String,
    pub pid: u32,
    pub started_at: u64,
    pub allowed: bool,
}

/// reconcile 的差量计划（纯函数产物，便于单测）。
#[derive(Debug, Default, PartialEq)]
pub struct ControllerPlan {
    pub desired: Vec<DesiredController>,
    pub close: Vec<String>,
    pub create: Vec<DesiredController>,
    pub show: Vec<String>,
    pub hide: Vec<String>,
}

/// 计算目标状态：运行中的主屏会话各一条；虚拟显示会话不参与。
///
/// 锁定时保留已有窗口并隐藏、不新建；解锁后由下一次 reconcile 恢复或关闭。
pub fn plan_controllers(
    sessions: &[session::SessionInfo],
    prefs: &ControllerPrefs,
    overrides: &HashMap<String, bool>,
    locked: bool,
    // 已存在窗口的会话 id → 当前 allowed。自动显示开关只影响新会话，不能改写已打开控制器的
    // 目标状态；设备卡的运行期覆盖则可以立即作用到已存在会话。
    existing: &HashMap<String, bool>,
) -> ControllerPlan {
    let desired: Vec<DesiredController> = sessions
        .iter()
        .filter(|s| s.running && !s.virtual_display)
        .map(|s| DesiredController {
            session_id: s.id.clone(),
            device_id: s.device_id.clone(),
            label: controller_label(s.pid, s.started_at),
            pid: s.pid,
            started_at: s.started_at,
            allowed: {
                let base = existing
                    .get(&s.id)
                    .copied()
                    .unwrap_or(prefs.auto_show);
                overrides.get(&s.device_id).copied().unwrap_or(base)
            },
        })
        .collect();
    let desired_ids: HashSet<&str> = desired.iter().map(|d| d.session_id.as_str()).collect();

    let mut plan = ControllerPlan {
        desired: desired.clone(),
        ..Default::default()
    };
    for id in existing.keys() {
        if !desired_ids.contains(id.as_str()) {
            plan.close.push(id.clone());
        }
    }
    for d in &desired {
        if existing.contains_key(&d.session_id) {
            if locked {
                plan.hide.push(d.session_id.clone());
            } else if !d.allowed {
                plan.close.push(d.session_id.clone());
            } else {
                plan.show.push(d.session_id.clone());
            }
        } else if !locked && d.allowed {
            plan.create.push(d.clone());
        }
    }
    plan
}

pub fn controller_label(pid: u32, started_at: u64) -> String {
    format!("controller-{pid}-{started_at}")
}

/// UI 缩放档位 → 因子；未知值按 100%（与 `config::Ui::normalize` 同一口径）。
pub fn ui_scale_factor(raw: &str) -> f64 {
    match raw {
        "115" => 1.15,
        "130" => 1.3,
        "150" => 1.5,
        _ => 1.0,
    }
}

/// 面板逻辑尺寸（不含 UI 缩放）。底部横条在超过 `max_width` 时按整数行换行。
pub fn controller_panel_size(
    dock: &str,
    button_count: usize,
    ui_scale: f64,
    max_width: f64,
) -> (f64, f64) {
    let count = button_count.max(1);
    let n = count as f64;
    let span = 2.0 * PANEL_PADDING + n * BUTTON_SIZE + (n - 1.0) * BUTTON_GAP;
    if dock == CONTROLLER_DOCK_BOTTOM {
        let max_w = max_width.max(PANEL_THICKNESS);
        let usable = (max_w - 2.0 * PANEL_PADDING).max(BUTTON_SIZE);
        let per_row = (((usable + BUTTON_GAP) / (BUTTON_SIZE + BUTTON_GAP)).floor() as usize).max(1);
        let rows = count.div_ceil(per_row);
        // 横条的厚度固定 57（与竖条宽同值）；只有换行时才按行数增高。
        let height =
            PANEL_THICKNESS + rows.saturating_sub(1) as f64 * (BUTTON_SIZE + BUTTON_GAP);
        (span.min(max_w) * ui_scale, height * ui_scale)
    } else {
        (PANEL_THICKNESS * ui_scale, span * ui_scale)
    }
}

/// 把控制器夹取到工作区内，并允许在空间不足时压住投屏窗口边缘。
pub fn clamp_to_area(
    area: &session::Area,
    size: (i32, i32),
    position: (i32, i32),
) -> (i32, i32) {
    let max_x = (area.x + area.width - size.0).max(area.x);
    let max_y = (area.y + area.height - size.1).max(area.y);
    (position.0.clamp(area.x, max_x), position.1.clamp(area.y, max_y))
}

/// 投屏窗口是否需要隐藏控制器：不可见 / 最小化 / 最大化 / 真全屏。
///
/// 真全屏没有独立的窗口状态位，按「窗口矩形覆盖整台显示器」判定。
pub fn should_hide_window(
    visible: bool,
    iconic: bool,
    zoomed: bool,
    rect: &session::Area,
    monitor: &session::Area,
) -> bool {
    if !visible || iconic || zoomed {
        return true;
    }
    rect.x <= monitor.x
        && rect.y <= monitor.y
        && rect.x + rect.width >= monitor.x + monitor.width
        && rect.y + rect.height >= monitor.y + monitor.height
}

/// 三侧目标位置：左 / 右贴内容区两侧，底部贴内容区下沿；gap 已按物理像素给出。
pub fn dock_position(
    area: &session::Area,
    content: &session::Area,
    dock: &str,
    size: (i32, i32),
    gap: i32,
) -> (i32, i32) {
    let raw = match dock {
        config::CONTROLLER_DOCK_RIGHT => (content.x + content.width + gap, content.y),
        config::CONTROLLER_DOCK_BOTTOM => (content.x, content.y + content.height + gap),
        _ => (content.x - size.0 - gap, content.y),
    };
    clamp_to_area(area, size, raw)
}

// ── 运行期状态与 reconcile ─────────────────────────────────────

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceControllerState {
    pub device_id: String,
    /// 至少一条运行中的主屏会话。
    pub available: bool,
    /// 设备卡切换的目标状态（自动显示或运行期覆盖）。
    pub enabled: bool,
    /// 不可用原因：`virtual` = 只有虚拟显示会话；`noSession` = 没有运行会话。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ControllerRuntimeState {
    pub locked: bool,
    pub devices: Vec<DeviceControllerState>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ControllerSessionInfo {
    pub session_id: String,
    pub visible: bool,
    /// 非 Windows 由前端拖动（data-tauri-drag-region）；Windows 由后端跟随，禁用拖动。
    pub free_drag: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScreenshotResult {
    pub path: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct ControllerUpdate {
    enabled: Vec<String>,
    disabled: Vec<String>,
    dock: String,
    ui_scale: String,
    theme: String,
    accent: String,
    language: String,
}

fn prefs_and_scale(state: &AppState) -> (ControllerPrefs, f64) {
    let cfg = state.config.lock().unwrap();
    (
        cfg.controller.clone(),
        ui_scale_factor(&cfg.ui.ui_scale),
    )
}

/// 在后台线程收敛窗口。
///
/// 同步命令（如删除设备）可能跑在主线程；`WebviewWindowBuilder::build` 要等事件循环，
/// 在主线程直接创建窗口会把自己锁死。所有非异步调用点统一走这里。
pub fn request_reconcile(app: &AppHandle) {
    let handle = app.clone();
    let _ = tauri::async_runtime::spawn_blocking(move || {
        reconcile(&handle);
    });
}

/// 统一收敛控制器窗口：关闭不再需要的、创建新会话的、按计划显示 / 隐藏。
pub fn reconcile(app: &AppHandle) {
    let _gate = RECONCILE_GATE.lock().unwrap_or_else(|e| e.into_inner());
    let state = app.state::<AppState>();
    let (prefs, ui_scale) = prefs_and_scale(&state);
    let sessions = session::session_infos(&state);
    // 会话结束后关掉对应连接的常驻 adb shell，避免留下无人使用的子进程。
    let running_connections: HashSet<String> = sessions
        .iter()
        .filter(|s| s.running)
        .map(|s| s.connection_id.clone())
        .collect();
    state
        .controller_shells
        .lock()
        .unwrap()
        .retain_connections(&running_connections);
    // 设备全部会话结束即清除运行期覆盖；重新连接按全局自动显示决定。
    let running_devices: HashSet<&str> = sessions
        .iter()
        .filter(|s| s.running)
        .map(|s| s.device_id.as_str())
        .collect();
    {
        let mut c = state.controller.lock().unwrap();
        c.overrides
            .retain(|device_id, _| running_devices.contains(device_id.as_str()));
        // 窗口可能被 Alt+F4 或 owner 一起销毁；从注册表里剔除，下一轮按目标状态重建。
        let gone: Vec<String> = c
            .windows
            .iter()
            .filter(|(_, w)| app.get_webview_window(&w.label).is_none())
            .map(|(id, _)| id.clone())
            .collect();
        for id in gone {
            if let Some(w) = c.windows.remove(&id) {
                c.ready_labels.remove(&w.label);
            }
        }
    }
    let (existing, overrides, locked) = {
        let c = state.controller.lock().unwrap();
        (
            c.windows
                .iter()
                .map(|(id, w)| (id.clone(), w.allowed))
                .collect::<HashMap<_, _>>(),
            c.overrides.clone(),
            c.locked,
        )
    };
    let plan = plan_controllers(&sessions, &prefs, &overrides, locked, &existing);

    for id in &plan.close {
        let entry = {
            let mut c = state.controller.lock().unwrap();
            let entry = c.windows.remove(id);
            if let Some(entry) = &entry {
                c.ready_labels.remove(&entry.label);
            }
            entry
        };
        if let Some(entry) = entry {
            if let Some(win) = app.get_webview_window(&entry.label) {
                let _ = win.close();
            }
        }
    }

    for d in &plan.create {
        match create_window(app, d, &prefs, ui_scale) {
            Ok(mut entry) => {
                let mut c = state.controller.lock().unwrap();
                entry.ready = c.ready_labels.contains(&entry.label);
                c.windows.insert(d.session_id.clone(), entry);
            }
            Err(e) => logger::warn(
                "controller",
                format!("创建控制器窗口失败（{}）：{e}", d.session_id),
            ),
        }
    }

    // 已存在窗口：同步 allowed / 尺寸 / 显示状态。
    let (logical_w, logical_h) = controller_panel_size(
        &prefs.dock,
        prefs.enabled.len(),
        ui_scale,
        900.0,
    );
    for d in &plan.desired {
        let entry = {
            let mut c = state.controller.lock().unwrap();
            if let Some(w) = c.windows.get_mut(&d.session_id) {
                w.allowed = d.allowed;
                Some(w.clone())
            } else {
                None
            }
        };
        let Some(entry) = entry else { continue };
        let Some(win) = app.get_webview_window(&entry.label) else {
            continue;
        };
        // Windows 的 SetWindowPos 由跟踪线程按客户区尺寸 + 不可见边框一起设置；
        // 这里再调一次 set_size 会把外框缩成 57，客户区反而只剩 41。非 Windows 直接用
        // Tauri 的逻辑尺寸即可。
        #[cfg(not(windows))]
        let _ = win.set_size(tauri::LogicalSize::new(logical_w, logical_h));
        #[cfg(windows)]
        let _ = (&win, logical_w, logical_h);

        if plan.hide.iter().any(|id| id == &d.session_id) || locked {
            let _ = win.hide();
            set_shown(&state, &d.session_id, false);
            continue;
        }
        if !d.allowed {
            continue;
        }
        #[cfg(not(windows))]
        if entry.ready {
            let _ = win.show();
            set_shown(&state, &d.session_id, true);
        }
        #[cfg(windows)]
        let _ = entry.ready;
    }

    publish_state(app);
    publish_update(app);
}

fn set_shown(state: &AppState, session_id: &str, shown: bool) {
    if let Some(entry) = state.controller.lock().unwrap().windows.get_mut(session_id) {
        entry.shown = shown;
    }
}

fn create_window(
    app: &AppHandle,
    d: &DesiredController,
    prefs: &ControllerPrefs,
    ui_scale: f64,
) -> Result<ControllerWindow, String> {
    let (w, h) = controller_panel_size(&prefs.dock, prefs.enabled.len(), ui_scale, 900.0);
    let win = WebviewWindowBuilder::new(
        app,
        &d.label,
        WebviewUrl::App("controller.html".into()),
    )
    .title("")
    .inner_size(w, h)
    .decorations(false)
    .skip_taskbar(true)
    .resizable(false)
    .visible(false)
    .focused(false)
    .always_on_top(cfg!(not(windows)))
    .build()
    .map_err(|e| e.to_string())?;

    #[cfg(not(windows))]
    position_initial(app, &win, &prefs.dock, ui_scale);
    #[cfg(windows)]
    let _ = &win;

    Ok(ControllerWindow {
        session_id: d.session_id.clone(),
        device_id: d.device_id.clone(),
        label: d.label.clone(),
        pid: d.pid,
        started_at: d.started_at,
        allowed: d.allowed,
        ready: false,
        shown: false,
        last_target: None,
        scrcpy_hwnd: None,
        owner_set: false,
    })
}

#[cfg(not(windows))]
fn position_initial(
    app: &AppHandle,
    win: &tauri::WebviewWindow,
    dock: &str,
    _ui_scale: f64,
) {
    let Ok(Some(monitor)) = app.primary_monitor() else {
        return;
    };
    let area = monitor.work_area();
    let Ok(size) = win.outer_size() else { return };
    let gap = (DOCK_GAP * monitor.scale_factor()).round() as i32;
    let (x, y) = match dock {
        config::CONTROLLER_DOCK_RIGHT => (
            area.position.x + area.size.width as i32 - size.width as i32 - gap,
            area.position.y + gap,
        ),
        config::CONTROLLER_DOCK_BOTTOM => (
            area.position.x + gap,
            area.position.y + area.size.height as i32 - size.height as i32 - gap,
        ),
        _ => (area.position.x + gap, area.position.y + gap),
    };
    let _ = win.set_position(tauri::PhysicalPosition::new(x, y));
}

/// 启动平台跟踪线程（仅 Windows 有实际工作）。
pub fn start_tracker(app: AppHandle) {
    #[cfg(windows)]
    win32::start_tracker(app);
    #[cfg(not(windows))]
    let _ = app;
}

/// 计算每台设备当前的控制器可用性与目标状态。
pub fn runtime_state(app: &AppHandle) -> ControllerRuntimeState {
    let state = app.state::<AppState>();
    let sessions = session::session_infos(&state);
    let (windows, locked) = {
        let c = state.controller.lock().unwrap();
        (c.windows.values().cloned().collect::<Vec<_>>(), c.locked)
    };

    let mut by_device: HashMap<String, (bool, bool, bool)> = HashMap::new();
    for s in sessions.iter().filter(|s| s.running) {
        let entry = by_device.entry(s.device_id.clone()).or_insert((false, false, false));
        if s.virtual_display {
            entry.2 = true;
        } else {
            entry.0 = true;
        }
    }
    for w in windows {
        let entry = by_device.entry(w.device_id.clone()).or_insert((false, false, false));
        if w.allowed {
            entry.1 = true;
        }
    }
    let mut devices: Vec<DeviceControllerState> = by_device
        .into_iter()
        .map(|(device_id, (available, enabled, virtual_only))| DeviceControllerState {
            device_id,
            available,
            enabled,
            reason: if available {
                None
            } else if virtual_only {
                Some("virtual".to_string())
            } else {
                Some("noSession".to_string())
            },
        })
        .collect();
    devices.sort_by(|a, b| a.device_id.cmp(&b.device_id));
    ControllerRuntimeState { locked, devices }
}

pub fn publish_state(app: &AppHandle) {
    let _ = app.emit(EVENT_STATE, runtime_state(app));
}

fn publish_update(app: &AppHandle) {
    let state = app.state::<AppState>();
    let cfg = state.config.lock().unwrap();
    let update = ControllerUpdate {
        enabled: cfg.controller.enabled.clone(),
        disabled: cfg.controller.disabled.clone(),
        dock: cfg.controller.dock.clone(),
        ui_scale: cfg.ui.ui_scale.clone(),
        theme: cfg.ui.theme.clone(),
        accent: cfg.ui.accent.clone(),
        language: cfg.ui.language.clone(),
    };
    let _ = app.emit(EVENT_UPDATE, update);
}

// ── Tauri 命令 ─────────────────────────────────────────────────

#[tauri::command]
pub fn controller_get_state(app: AppHandle) -> ControllerRuntimeState {
    runtime_state(&app)
}

#[tauri::command]
pub async fn controller_toggle_device(
    app: AppHandle,
    device_id: String,
) -> Result<ControllerRuntimeState, UserError> {
    let state = app.state::<AppState>();
    let sessions = session::session_infos(&state);
    let has_main = sessions
        .iter()
        .any(|s| s.running && !s.virtual_display && s.device_id == device_id);
    if !has_main {
        let virtual_only = sessions
            .iter()
            .any(|s| s.running && s.virtual_display && s.device_id == device_id);
        return Err(UserError::new(if virtual_only {
            codes::CONTROLLER_VIRTUAL_UNSUPPORTED
        } else {
            codes::CONTROLLER_SESSION_NOT_FOUND
        }));
    }
    let prefs = state.config.lock().unwrap().controller.clone();
    let current = {
        let c = state.controller.lock().unwrap();
        if let Some(overridden) = c.overrides.get(&device_id).copied() {
            overridden
        } else if c.windows.values().any(|w| w.device_id == device_id) {
            c.windows
                .values()
                .any(|w| w.device_id == device_id && w.allowed)
        } else {
            prefs.auto_show
        }
    };
    {
        let mut c = state.controller.lock().unwrap();
        c.overrides.insert(device_id, !current);
    }
    reconcile(&app);
    Ok(runtime_state(&app))
}

#[tauri::command]
pub async fn controller_set_locked(app: AppHandle, locked: bool) -> ControllerRuntimeState {
    {
        let state = app.state::<AppState>();
        state.controller.lock().unwrap().locked = locked;
    }
    reconcile(&app);
    runtime_state(&app)
}

/// 控制器页首帧已绘制：标记 ready，让 reconcile 按平台规则显示。
#[tauri::command]
pub async fn controller_painted(app: AppHandle, window: tauri::Window) {
    let state = app.state::<AppState>();
    let label = window.label().to_string();
    let mut session_id = None;
    {
        let mut c = state.controller.lock().unwrap();
        c.ready_labels.insert(label.clone());
        if let Some(entry) = c.windows.values_mut().find(|w| w.label == label) {
            entry.ready = true;
            session_id = Some(entry.session_id.clone());
        }
    }
    reconcile(&app);
    // 控制器首帧已就绪，后台预热该设备的常驻 adb shell，让第一次点击也不用等启动。
    if let Some(session_id) = session_id {
        let handle = app.clone();
        let _ = tauri::async_runtime::spawn_blocking(move || {
            prewarm_shell(&handle, &session_id);
        });
    }
}

/// 控制器页读取自己的会话 id。
#[tauri::command]
pub fn controller_self_session(
    app: AppHandle,
    window: tauri::Window,
) -> Option<ControllerSessionInfo> {
    let state = app.state::<AppState>();
    let c = state.controller.lock().unwrap();
    let label = window.label();
    c.windows.values().find(|w| w.label == label).map(|w| ControllerSessionInfo {
        session_id: w.session_id.clone(),
        visible: w.allowed && !c.locked,
        free_drag: cfg!(not(windows)),
    })
}

#[tauri::command]
pub async fn controller_key(
    app: AppHandle,
    session_id: String,
    button_id: String,
) -> Result<(), UserError> {
    let code = key_code(&button_id)
        .ok_or_else(|| UserError::new(codes::CONTROLLER_BUTTON_UNKNOWN))?;
    let (connection_id, dir) = session_target(&app, &session_id)?;
    let handle = app.clone();
    let result = run_blocking(move || send_key(&handle, &connection_id, &dir, code)).await;
    if let Err(e) = &result {
        let _ = app.emit(EVENT_NOTICE, e.clone());
    }
    result
}

#[tauri::command]
pub async fn controller_screenshot(
    app: AppHandle,
    session_id: String,
) -> Result<ScreenshotResult, UserError> {
    let (connection_id, dir) = session_target(&app, &session_id)?;
    let target_dir = screenshot_dir(&app)?;
    let bytes = run_blocking(move || {
        run_adb(&dir, &connection_id, &["exec-out", "screencap", "-p"])
    })
    .await
    .map_err(|e| {
        UserError::new(codes::CONTROLLER_SCREENSHOT_FAILED)
            .with_detail(e.detail.unwrap_or_default())
    })?;
    if !bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        let err = UserError::new(codes::CONTROLLER_SCREENSHOT_FAILED)
            .with_detail("adb 返回的内容不是 PNG 图片");
        let _ = app.emit(EVENT_NOTICE, err.clone());
        return Err(err);
    }
    let path = write_screenshot(&target_dir, &bytes)?;
    let message = UserMessage::new(codes::CONTROLLER_SCREENSHOT_SAVED)
        .with_params(serde_json::json!({ "path": path }));
    let _ = app.emit(EVENT_NOTICE, message);
    Ok(ScreenshotResult { path })
}

// ── 动作通道 ───────────────────────────────────────────────────

fn key_code(button_id: &str) -> Option<u32> {
    match button_id {
        "home" => Some(3),
        "back" => Some(4),
        "menu" => Some(82),
        "volumeUp" => Some(24),
        "volumeDown" => Some(25),
        "mute" => Some(164),
        "power" => Some(26),
        "recents" => Some(187),
        _ => None,
    }
}

fn session_target(app: &AppHandle, session_id: &str) -> Result<(String, PathBuf), UserError> {
    let state = app.state::<AppState>();
    let sessions = session::session_infos(&state);
    let info = sessions
        .iter()
        .find(|s| s.id == session_id)
        .ok_or_else(|| UserError::new(codes::CONTROLLER_SESSION_NOT_FOUND))?;
    if !info.running {
        return Err(UserError::new(codes::CONTROLLER_SESSION_NOT_RUNNING));
    }
    if info.virtual_display {
        return Err(UserError::new(codes::CONTROLLER_VIRTUAL_UNSUPPORTED));
    }
    let dir = scrcpy::scrcpy_dir(app)
        .map_err(|e| UserError::new(codes::CONTROLLER_ACTION_FAILED).with_detail(e))?;
    Ok((info.connection_id.clone(), dir))
}

/// 控制器首帧后预热该会话所属设备的常驻 adb shell。失败只记日志，首次点击仍会再尝试。
fn prewarm_shell(app: &AppHandle, session_id: &str) {
    let state = app.state::<AppState>();
    let sessions = session::session_infos(&state);
    let Some(info) = sessions
        .iter()
        .find(|s| s.id == session_id && s.running && !s.virtual_display)
    else {
        return;
    };
    let Ok(dir) = scrcpy::scrcpy_dir(app) else {
        return;
    };
    let mut pool = state.controller_shells.lock().unwrap();
    if let Err(e) = pool.ensure(&info.connection_id, &dir) {
        logger::warn(
            "controller",
            format!("预热 adb shell 失败（{}）：{:?}", info.connection_id, e.detail),
        );
    }
}

fn send_key(
    app: &AppHandle,
    connection_id: &str,
    dir: &Path,
    code: u32,
) -> Result<(), UserError> {
    let state = app.state::<AppState>();
    let line = format!("input keyevent {code}\n");
    let mut pool = state.controller_shells.lock().unwrap();
    for attempt in 0..2 {
        let written = {
            let handle = pool.ensure(connection_id, dir)?;
            handle
                .stdin
                .write_all(line.as_bytes())
                .and_then(|_| handle.stdin.flush())
        };
        match written {
            Ok(()) => return Ok(()),
            Err(e) => {
                // shell 可能已随设备断开退出；丢掉这份句柄，重开一次再写。
                pool.remove(connection_id);
                if attempt == 1 {
                    return Err(
                        UserError::new(codes::CONTROLLER_ACTION_FAILED)
                            .with_detail(format!("向 adb shell 写入按键失败：{e}")),
                    );
                }
            }
        }
    }
    Err(UserError::new(codes::CONTROLLER_ACTION_FAILED).with_detail("adb shell 写入未完成"))
}

/// 应用退出 / 会话清场时结束全部常驻 adb shell。
pub fn shutdown_shells(app: &AppHandle) {
    let state = app.state::<AppState>();
    state.controller_shells.lock().unwrap().kill_all();
}

fn run_adb(dir: &Path, connection_id: &str, args: &[&str]) -> Result<Vec<u8>, UserError> {
    let mut cmd = Command::new(dir.join(assets::ADB_BIN));
    cmd.arg("-s")
        .arg(connection_id)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let output = cmd
        .output()
        .map_err(|e| UserError::new(codes::CONTROLLER_ACTION_FAILED).with_detail(e.to_string()))?;
    if !output.status.success() {
        let detail = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let detail = if detail.is_empty() {
            format!("adb 退出码 {:?}", output.status.code())
        } else {
            detail
        };
        return Err(UserError::new(codes::CONTROLLER_ACTION_FAILED).with_detail(detail));
    }
    Ok(output.stdout)
}

// ── 截图落盘 ───────────────────────────────────────────────────

fn screenshot_dir(app: &AppHandle) -> Result<PathBuf, UserError> {
    let pictures = app
        .path()
        .picture_dir()
        .or_else(|_| app.path().home_dir().map(|home| home.join("Pictures")))
        .map_err(|e| {
            UserError::new(codes::CONTROLLER_SCREENSHOT_FAILED).with_detail(e.to_string())
        })?;
    Ok(pictures.join("FreeControl"))
}

fn write_screenshot(dir: &Path, bytes: &[u8]) -> Result<String, UserError> {
    let _gate = SCREENSHOT_GATE.lock().unwrap_or_else(|e| e.into_inner());
    fs::create_dir_all(dir).map_err(|e| {
        UserError::new(codes::CONTROLLER_SCREENSHOT_FAILED).with_detail(e.to_string())
    })?;
    let now = logger::local_now();
    let stamp = format!(
        "{:04}{:02}{:02}{:02}{:02}{:02}",
        now.date.year, now.date.month, now.date.day, now.hour, now.minute, now.second
    );
    let mut path = dir.join(format!("{stamp}.png"));
    let mut index = 1;
    while path.exists() {
        path = dir.join(format!("{stamp}-{index}.png"));
        index += 1;
    }
    let seq = SCREENSHOT_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp = dir.join(format!(".{stamp}-{}-{seq}.tmp", std::process::id()));
    fs::write(&tmp, bytes).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        UserError::new(codes::CONTROLLER_SCREENSHOT_FAILED).with_detail(e.to_string())
    })?;
    fs::rename(&tmp, &path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        UserError::new(codes::CONTROLLER_SCREENSHOT_FAILED).with_detail(e.to_string())
    })?;
    Ok(path.to_string_lossy().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session(
        id: &str,
        device: &str,
        running: bool,
        virtual_display: bool,
    ) -> session::SessionInfo {
        session::SessionInfo {
            id: id.to_string(),
            device_id: device.to_string(),
            alias: device.to_string(),
            connection_id: device.to_string(),
            pid: 42,
            started_at: 1000,
            command: String::new(),
            virtual_display,
            arranged: true,
            arrange_skip: None,
            slot: None,
            window_x: None,
            window_y: None,
            slot_reused: false,
            running,
            exit_code: if running { None } else { Some(0) },
            log_lines: 0,
        }
    }

    fn prefs(auto_show: bool) -> ControllerPrefs {
        let mut p = ControllerPrefs::default();
        p.auto_show = auto_show;
        p
    }

    #[test]
    fn plan_skips_virtual_and_stopped_sessions() {
        let sessions = vec![
            session("a", "dev-a", true, false),
            session("v", "dev-a", true, true),
            session("b", "dev-b", false, false),
        ];
        let plan = plan_controllers(
            &sessions,
            &prefs(true),
            &HashMap::new(),
            false,
            &HashMap::new(),
        );
        assert_eq!(
            plan.desired.iter().map(|d| d.session_id.as_str()).collect::<Vec<_>>(),
            vec!["a"]
        );
        assert_eq!(plan.create.len(), 1);
    }

    #[test]
    fn plan_respects_auto_show_and_device_override() {
        let sessions = vec![session("a", "dev-a", true, false)];
        let existing = HashMap::new();
        let auto_off = plan_controllers(&sessions, &prefs(false), &HashMap::new(), false, &existing);
        assert!(auto_off.create.is_empty());

        let mut override_on = HashMap::new();
        override_on.insert("dev-a".to_string(), true);
        let on = plan_controllers(&sessions, &prefs(false), &override_on, false, &existing);
        assert_eq!(on.create.len(), 1);

        let mut override_off = HashMap::new();
        override_off.insert("dev-a".to_string(), false);
        let existing_on = HashMap::from([("a".to_string(), true)]);
        let off = plan_controllers(&sessions, &prefs(true), &override_off, false, &existing_on);
        assert!(off.create.is_empty());
        assert_eq!(off.close, vec!["a".to_string()]);
    }

    #[test]
    fn auto_show_change_does_not_rewrite_existing_sessions() {
        let sessions = vec![
            session("old", "dev-a", true, false),
            session("new", "dev-b", true, false),
        ];
        // 旧会话是在自动显示开启时建立的；新会话建立在关闭之后。
        let existing = HashMap::from([("old".to_string(), true)]);
        let plan = plan_controllers(&sessions, &prefs(false), &HashMap::new(), false, &existing);
        // 旧会话保持显示，新会话不创建。
        assert_eq!(
            plan.desired.iter().map(|d| d.session_id.as_str()).collect::<Vec<_>>(),
            vec!["old", "new"]
        );
        assert!(plan.show.contains(&"old".to_string()));
        assert!(plan.create.is_empty());
    }

    #[test]
    fn plan_locked_hides_existing_and_creates_nothing() {
        let sessions = vec![session("a", "dev-a", true, false)];
        let existing = HashMap::from([("a".to_string(), true)]);
        let locked = plan_controllers(&sessions, &prefs(true), &HashMap::new(), true, &existing);
        assert!(locked.create.is_empty());
        assert_eq!(locked.hide, vec!["a".to_string()]);
        assert!(locked.close.is_empty());
    }

    #[test]
    fn plan_closes_ended_session() {
        let plan = plan_controllers(
            &[],
            &prefs(true),
            &HashMap::new(),
            false,
            &HashMap::from([("gone".to_string(), true)]),
        );
        assert_eq!(plan.close, vec!["gone".to_string()]);
    }

    #[test]
    fn panel_size_vertical_and_bottom_wrap() {
        let (w, h) = controller_panel_size("left", 8, 1.0, 900.0);
        assert_eq!(w, 57.0);
        assert_eq!(h, 10.0 + 8.0 * 35.0 + 7.0 * 4.0);

        let (bw, bh) = controller_panel_size("bottom", 8, 1.0, 300.0);
        assert!(bw <= 300.0);
        assert!(bh > 57.0);

        let (_, single_h) = controller_panel_size("bottom", 7, 1.0, 900.0);
        assert_eq!(single_h, 57.0);
    }

    #[test]
    fn dock_positions_are_clamped() {
        let area = session::Area {
            x: 0,
            y: 0,
            width: 1000,
            height: 800,
        };
        let content = session::Area {
            x: 100,
            y: 100,
            width: 500,
            height: 600,
        };
        let size = (57, 350);
        assert_eq!(dock_position(&area, &content, "left", size, 8), (35, 100));
        assert_eq!(dock_position(&area, &content, "right", size, 8), (608, 100));
        assert_eq!(dock_position(&area, &content, "bottom", size, 8), (100, 450));

        let edge = session::Area {
            x: 0,
            y: 0,
            width: 500,
            height: 600,
        };
        assert_eq!(dock_position(&edge, &edge, "left", size, 8), (0, 0));
    }

    #[test]
    fn window_state_hides_minimized_maximized_and_fullscreen() {
        let monitor = session::Area {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
        };
        let normal = session::Area {
            x: 100,
            y: 100,
            width: 800,
            height: 600,
        };
        assert!(!should_hide_window(true, false, false, &normal, &monitor));
        assert!(should_hide_window(false, false, false, &normal, &monitor));
        assert!(should_hide_window(true, true, false, &normal, &monitor));
        assert!(should_hide_window(true, false, true, &normal, &monitor));
        let fullscreen = session::Area {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
        };
        assert!(should_hide_window(true, false, false, &fullscreen, &monitor));
    }

    #[test]
    fn key_codes_are_whitelisted() {
        assert_eq!(key_code("home"), Some(3));
        assert_eq!(key_code("recents"), Some(187));
        assert_eq!(key_code("screenshot"), None);
        assert_eq!(key_code("rm -rf"), None);
    }
}
