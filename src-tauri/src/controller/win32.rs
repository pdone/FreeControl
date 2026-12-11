//! Windows 平台：按投屏窗口 pid 解析句柄、跟随移动、最小化 / 最大化 / 全屏隐藏。
//!
//! 用 100ms 单线程轮询而不是 WinEventHook：v1 的钩子在无线连接场景拿不到 scrcpy 窗口，
//! 本来就要轮询兜底；统一轮询可以省掉消息循环与钩子生命周期。10Hz 的开销可以忽略。

use super::*;
use crate::session::{window_frame_insets, Area};
use std::collections::{HashMap, HashSet};
use std::mem::size_of;
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{HWND, LPARAM, POINT, RECT};
use windows_sys::Win32::Graphics::Gdi::{
    ClientToScreen, GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClientRect, GetWindowRect, GetWindowThreadProcessId, IsIconic, IsWindow,
    IsWindowVisible, IsZoomed, SetWindowLongPtrW, SetWindowPos, ShowWindow, GWLP_HWNDPARENT,
    SW_HIDE, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOZORDER,
};

/// 控制器可见时用 ~60Hz 跟手；不可见时退到 80ms，避免空闲时持续高频轮询。
const TRACK_ACTIVE: Duration = Duration::from_millis(16);
const TRACK_IDLE: Duration = Duration::from_millis(80);
/// 没有任何控制器窗口时的等待：唤醒器会立即打断，超时只作兜底。
const TRACK_IDLE_WAIT: Duration = Duration::from_millis(500);
/// 解析不到投屏窗口时，同一会话最多每 500ms 枚举一次顶层窗口。
const FIND_BACKOFF: Duration = Duration::from_millis(500);

/// 跟踪线程的唤醒器：reconcile 改变控制器集合 / 锁定态后通知，避免空闲时按固定频率轮询。
static WAKE_GEN: Mutex<u64> = Mutex::new(0);
static WAKE_CONDVAR: Condvar = Condvar::new();

pub fn notify_tracker() {
    let mut generation = WAKE_GEN.lock().unwrap_or_else(|e| e.into_inner());
    *generation = generation.wrapping_add(1);
    WAKE_CONDVAR.notify_all();
}

fn current_generation() -> u64 {
    *WAKE_GEN.lock().unwrap_or_else(|e| e.into_inner())
}

/// 等到 generation 变化或超时；返回最新的 generation。
fn wait_for_wake(seen: u64, timeout: Duration) -> u64 {
    let mut generation = WAKE_GEN.lock().unwrap_or_else(|e| e.into_inner());
    if *generation == seen {
        let (next, _) = WAKE_CONDVAR
            .wait_timeout(generation, timeout)
            .unwrap_or_else(|e| e.into_inner());
        generation = next;
    }
    *generation
}

struct TickResult {
    /// 是否有控制器处于可见跟随状态。
    active: bool,
    /// 是否还有控制器窗口需要跟踪。
    has_windows: bool,
}

pub fn start_tracker(app: AppHandle) {
    std::thread::spawn(move || {
        let mut next_find: HashMap<String, Instant> = HashMap::new();
        let mut seen = current_generation();
        loop {
            let ticked = tick(&app, &mut next_find);
            if ticked.has_windows {
                std::thread::sleep(if ticked.active { TRACK_ACTIVE } else { TRACK_IDLE });
            } else {
                seen = wait_for_wake(seen, TRACK_IDLE_WAIT);
            }
        }
    });
}

/// 跟踪一轮；`next_find` 记录每个会话下一次允许枚举顶层窗口的时刻。
fn tick(app: &AppHandle, next_find: &mut HashMap<String, Instant>) -> TickResult {
    let state = app.state::<AppState>();
    // 注意锁顺序：先配置、后控制器。reconcile 也是这个顺序，避免互相等待。
    let (prefs, ui_scale) = {
        let cfg = state.config.lock().unwrap();
        (
            cfg.controller.clone(),
            super::ui_scale_factor(&cfg.ui.ui_scale),
        )
    };
    let dock = prefs.dock.clone();
    let (entries, locked) = {
        let c = state.controller.lock().unwrap();
        (c.windows.values().cloned().collect::<Vec<_>>(), c.locked)
    };
    if entries.is_empty() {
        next_find.clear();
        return TickResult {
            active: false,
            has_windows: false,
        };
    }
    // 会话结束后清掉它的退避记录，避免表随已结束会话增长。
    let live: HashSet<&str> = entries.iter().map(|e| e.session_id.as_str()).collect();
    next_find.retain(|id, _| live.contains(id.as_str()));
    let mut active = false;

    for mut entry in entries {
        let Some(win) = app.get_webview_window(&entry.label) else {
            continue;
        };
        // Tauri 返回 windows crate 的 HWND 新类型；本模块的 Win32 调用走 windows-sys，
        // 两边的句柄值相同，取内部的裸指针即可。
        let Ok(controller_hwnd) = win.hwnd().map(|h| h.0 as HWND) else {
            continue;
        };

        let scrcpy_hwnd = match entry.scrcpy_hwnd {
            Some(hwnd) if is_window(hwnd as HWND) => {
                next_find.remove(&entry.session_id);
                hwnd
            }
            _ => {
                let now = Instant::now();
                let due = next_find
                    .get(&entry.session_id)
                    .map_or(true, |at| now.duration_since(*at) >= FIND_BACKOFF);
                if !due {
                    0
                } else {
                    next_find.insert(entry.session_id.clone(), now);
                    let found = find_window_for_pid(entry.pid);
                    if found.is_some() {
                        next_find.remove(&entry.session_id);
                    }
                    let mut c = state.controller.lock().unwrap();
                    if let Some(w) = c.windows.get_mut(&entry.session_id) {
                        w.scrcpy_hwnd = found;
                    }
                    found.unwrap_or(0)
                }
            }
        };

        if scrcpy_hwnd == 0 {
            if entry.shown {
                hide(controller_hwnd);
                mark_tracked(&state, &entry.session_id, false, None);
            }
            continue;
        }

        if !entry.owner_set {
            // 把控制器挂成投屏窗口的 owned window：只在投屏窗口之上，随它最小化隐藏，
            // 不跨应用置顶。
            unsafe {
                SetWindowLongPtrW(
                    controller_hwnd,
                    GWLP_HWNDPARENT,
                    scrcpy_hwnd as isize,
                );
            }
            entry.owner_set = true;
            if let Some(w) = state
                .controller
                .lock()
                .unwrap()
                .windows
                .get_mut(&entry.session_id)
            {
                w.owner_set = true;
            }
        }

        // 不信任窗口当前的 inner_size：WebView2 在隐藏创建阶段可能回报一个无效的负尺寸
        // （u32 下溢成 4294967280）。面板尺寸由配置直接算，再按 DPI 换成物理像素。
        let scale = win.scale_factor().unwrap_or(1.0);
        let (logical_w, logical_h) = controller_panel_size(
            &dock,
            prefs.enabled.len(),
            ui_scale,
            900.0,
        );
        let size = (
            (logical_w * scale).round().max(1.0) as i32,
            (logical_h * scale).round().max(1.0) as i32,
        );
        let target = if locked || !entry.allowed || !entry.ready {
            None
        } else {
            follow_target(controller_hwnd, scrcpy_hwnd as HWND, &dock, size, scale)
        };

        match target {
            Some(rect) => {
                active = true;
                // 只在矩形变化或从隐藏转可见时下发：拖动时 60Hz 跟手，静止时不做无效移动。
                if !entry.shown || entry.last_target != Some(rect) {
                    unsafe {
                        SetWindowPos(
                            controller_hwnd,
                            std::ptr::null_mut(),
                            rect.0,
                            rect.1,
                            rect.2,
                            rect.3,
                            SWP_NOACTIVATE | SWP_NOZORDER,
                        );
                        if !entry.shown {
                            ShowWindow(controller_hwnd, SW_SHOWNOACTIVATE);
                        }
                    }
                    mark_tracked(&state, &entry.session_id, true, Some(rect));
                }
            }
            None => {
                if entry.shown {
                    hide(controller_hwnd);
                    mark_tracked(&state, &entry.session_id, false, None);
                }
            }
        }
    }
    TickResult {
        active,
        has_windows: true,
    }
}

fn mark_tracked(
    state: &AppState,
    session_id: &str,
    shown: bool,
    target: Option<(i32, i32, i32, i32)>,
) {
    if let Some(w) = state.controller.lock().unwrap().windows.get_mut(session_id) {
        w.shown = shown;
        w.last_target = target;
    }
}

fn hide(hwnd: HWND) {
    unsafe {
        ShowWindow(hwnd, SW_HIDE);
    }
}

fn is_window(hwnd: HWND) -> bool {
    unsafe { IsWindow(hwnd) != 0 }
}

#[derive(Clone, Copy, Default)]
struct Frame {
    left: i32,
    top: i32,
    width: i32,
    height: i32,
}

/// 无边框窗口仍带一圈不可见的 resize 边框（实测左右各 8px、上下共 8px）。
/// `SetWindowPos` 设的是外框，必须把这一圈加回去，客户区才是 57px 的面板。
fn frame_metrics(hwnd: HWND) -> Frame {
    let mut outer: RECT = unsafe { std::mem::zeroed() };
    let mut client: RECT = unsafe { std::mem::zeroed() };
    if unsafe { GetWindowRect(hwnd, &mut outer) } == 0
        || unsafe { GetClientRect(hwnd, &mut client) } == 0
    {
        return Frame::default();
    }
    let mut origin = POINT { x: 0, y: 0 };
    if unsafe { ClientToScreen(hwnd, &mut origin) } == 0 {
        return Frame::default();
    }
    Frame {
        left: origin.x - outer.left,
        top: origin.y - outer.top,
        width: (outer.right - outer.left) - (client.right - client.left),
        height: (outer.bottom - outer.top) - (client.bottom - client.top),
    }
}

fn follow_target(
    controller_hwnd: HWND,
    scrcpy_hwnd: HWND,
    dock: &str,
    client_size: (i32, i32),
    scale: f64,
) -> Option<(i32, i32, i32, i32)> {
    let mut rect: RECT = unsafe { std::mem::zeroed() };
    if unsafe { GetWindowRect(scrcpy_hwnd, &mut rect) } == 0 {
        return None;
    }
    if rect.right <= rect.left || rect.bottom <= rect.top {
        return None;
    }

    let monitor = unsafe { MonitorFromWindow(scrcpy_hwnd, MONITOR_DEFAULTTONEAREST) };
    if monitor.is_null() {
        return None;
    }
    let mut info: MONITORINFO = unsafe { std::mem::zeroed() };
    info.cbSize = size_of::<MONITORINFO>() as u32;
    if unsafe { GetMonitorInfoW(monitor, &mut info) } == 0 {
        return None;
    }

    let outer = Area {
        x: rect.left,
        y: rect.top,
        width: rect.right - rect.left,
        height: rect.bottom - rect.top,
    };
    let monitor_area = Area {
        x: info.rcMonitor.left,
        y: info.rcMonitor.top,
        width: info.rcMonitor.right - info.rcMonitor.left,
        height: info.rcMonitor.bottom - info.rcMonitor.top,
    };
    if should_hide_window(
        unsafe { IsWindowVisible(scrcpy_hwnd) } != 0,
        unsafe { IsIconic(scrcpy_hwnd) } != 0,
        unsafe { IsZoomed(scrcpy_hwnd) } != 0,
        &outer,
        &monitor_area,
    ) {
        return None;
    }

    let insets = window_frame_insets();
    let content = Area {
        x: rect.left + insets.left,
        y: rect.top + insets.top,
        width: (rect.right - rect.left) - insets.width,
        height: (rect.bottom - rect.top) - insets.height,
    };
    if content.width <= 0 || content.height <= 0 {
        return None;
    }

    let work = Area {
        x: info.rcWork.left,
        y: info.rcWork.top,
        width: info.rcWork.right - info.rcWork.left,
        height: info.rcWork.bottom - info.rcWork.top,
    };
    let gap = (DOCK_GAP * scale).round() as i32;

    // 控制器自身物理尺寸：窗口创建时已按 UI 缩放算好逻辑尺寸，这里直接取物理值。
    let frame = frame_metrics(controller_hwnd);
    let client_size = (
        client_size.0.max(1),
        client_size.1.max(1),
    );
    let (client_x, client_y) = dock_position(&work, &content, dock, client_size, gap);
    let outer = (
        client_x - frame.left,
        client_y - frame.top,
        client_size.0 + frame.width.max(0),
        client_size.1 + frame.height.max(0),
    );
    Some(outer)
}

#[derive(Default)]
struct FindData {
    pid: u32,
    best_hwnd: isize,
    best_area: i64,
}

unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> i32 {
    let data = &mut *(lparam as *mut FindData);
    let mut pid = 0u32;
    GetWindowThreadProcessId(hwnd, &mut pid);
    if pid != data.pid {
        return 1;
    }
    let mut rect: RECT = std::mem::zeroed();
    if GetWindowRect(hwnd, &mut rect) == 0 {
        return 1;
    }
    let area = (rect.right - rect.left) as i64 * (rect.bottom - rect.top) as i64;
    if area > data.best_area {
        data.best_area = area;
        data.best_hwnd = hwnd as isize;
    }
    1
}

fn find_window_for_pid(pid: u32) -> Option<isize> {
    let mut data = FindData {
        pid,
        ..Default::default()
    };
    let ok = unsafe {
        EnumWindows(
            Some(enum_proc),
            &mut data as *mut FindData as LPARAM,
        )
    };
    if ok == 0 || data.best_hwnd == 0 {
        None
    } else {
        Some(data.best_hwnd)
    }
}
