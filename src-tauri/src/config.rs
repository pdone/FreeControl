//! 配置持久化层（design D5 / D7；tasks 5.1–5.4）。
//!
//! 单一配置文件 `%APPDATA%/FreeControl2/config.json`，含 `schemaVersion` 字段。
//! 内容：设备列表（别名 ⇄ 连接标识）、默认参数、设备覆盖及其启用/禁用开关、前端数据迁移标记、
//! 下载通道偏好、日志保留策略、外观偏好（主题模式 / 主题色）、更新检查偏好
//! （自动检查 / 频率 / 上次检查时间）与访问密码偏好（加盐哈希 / 锁定时机）。
//!
//! ## 初始化（tasks 5.1）
//! 文件不存在时按默认值初始化并立即落盘一次；`schemaVersion` 由此写入（老文件缺失时补默认值）。
//!
//! ## 写入策略（tasks 5.2）
//! 「唯一命名临时文件 + 原子 rename」：见 [`save_config_to`]。
//! 「去抖」不在这一层：由前端在调用 `save_config` 前完成（`store.ts::scheduleSave` / `flushSave`），
//! 后端每次调用都立即落盘 —— 后端自己发起的写入（如代理地址增删、设备增删改）必须即时生效。
//!
//! ## 字段归属
//! 8 组默认参数与设备覆盖 `values` 的字段模型归前端所有，后端把它们当**透明 JSON** 存取
//! （只保证结构不丢、可前向兼容），不在此处复刻一份字段定义。

use crate::AppState;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Manager, State};

/// 配置文件 schema 版本（design D7：预留演进，本版为 1）。
pub const SCHEMA_VERSION: u32 = 1;

/// 设备类型取值（与前端 `DeviceKind` 对齐）。
pub const KIND_USB: &str = "usb";
pub const KIND_WIFI: &str = "wifi";

/// 无线连接的默认端口（用户只填 IP 时使用）。
pub const DEFAULT_WIFI_PORT: u16 = 5555;

/// 设备登记项。连接标识（serial 或 IP:端口）由 kind 决定。
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Device {
    pub id: String,
    pub alias: String,
    /// "usb" | "wifi"
    pub kind: String,
    /// USB 连接的 serial（wifi 时为空）
    pub serial: String,
    /// WiFi 连接的 IP（usb 时为空）
    pub ip: String,
    /// WiFi 连接的端口（默认 5555）
    pub port: u16,
    /// 最近一次由本应用启动 scrcpy 会话的时间（Unix 毫秒）；`None` 表示无记录。
    ///
    /// 只有会话启动路径能改写它：新增设备忽略入参里的值，更新既有设备始终保留后端那份。
    #[serde(default)]
    pub last_session_started_at: Option<u64>,
    // 序列化时另输出派生的 `connectionId`（见下方手写 impl），字段本身不在此结构里 ——
    // 它是计算值，存一份就会有漂移的可能。
}

/// 手写序列化：在登记字段之外多输出一个**派生**字段 `connectionId`（tasks 6.1）。
///
/// 连接标识的算法只允许有一份（[`Device::connection_id`]），而界面展示与命令预览
/// （Group 8 的 `-s <连接标识>`）都需要它，故由后端算好一并下发，前端不自己拼
/// 「USB 用 serial / 无线用 IP:端口」。
///
/// 该字段是只读派生值：反序列化时被忽略（`Deserialize` 派生默认不拒绝未知字段），
/// 每次写出时按当前 `kind` / `serial` / `ip` / `port` 重算，因此不会与真实标识不一致；
/// 手工编辑 `config.json` 里的它没有任何效果。
impl Serialize for Device {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        use serde::ser::SerializeStruct;
        let mut st = serializer.serialize_struct("Device", 8)?;
        st.serialize_field("id", &self.id)?;
        st.serialize_field("alias", &self.alias)?;
        st.serialize_field("kind", &self.kind)?;
        st.serialize_field("serial", &self.serial)?;
        st.serialize_field("ip", &self.ip)?;
        st.serialize_field("port", &self.port)?;
        st.serialize_field("lastSessionStartedAt", &self.last_session_started_at)?;
        st.serialize_field("connectionId", &self.connection_id())?;
        st.end()
    }
}

/// 「别名 ⇄ 连接标识」映射中**标识一侧的唯一算法来源**（tasks 5.3）。
///
/// 界面展示、`adb -s`、命令拼装的 `-s`、重复校验都读这里，不各自拼一遍 ——
/// 否则 USB 用 serial、无线用 `IP:端口` 这条规则会散落成多份实现。
impl Device {
    /// 连接标识：USB 用 serial，无线用 `IP:端口`（device-management spec）。
    ///
    /// USB 设备的 serial 在新增时可能为空（用户只知道插了台机器，serial 待探测补全），
    /// 此时返回空串 —— 调用方需按「标识未知」处理，不能拿它去 `adb -s`。
    pub fn connection_id(&self) -> String {
        match self.kind.as_str() {
            KIND_WIFI => format!("{}:{}", self.ip.trim(), self.port),
            _ => self.serial.trim().to_string(),
        }
    }

    /// 规范化用户输入：去首尾空白；无线连接未填端口时取默认 5555。
    fn normalize(&mut self) {
        self.id = self.id.trim().to_string();
        self.alias = self.alias.trim().to_string();
        self.serial = self.serial.trim().to_string();
        self.ip = self.ip.trim().to_string();
        if self.kind == KIND_WIFI && self.port == 0 {
            self.port = DEFAULT_WIFI_PORT;
        }
    }

    /// 校验：类型合法、无线必须有 IP；USB 允许 serial 留空（待探测补全）。
    fn validate(&self) -> Result<(), String> {
        match self.kind.as_str() {
            KIND_USB => Ok(()),
            KIND_WIFI => {
                if self.ip.is_empty() {
                    return Err("无线设备需要填写 IP 地址".to_string());
                }
                if self.port == 0 {
                    return Err("无线设备的端口不合法".to_string());
                }
                Ok(())
            }
            other => Err(format!("设备类型不合法：{}", other)),
        }
    }
}

/// 设备列表排序方式取值（自描述字符串，与前端 `SortMode` 对齐）。
pub const SORT_MANUAL: &str = "manual";
pub const SORT_STATUS: &str = "status";
pub const SORT_NAME: &str = "name";
pub const SORT_LAST_CONNECTED: &str = "lastConnected";

pub const DEFAULT_SORT_MODE: &str = SORT_MANUAL;

/// 自动排序的升降序取值（手动模式没有方向）。
pub const SORT_ASC: &str = "asc";
pub const SORT_DESC: &str = "desc";

fn default_sort_mode() -> String {
    DEFAULT_SORT_MODE.to_string()
}

fn default_asc() -> String {
    SORT_ASC.to_string()
}

fn default_desc() -> String {
    SORT_DESC.to_string()
}

/// 每种自动排序方式各自记住的方向：切到另一种方式时沿用该方式自己的方向，
/// 不会被上一次的选择带偏。默认值保持原有观感（名称升序、状态在线优先、最近连接优先）。
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SortDirections {
    #[serde(default = "default_asc")]
    pub status: String,
    #[serde(default = "default_asc")]
    pub name: String,
    #[serde(default = "default_desc")]
    pub last_connected: String,
}

impl Default for SortDirections {
    fn default() -> Self {
        SortDirections {
            status: default_asc(),
            name: default_asc(),
            last_connected: default_desc(),
        }
    }
}

impl SortDirections {
    fn normalize(&mut self) {
        for (slot, fallback) in [
            (&mut self.status, SORT_ASC),
            (&mut self.name, SORT_ASC),
            (&mut self.last_connected, SORT_DESC),
        ] {
            if !matches!(slot.as_str(), SORT_ASC | SORT_DESC) {
                *slot = fallback.to_string();
            }
        }
    }
}

/// 设备列表偏好：排序方式、升降序、手动顺序与设备数据域修订号。
///
/// 手动顺序是设备稳定 ID 的序列，与 `devices` 的**登记顺序**分开保存 ——
/// 显示排序与拖动不得改变登记顺序（批量连接与窗口槽位仍按登记顺序）。
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DeviceList {
    /// "manual" | "status" | "name" | "lastConnected"
    #[serde(default = "default_sort_mode")]
    pub sort_mode: String,
    /// 自动排序各自的升序 / 降序（手动模式不使用）。
    #[serde(default)]
    pub directions: SortDirections,
    /// 设备 id 序列；读入时补齐/去重/剔除失效项。
    #[serde(default)]
    pub manual_order: Vec<String>,
    /// 设备数据域修订号：设备记录、排序偏好或最近启动时间实际变化时递增。
    #[serde(default)]
    pub revision: u64,
}

impl Default for DeviceList {
    fn default() -> Self {
        DeviceList {
            sort_mode: default_sort_mode(),
            directions: SortDirections::default(),
            manual_order: Vec::new(),
            revision: 0,
        }
    }
}

impl DeviceList {
    /// 读入兼容：未知模式退手动；未知方向退回该方式的默认值；
    /// 手动顺序只保留仍存在的 id（保留首次出现），未覆盖的设备按登记顺序补到末尾。
    pub fn normalize(&mut self, devices: &[Device]) {
        if !matches!(
            self.sort_mode.as_str(),
            SORT_MANUAL | SORT_STATUS | SORT_NAME | SORT_LAST_CONNECTED
        ) {
            self.sort_mode = default_sort_mode();
        }
        self.directions.normalize();
        let known: std::collections::HashSet<&str> =
            devices.iter().map(|d| d.id.as_str()).collect();
        let mut seen = std::collections::HashSet::new();
        self.manual_order
            .retain(|id| known.contains(id.as_str()) && seen.insert(id.clone()));
        for d in devices {
            if !seen.contains(&d.id) {
                seen.insert(d.id.clone());
                self.manual_order.push(d.id.clone());
            }
        }
    }
}

/// 单台设备的参数覆盖（design D5）：值与开关一并持久化，禁用不清值。
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct OverrideEntry {
    pub enabled: bool,
    pub values: serde_json::Value,
}

/// 单个应用的参数（第三层作用域，design D1）：按包名全局保存，值与设备覆盖同为透明 JSON。
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct AppParamEntry {
    /// 是否启用应用参数：缺字段按「未启用」处理（新条目默认关闭）。
    #[serde(default)]
    pub enabled: bool,
    /// 缺字段时按「没有参数」处理，手工编辑坏一个条目不该让整份配置读不出来。
    #[serde(default)]
    pub values: serde_json::Value,
}

impl AppParamEntry {
    /// 非法取值（非对象）按空处理 —— 与「缺该节点」等价。
    fn normalize(&mut self) {
        if !self.values.is_object() {
            self.values = empty_object();
        }
    }

    /// 未启用且一条取值都没有的条目等同于「未设置」，不落盘；
    /// 启用但暂无取值需要保留，否则开关状态会在重启后丢失。
    fn is_empty(&self) -> bool {
        !self.enabled
            && self
                .values
                .as_object()
                .map_or(true, |values| values.is_empty())
    }
}

/// 应用参数表的宽容读取（design D6）：整节点不是对象、单个条目不是对象、
/// 包名为空或 `values` 非对象时一律跳过，坏节点不使整份配置失效。
fn deserialize_app_params<'de, D>(
    deserializer: D,
) -> Result<HashMap<String, AppParamEntry>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let raw = serde_json::Value::deserialize(deserializer)?;
    Ok(app_params_from_value(raw))
}

fn app_params_from_value(raw: serde_json::Value) -> HashMap<String, AppParamEntry> {
    let mut out = HashMap::new();
    let serde_json::Value::Object(map) = raw else {
        return out;
    };
    for (package, entry) in map {
        if package.trim().is_empty() {
            continue;
        }
        let serde_json::Value::Object(mut fields) = entry else {
            continue;
        };
        let values = fields.remove("values").unwrap_or(serde_json::Value::Null);
        if !values.is_object() {
            continue;
        }
        let enabled = fields
            .remove("enabled")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        out.insert(package, AppParamEntry { enabled, values });
    }
    out
}

/// 前端数据迁移标记的缺省值：老配置没有该字段时读成空对象。
fn empty_object() -> serde_json::Value {
    serde_json::json!({})
}

/// 出厂默认代理地址（design D9）：**唯一**声明点。
///
/// 它们只是配置文件的**初始内容** —— 首次创建 `config.json` 时写入一次，
/// 此后与用户自行追加的地址完全同等（一律可删，删掉不会自动回来），
/// 不是代码内置项：`download.rs` 不声明任何地址，通道列表只读配置。
pub const DEFAULT_PROXIES: [&str; 2] = ["https://gh-proxy.org", "https://ghproxy.net/"];

fn default_proxies() -> Vec<String> {
    DEFAULT_PROXIES.iter().map(|s| (*s).to_string()).collect()
}

/// 下载通道偏好（design D9）：代理地址列表，顺序即自动降级的顺序。
///
/// 列表里没有「只读项」这一档 —— 界面上唯一的只读行是 GitHub 直连地址，
/// 它不是代理、不可删，也不落在这个列表里（由 `download::ProxyList::direct` 下发）。
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Channels {
    /// 缺字段时用出厂默认值：手工编辑过的配置文件少写这一项不该让通道列表变成空的。
    #[serde(default = "default_proxies")]
    pub proxies: Vec<String>,
}

impl Default for Channels {
    fn default() -> Self {
        Channels {
            proxies: default_proxies(),
        }
    }
}

/// 保留策略取值。配置里存的是这三个**自描述**的字符串（不是天数，也不是「0 = 永久」这类约定）。
pub const RETENTION_7D: &str = "7d";
pub const RETENTION_30D: &str = "30d";
pub const RETENTION_FOREVER: &str = "forever";

/// 出厂默认保留天数（「保留 7 天」）。
pub const DEFAULT_RETENTION_DAYS: u32 = 7;

/// 日志设置（design D5）：目前只有保留策略一项。
///
/// 为什么不用 `retentionDays: 0` 表示「永久」：配置文件是用户可手改的文本，`0` 读起来更像
/// 「不保留」，而 `forever` 不用靠约定去记。**未知取值一律退化为出厂默认** ——
/// 手工改错一个字段不该变成「日志全被删掉」或「再也不清理」。
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Logging {
    /// "7d" | "30d" | "forever"
    #[serde(default = "default_retention")]
    pub retention: String,
}

fn default_retention() -> String {
    RETENTION_7D.to_string()
}

impl Default for Logging {
    fn default() -> Self {
        Logging {
            retention: default_retention(),
        }
    }
}

impl Logging {
    /// 保留天数；`None` 表示永久保留（不清理）。字符串 → 天数的换算只有这一处。
    pub fn retention_days(&self) -> Option<u32> {
        match self.retention.as_str() {
            RETENTION_30D => Some(30),
            RETENTION_FOREVER => None,
            _ => Some(DEFAULT_RETENTION_DAYS),
        }
    }
}

/// 主题模式取值（自描述字符串，不用数字档位）。
pub const THEME_SYSTEM: &str = "system";
pub const THEME_DARK: &str = "dark";
pub const THEME_LIGHT: &str = "light";

/// 出厂默认主题模式：跟随系统。
pub const DEFAULT_THEME: &str = THEME_SYSTEM;

/// 出厂默认主题色：产品默认 indigo（与 `app.css` 的 `--accent` 同一份取值）。
pub const DEFAULT_ACCENT: &str = "#6366f1";

/// 界面语言取值（自描述字符串，不用数字档位）。
pub const LANGUAGE_SYSTEM: &str = "system";
pub const LANGUAGE_ZH: &str = "zh";
pub const LANGUAGE_EN: &str = "en";

/// 出厂默认界面语言：跟随系统。
pub const DEFAULT_LANGUAGE: &str = LANGUAGE_SYSTEM;

/// 界面缩放档位取值（自描述字符串，不用浮点档位 —— 避免 `1.1500000001` 这类
/// 精度问题与「未知值退化」时对浮点相等的依赖）。
pub const UI_SCALE_100: &str = "100";
pub const UI_SCALE_115: &str = "115";
pub const UI_SCALE_130: &str = "130";
pub const UI_SCALE_150: &str = "150";

/// 出厂默认界面缩放：100%，即不缩放（与引入该设置之前的呈现逐像素一致）。
pub const DEFAULT_UI_SCALE: &str = UI_SCALE_100;

/// 设备显示模式取值（自描述字符串；存储键沿用旧名 `device_list_density`）。
pub const DEVICE_DENSITY_DETAILED: &str = "detailed";
pub const DEVICE_DENSITY_COMPACT: &str = "compact";

/// 出厂默认设备显示模式：详细模式（与引入该设置之前的呈现一致）。
pub const DEFAULT_DEVICE_DENSITY: &str = DEVICE_DENSITY_DETAILED;

/// 设备页入口、设备卡片字段与底部命令条的显隐偏好（`ui.devicePageControls`）。
///
/// 全部为正向布尔：`true` 表示显示，出厂全部显示。未知键忽略，坏项按显示处理
/// —— 与 [`Ui`] 的「手工改错一个字段不该让界面变脸」同一口径。
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DevicePageControls {
    #[serde(default = "default_true")]
    pub connect_all: bool,
    #[serde(default = "default_true")]
    pub disconnect_all: bool,
    #[serde(default = "default_true")]
    pub sort: bool,
    #[serde(default = "default_true")]
    pub display_mode: bool,
    #[serde(default = "default_true")]
    pub app_list: bool,
    #[serde(default = "default_true")]
    pub params: bool,
    #[serde(default = "default_true")]
    pub controller: bool,
    #[serde(default = "default_true")]
    pub delete: bool,
    #[serde(default = "default_true")]
    pub drag_handle: bool,
    #[serde(default = "default_true")]
    pub device_identifier: bool,
    #[serde(default = "default_true")]
    pub connection_kind: bool,
    #[serde(default = "default_true")]
    pub device_status: bool,
    #[serde(default = "default_true")]
    pub last_connected: bool,
    #[serde(default = "default_true")]
    pub command_preview: bool,
}

fn default_true() -> bool {
    true
}

impl Default for DevicePageControls {
    fn default() -> Self {
        DevicePageControls {
            connect_all: true,
            disconnect_all: true,
            sort: true,
            display_mode: true,
            app_list: true,
            params: true,
            controller: true,
            delete: true,
            drag_handle: true,
            device_identifier: true,
            connection_kind: true,
            device_status: true,
            last_connected: true,
            command_preview: true,
        }
    }
}

/// 控制器按钮的稳定标识（顺序即弹窗与面板的出厂顺序）。
pub const CONTROLLER_BUTTON_IDS: [&str; 9] = [
    "home",
    "back",
    "menu",
    "screenshot",
    "volumeUp",
    "volumeDown",
    "mute",
    "power",
    "recents",
];

pub const CONTROLLER_DOCK_LEFT: &str = "left";
pub const CONTROLLER_DOCK_RIGHT: &str = "right";
pub const CONTROLLER_DOCK_BOTTOM: &str = "bottom";

/// 悬浮控制器偏好（`controller` 段）。
///
/// `enabled` 的顺序就是面板按钮顺序，`disabled` 的顺序就是配置弹窗下半区的顺序。
/// 两者合起来应覆盖 [`CONTROLLER_BUTTON_IDS`]；归一化会补齐缺失项。
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ControllerPrefs {
    /// 连接后是否自动显示控制器；出厂关闭。
    #[serde(default, deserialize_with = "deserialize_lossy_bool")]
    pub auto_show: bool,
    /// 吸附位置："left" | "right" | "bottom"；出厂右。
    #[serde(
        default = "default_controller_dock",
        deserialize_with = "deserialize_controller_dock"
    )]
    pub dock: String,
    /// 已启用按钮（有顺序，决定面板顺序）。
    #[serde(
        default = "default_controller_enabled",
        deserialize_with = "deserialize_controller_buttons"
    )]
    pub enabled: Vec<String>,
    /// 未启用按钮（有顺序，决定配置弹窗下方顺序）。
    #[serde(
        default = "default_controller_disabled",
        deserialize_with = "deserialize_controller_buttons"
    )]
    pub disabled: Vec<String>,
}

fn default_controller_dock() -> String {
    CONTROLLER_DOCK_RIGHT.to_string()
}

fn default_controller_enabled() -> Vec<String> {
    CONTROLLER_BUTTON_IDS[..8]
        .iter()
        .map(|id| id.to_string())
        .collect()
}

fn default_controller_disabled() -> Vec<String> {
    vec!["recents".to_string()]
}

/// 吸附位置的宽容反序列化：只接受字符串，其它结构按出厂值（右）处理。
fn deserialize_controller_dock<'de, D>(deserializer: D) -> Result<String, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let raw = Option::<serde_json::Value>::deserialize(deserializer)?;
    Ok(match raw {
        Some(serde_json::Value::String(dock)) => dock,
        _ => default_controller_dock(),
    })
}

/// 按钮列表的宽容反序列化：只保留字符串项；整段非法时返回空数组，
/// 由 [`ControllerPrefs::normalize`] 按目录补齐。
fn deserialize_controller_buttons<'de, D>(deserializer: D) -> Result<Vec<String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let raw = Option::<serde_json::Value>::deserialize(deserializer)?;
    Ok(match raw {
        Some(serde_json::Value::Array(items)) => items
            .into_iter()
            .filter_map(|item| match item {
                serde_json::Value::String(id) => Some(id),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    })
}

impl Default for ControllerPrefs {
    fn default() -> Self {
        ControllerPrefs {
            auto_show: false,
            dock: default_controller_dock(),
            enabled: default_controller_enabled(),
            disabled: default_controller_disabled(),
        }
    }
}

impl ControllerPrefs {
    /// 加载 / 合并前归一化：未知按钮丢弃、重复去重、启用为空回退第一代八键、
    /// 缺失的已知按钮补进未启用区、非法吸附位置回退出厂值（右）。
    pub fn normalize(&mut self) {
        if !matches!(
            self.dock.as_str(),
            CONTROLLER_DOCK_LEFT | CONTROLLER_DOCK_RIGHT | CONTROLLER_DOCK_BOTTOM
        ) {
            self.dock = default_controller_dock();
        }

        let mut seen: HashSet<String> = HashSet::new();
        self.enabled.retain(|id| {
            CONTROLLER_BUTTON_IDS.contains(&id.as_str()) && seen.insert(id.clone())
        });
        if self.enabled.is_empty() {
            self.enabled = default_controller_enabled();
            seen = self.enabled.iter().cloned().collect();
        }

        self.disabled.retain(|id| {
            CONTROLLER_BUTTON_IDS.contains(&id.as_str())
                && !seen.contains(id)
                && seen.insert(id.clone())
        });
        for id in CONTROLLER_BUTTON_IDS {
            if seen.insert(id.to_string()) {
                self.disabled.push(id.to_string());
            }
        }
    }
}

/// 外观设置（`ui` 段）：界面语言、主题模式、主题色、界面缩放、
/// 设备显示模式（存储键沿用 `device_list_density`）、设备页入口显隐与两个字体字段。
///
/// 这些字段都是**用户偏好**，与 scrcpy 参数无关，故不落在 `defaults.*`；后端只做透明存取与降级，
/// 取值模型与生效方式归前端所有（与 8 组默认参数的分工一致）。
///
/// - `language`：`system` / `zh` / `en`；
/// - `theme`：`system` / `dark` / `light`；
/// - `accent`：`#RRGGBB`（前端把自定义 RGB 归一化成这一形状后再存，大小写不敏感）；
/// - `ui_scale`：`100` / `115` / `130` / `150`（整体缩放百分比；生效方式是前端的 WebView
///   缩放因子，后端不参与渲染，只存取与降级）；
/// - `device_page_controls`：设备页入口、设备卡片字段与底部命令条的显隐（`true` = 显示），出厂全部显示；
/// - `ui_font` / `code_font`：界面字体与代码字体的族名；`None` / 空值表示系统默认。
///
/// 未知取值一律退化为出厂默认 —— 与保留策略同一条哲学：手工改错一个字段不该让界面
/// 「变脸」到不可用。缺字段同样取出厂默认，老配置文件照常可读。
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Ui {
    /// "system" | "zh" | "en"
    #[serde(default = "default_language")]
    pub language: String,
    /// "system" | "dark" | "light"
    #[serde(default = "default_theme")]
    pub theme: String,
    /// 主题色，形如 "#6366f1"
    #[serde(default = "default_accent")]
    pub accent: String,
    /// 界面缩放百分比："100" | "115" | "130" | "150"
    #[serde(default = "default_ui_scale")]
    pub ui_scale: String,
    /// 设备显示模式（存储键沿用 `device_list_density`）："detailed" | "compact"；
    /// 界面分别称「详细模式」/「简洁模式」。
    #[serde(default = "default_device_list_density")]
    pub device_list_density: String,
    /// 设备页入口、设备卡片字段与底部命令条显隐；缺字段、坏项或整段非法一律按显示处理。
    #[serde(default, deserialize_with = "deserialize_device_page_controls")]
    pub device_page_controls: DevicePageControls,
    /// 界面字体族名；`None` 表示系统默认。
    ///
    /// 宽容读取：非字符串结构按 `None` 处理，避免手工改坏一个字段就让整份配置读不出来。
    #[serde(default, deserialize_with = "deserialize_optional_font")]
    pub ui_font: Option<String>,
    /// 代码字体族名；`None` 表示系统默认。
    #[serde(default, deserialize_with = "deserialize_optional_font")]
    pub code_font: Option<String>,
}

fn default_language() -> String {
    DEFAULT_LANGUAGE.to_string()
}

fn default_theme() -> String {
    DEFAULT_THEME.to_string()
}

fn default_accent() -> String {
    DEFAULT_ACCENT.to_string()
}

fn default_ui_scale() -> String {
    DEFAULT_UI_SCALE.to_string()
}

fn default_device_list_density() -> String {
    DEFAULT_DEVICE_DENSITY.to_string()
}

/// 设备页入口显隐的宽容反序列化：整段非对象按全显示；逐项只接受布尔，
/// 缺键、非布尔与未知键都退化为该项的出厂值 `true`，不影响其它配置字段。
fn deserialize_device_page_controls<'de, D>(
    deserializer: D,
) -> Result<DevicePageControls, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let raw = serde_json::Value::deserialize(deserializer)?;
    let mut out = DevicePageControls::default();
    if let serde_json::Value::Object(map) = raw {
        let read = |key: &str| match map.get(key) {
            Some(serde_json::Value::Bool(value)) => *value,
            _ => true,
        };
        out.connect_all = read("connectAll");
        out.disconnect_all = read("disconnectAll");
        out.sort = read("sort");
        out.display_mode = read("displayMode");
        out.app_list = read("appList");
        out.params = read("params");
        out.controller = read("controller");
        out.delete = read("delete");
        out.drag_handle = read("dragHandle");
        out.device_identifier = read("deviceIdentifier");
        out.connection_kind = read("connectionKind");
        out.device_status = read("deviceStatus");
        out.last_connected = read("lastConnected");
        out.command_preview = read("commandPreview");
    }
    Ok(out)
}

impl Default for Ui {
    fn default() -> Self {
        Ui {
            language: default_language(),
            theme: default_theme(),
            accent: default_accent(),
            ui_scale: default_ui_scale(),
            device_list_density: default_device_list_density(),
            device_page_controls: DevicePageControls::default(),
            ui_font: None,
            code_font: None,
        }
    }
}

impl Ui {
    /// 加载时归一化：未知语言退 `system`、未知主题退 `system`、非法主题色退默认；
    /// 合法主题色统一成小写，避免同一颜色因大小写不同被判成「不是预设」；
    /// 界面缩放不属于四档时退 `100`（不缩放）；
    /// 设备显示模式不属于两档时退 `detailed`；
    /// 设备页入口显隐已由反序列化器逐项兜底，不在此重复归一化；
    /// 两个字体字段去首尾空白，空值与含控制字符的取值按系统默认处理。
    pub fn normalize(&mut self) {
        if !matches!(
            self.language.as_str(),
            LANGUAGE_SYSTEM | LANGUAGE_ZH | LANGUAGE_EN
        ) {
            self.language = default_language();
        }
        if !matches!(self.theme.as_str(), THEME_SYSTEM | THEME_DARK | THEME_LIGHT) {
            self.theme = default_theme();
        }
        self.accent = normalize_hex(&self.accent).unwrap_or_else(default_accent);
        if !matches!(
            self.ui_scale.as_str(),
            UI_SCALE_100 | UI_SCALE_115 | UI_SCALE_130 | UI_SCALE_150
        ) {
            self.ui_scale = default_ui_scale();
        }
        if !matches!(
            self.device_list_density.as_str(),
            DEVICE_DENSITY_DETAILED | DEVICE_DENSITY_COMPACT
        ) {
            self.device_list_density = default_device_list_density();
        }
        self.ui_font = normalize_font(std::mem::take(&mut self.ui_font));
        self.code_font = normalize_font(std::mem::take(&mut self.code_font));
    }
}

/// 字体字段的宽容反序列化：字符串原样读入，其它结构按 `None`。
///
/// 与标量字段「未知取值退默认」同一口径：手工把字体字段写成数组 / 对象 / 数字，
/// 不该让整份配置读不出来。旧版 `ui.fonts` 数组不是这里的字段，会被 serde 忽略。
fn deserialize_optional_font<'de, D>(deserializer: D) -> Result<Option<String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let raw = serde_json::Value::deserialize(deserializer)?;
    Ok(match raw {
        serde_json::Value::String(name) => Some(name),
        _ => None,
    })
}

/// 字体字段归一化：去首尾空白；空值或含控制字符的取值按系统默认处理。
///
/// 不与当前枚举结果求交集：字体被卸载后保留族名，重装即恢复；CSS 会自动跳过不存在的族。
fn normalize_font(raw: Option<String>) -> Option<String> {
    let name = raw?.trim().to_string();
    if name.is_empty() || name.chars().any(char::is_control) {
        None
    } else {
        Some(name)
    }
}

/// 合法 `#RRGGBB` → 小写；其它形状（相对短写、缺 `#`、非十六进制）返回 `None`。
fn normalize_hex(raw: &str) -> Option<String> {
    let s = raw.trim();
    if s.len() != 7 || !s.starts_with('#') {
        return None;
    }
    if !s[1..].chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    Some(s.to_ascii_lowercase())
}

/// 托盘图标样式取值（自描述字符串）。
///
/// 本次只在 Windows 使用，但配置形状保持平台无关：macOS / Linux 后续接入时直接复用，
/// 不新增字段，也不迁移旧配置。
pub const TRAY_ICON_COLOR: &str = "color";
pub const TRAY_ICON_WHITE: &str = "white";
pub const TRAY_ICON_BLACK: &str = "black";

/// 出厂默认托盘图标：彩色（同一份资产在深色与浅色任务栏上都可辨认）。
pub const DEFAULT_TRAY_ICON: &str = TRAY_ICON_COLOR;

/// 托盘偏好（`tray` 段）：图标样式与关闭窗口时的行为。
///
/// 两项都是**用户偏好**，与 scrcpy 参数无关；后端只存取与降级。字段保持平台无关 ——
/// 非 Windows 平台不展示设置也不创建托盘，但读到同一份配置时照常按默认值处理。
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct TrayPrefs {
    /// "color" | "white" | "black"
    #[serde(
        default = "default_tray_icon",
        deserialize_with = "deserialize_tray_icon_style"
    )]
    pub icon_style: String,
    /// 关闭主窗口时是否收进托盘；出厂 `false`（与引入托盘前一致）。
    #[serde(default, deserialize_with = "deserialize_lossy_bool")]
    pub close_to_tray: bool,
}

fn default_tray_icon() -> String {
    DEFAULT_TRAY_ICON.to_string()
}

/// 图标样式的宽容反序列化：非字符串按出厂默认处理。
///
/// 与字体字段同一口径：手工把 `iconStyle` 写成数字 / 数组，不该让整份配置读不出来。
fn deserialize_tray_icon_style<'de, D>(deserializer: D) -> Result<String, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let raw = Option::<serde_json::Value>::deserialize(deserializer)?;
    Ok(match raw {
        Some(serde_json::Value::String(style)) => style,
        _ => default_tray_icon(),
    })
}

/// 关闭偏好的宽容反序列化：只有显式 `true` 才算开启，其它结构一律按 `false`。
fn deserialize_lossy_bool<'de, D>(deserializer: D) -> Result<bool, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let raw = Option::<serde_json::Value>::deserialize(deserializer)?;
    Ok(matches!(raw, Some(serde_json::Value::Bool(true))))
}

/// 上次端口的宽容反序列化：只接受 1..=65535 的数字或数字字符串，其它结构按无记录处理。
fn deserialize_lossy_port<'de, D>(deserializer: D) -> Result<Option<u16>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let raw = Option::<serde_json::Value>::deserialize(deserializer)?;
    Ok(match raw {
        Some(serde_json::Value::Number(value)) => value
            .as_u64()
            .and_then(|value| u16::try_from(value).ok())
            .filter(|port| *port != 0),
        Some(serde_json::Value::String(value)) => value
            .trim()
            .parse::<u16>()
            .ok()
            .filter(|port| *port != 0),
        _ => None,
    })
}

impl Default for TrayPrefs {
    fn default() -> Self {
        TrayPrefs {
            icon_style: default_tray_icon(),
            close_to_tray: false,
        }
    }
}

impl TrayPrefs {
    /// 加载时归一化：未知样式退彩色；关闭偏好已是布尔，无需额外处理。
    pub fn normalize(&mut self) {
        if !matches!(
            self.icon_style.as_str(),
            TRAY_ICON_COLOR | TRAY_ICON_WHITE | TRAY_ICON_BLACK
        ) {
            self.icon_style = default_tray_icon();
        }
    }
}

/// 锁定时机取值（自描述字符串）。
pub const LOCK_AFTER_NEVER: &str = "never";
pub const LOCK_AFTER_RESTART: &str = "restart";
pub const LOCK_AFTER_TRAY: &str = "tray";
pub const LOCK_AFTER_MINUTE_1: &str = "1m";
pub const LOCK_AFTER_MINUTE_5: &str = "5m";
pub const LOCK_AFTER_MINUTE_15: &str = "15m";
pub const LOCK_AFTER_MINUTE_30: &str = "30m";
pub const LOCK_AFTER_HOUR_1: &str = "1h";
pub const LOCK_AFTER_HOUR_4: &str = "4h";

/// 出厂默认锁定时机：从不锁定（密码只存储、不触发遮罩）。
pub const DEFAULT_LOCK_AFTER: &str = LOCK_AFTER_NEVER;

/// 访问密码（`access` 段）：加盐哈希与锁定时机。
///
/// 密码本体归前端所有：这里只存 `sha256(salt + 密码)` 的十六进制与随机盐，
/// 明文不落盘；两项缺一即视为未设置访问密码，避免半条记录留下一个永远验不过的密码。
/// 字段采用宽容读取 —— 手工把其中一项写成数字 / 数组时按未设置处理，不让整份配置读不出来。
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Access {
    pub password_hash: Option<String>,
    pub salt: Option<String>,
    /// "never" | "restart" | "tray" | "1m" | "5m" | "15m" | "30m" | "1h" | "4h"
    pub lock_after: String,
}

fn default_lock_after() -> String {
    DEFAULT_LOCK_AFTER.to_string()
}

impl Default for Access {
    fn default() -> Self {
        Access {
            password_hash: None,
            salt: None,
            lock_after: default_lock_after(),
        }
    }
}

impl Access {
    /// 加载 / 合并前归一化：未知时机退 `never`；哈希与盐去空白并统一小写；
    /// 两项缺一即整对清空（等价于未设置密码）。
    pub fn normalize(&mut self) {
        if !matches!(
            self.lock_after.as_str(),
            LOCK_AFTER_NEVER
                | LOCK_AFTER_RESTART
                | LOCK_AFTER_TRAY
                | LOCK_AFTER_MINUTE_1
                | LOCK_AFTER_MINUTE_5
                | LOCK_AFTER_MINUTE_15
                | LOCK_AFTER_MINUTE_30
                | LOCK_AFTER_HOUR_1
                | LOCK_AFTER_HOUR_4
        ) {
            self.lock_after = default_lock_after();
        }
        self.password_hash = normalize_access_secret(std::mem::take(&mut self.password_hash));
        self.salt = normalize_access_secret(std::mem::take(&mut self.salt));
        if !self.enabled() {
            self.password_hash = None;
            self.salt = None;
        }
    }

    /// 是否已设置访问密码（哈希与盐都在）。
    pub fn enabled(&self) -> bool {
        self.password_hash.is_some() && self.salt.is_some()
    }
}

fn normalize_access_secret(raw: Option<String>) -> Option<String> {
    let value = raw?.trim().to_ascii_lowercase();
    if value.is_empty() || value.chars().any(char::is_control) {
        None
    } else {
        Some(value)
    }
}

/// `access` 整段的宽容读取：节点不是对象、单项不是字符串都按默认值处理。
fn deserialize_access<'de, D>(deserializer: D) -> Result<Access, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let raw = serde_json::Value::deserialize(deserializer)?;
    Ok(access_from_value(raw))
}

fn access_from_value(raw: serde_json::Value) -> Access {
    let mut out = Access::default();
    let serde_json::Value::Object(map) = raw else {
        return out;
    };
    if let Some(serde_json::Value::String(value)) = map.get("passwordHash") {
        out.password_hash = Some(value.clone());
    }
    if let Some(serde_json::Value::String(value)) = map.get("salt") {
        out.salt = Some(value.clone());
    }
    if let Some(serde_json::Value::String(value)) = map.get("lockAfter") {
        out.lock_after = value.clone();
    }
    out.normalize();
    out
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ExternalControl {
    #[serde(default, deserialize_with = "deserialize_lossy_bool")]
    pub fuyu_enabled: bool,
    /// 上次成功监听的端口（后端维护，前端只读回传；`None` 表示尚无记录）。
    #[serde(
        default,
        deserialize_with = "deserialize_lossy_port",
        skip_serializing_if = "Option::is_none"
    )]
    pub last_port: Option<u16>,
}

impl Default for ExternalControl {
    fn default() -> Self {
        Self {
            fuyu_enabled: false,
            last_port: None,
        }
    }
}

/// 自动检查频率取值（自描述字符串，不用数字档位）。
pub const FREQ_LAUNCH: &str = "launch";
pub const FREQ_DAILY: &str = "daily";
pub const FREQ_WEEKLY: &str = "weekly";
pub const FREQ_MONTHLY: &str = "monthly";

/// 出厂默认检查频率：每次启动。
pub const DEFAULT_UPDATE_FREQUENCY: &str = FREQ_LAUNCH;

/// 更新检查偏好（`update` 段）：自动检查开关、频率与上次检查时间。
///
/// `last_checked_at` 是 Unix 毫秒；前端在每次检查结束（成功或失败）后经既有保存路径写入，
/// 后端只做透明存取。未知频率在加载时退「每次启动」—— 与保留策略同一条哲学。
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Update {
    /// 出厂关。
    #[serde(default)]
    pub auto_check: bool,
    /// "launch" | "daily" | "weekly" | "monthly"
    #[serde(default = "default_update_frequency")]
    pub frequency: String,
    /// 上次检查时间（Unix 毫秒）；`None` 表示从未检查。
    #[serde(default)]
    pub last_checked_at: Option<u64>,
}

fn default_update_frequency() -> String {
    DEFAULT_UPDATE_FREQUENCY.to_string()
}

impl Default for Update {
    fn default() -> Self {
        Update {
            auto_check: false,
            frequency: default_update_frequency(),
            last_checked_at: None,
        }
    }
}

impl Update {
    /// 加载时归一化：未知频率退「每次启动」；开关与时间原样保留。
    pub fn normalize(&mut self) {
        if !matches!(
            self.frequency.as_str(),
            FREQ_LAUNCH | FREQ_DAILY | FREQ_WEEKLY | FREQ_MONTHLY
        ) {
            self.frequency = default_update_frequency();
        }
    }
}

/// 主窗口上次退出时的普通几何（物理像素）。
///
/// 只记录非最大化、非最小化状态下的外框尺寸与位置；最大化状态不在这里表达。
/// 字段归后端所有（前端保存不参与合并），见 `merge_frontend_config`。
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct WindowGeometry {
    pub width: u32,
    pub height: u32,
    pub x: i32,
    pub y: i32,
}

/// 应用配置根对象。
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct AppConfig {
    /// 缺字段时按 0 读入，再由 [`load_config_from`] 补成当前 [`SCHEMA_VERSION`]
    /// —— 手工编辑过的配置文件少写一个字段不该让整个应用读不出配置。
    #[serde(default)]
    pub schema_version: u32,
    /// 自定义 scrcpy 运行环境目录（绝对路径）；缺省或空串表示使用约定目录。
    ///
    /// 不随 `schemaVersion` 分档：老配置无此字段时读成 `None`，行为与本字段引入前一致。
    #[serde(default)]
    pub scrcpy_dir: Option<String>,
    pub devices: Vec<Device>,
    /// 设备列表排序方式与手动顺序（缺字段时按手动排序 + 登记顺序）。
    #[serde(default)]
    pub device_list: DeviceList,
    /// 8 组默认参数（前端拥有字段模型；后端以 JSON 透明存储，便于前向兼容）。
    #[serde(default)]
    pub defaults: serde_json::Value,
    /// 设备覆盖表：`deviceId -> OverrideEntry`。
    #[serde(default)]
    pub overrides: HashMap<String, OverrideEntry>,
    /// 应用参数表：`package -> AppParamEntry`（按包名全局，删除设备不清理）。
    #[serde(default, deserialize_with = "deserialize_app_params")]
    pub app_params: HashMap<String, AppParamEntry>,
    /// 前端数据迁移标记（如 `inputModeDefaults`）：前端拥有，后端透明存储。
    /// 缺字段时读成空对象，老配置照常可读。
    #[serde(default = "empty_object")]
    pub migrations: serde_json::Value,
    /// 下载通道偏好。
    #[serde(default)]
    pub channels: Channels,
    /// 日志设置（保留策略）。缺字段时取出厂默认，老配置文件照常可读。
    #[serde(default)]
    pub logging: Logging,
    /// 外观设置（主题模式 / 主题色）。缺字段时取出厂默认，老配置文件照常可读。
    #[serde(default)]
    pub ui: Ui,
    /// 更新检查偏好。缺字段时取出厂默认，老配置文件照常可读。
    #[serde(default)]
    pub update: Update,
    /// 托盘偏好。缺字段时取出厂默认；本次只有 Windows 使用，但配置形状保持平台无关。
    #[serde(default)]
    pub tray: TrayPrefs,
    /// 访问密码与锁定时机。缺字段或结构不合法时按未设置密码 + 从不锁定处理。
    #[serde(default, deserialize_with = "deserialize_access")]
    pub access: Access,
    /// 外部控制偏好。缺字段或非法值时默认关闭。
    #[serde(default)]
    pub external_control: ExternalControl,
    /// 悬浮控制器偏好。缺字段或非法值时按出厂默认处理。
    #[serde(default)]
    pub controller: ControllerPrefs,
    /// 主窗口上次退出时的普通几何。缺字段时按「无保存几何」处理，首次启动仍用默认尺寸。
    #[serde(default)]
    pub window: Option<WindowGeometry>,
}

/// 兜底默认值与 [`AppConfig::fresh`] 保持一致：`main.rs` 在配置真的读不出来时
/// 用 `unwrap_or_default()` 起一个可用状态，不该在那里拿到 `schemaVersion = 0`。
impl Default for AppConfig {
    fn default() -> Self {
        AppConfig::fresh()
    }
}

impl AppConfig {
    pub fn fresh() -> Self {
        AppConfig {
            schema_version: SCHEMA_VERSION,
            scrcpy_dir: None,
            devices: Vec::new(),
            device_list: DeviceList::default(),
            defaults: serde_json::Value::Null,
            overrides: HashMap::new(),
            app_params: HashMap::new(),
            migrations: empty_object(),
            channels: Channels::default(),
            logging: Logging::default(),
            ui: Ui::default(),
            update: Update::default(),
            tray: TrayPrefs::default(),
            access: Access::default(),
            external_control: ExternalControl::default(),
            controller: ControllerPrefs::default(),
            window: None,
        }
    }

    /// 新增或更新一台设备，返回其 id（tasks 5.3）。
    ///
    /// - `id` 为空 → 新增（后端分配 id，前端不需要自己造）；
    /// - `id` 非空 → 更新既有设备；找不到即报错（不静默变成新增，否则前端 id 传错会凭空多一台）。
    ///
    /// 校验先于修改：出错时调用方持有的配置不会处于半改状态。
    pub fn upsert_device(&mut self, device: Device) -> Result<String, String> {
        let mut device = device;
        device.normalize();
        device.validate()?;

        // 连接标识（能确定时）必须唯一：同一条 serial / IP:端口 登记两次只会互相打架。
        // 标识未知（USB 未探测到 serial）时不去重，否则多台待识别设备无法并存。
        let conn = device.connection_id();
        if !conn.is_empty()
            && self
                .devices
                .iter()
                .any(|d| d.id != device.id && d.connection_id() == conn)
        {
            return Err(format!("连接标识 {} 已被其他设备使用", conn));
        }

        if device.id.is_empty() {
            // 新设备的时间只能由会话启动路径产生：入参里带了也不认。
            device.last_session_started_at = None;
            device.id = new_device_id();
            let id = device.id.clone();
            self.devices.push(device);
            self.device_list.manual_order.push(id.clone());
            return Ok(id);
        }

        let idx = self
            .devices
            .iter()
            .position(|d| d.id == device.id)
            .ok_or_else(|| "设备不存在".to_string())?;
        let id = device.id.clone();
        // 后端拥有该字段：整对象回传不得改写它。
        device.last_session_started_at = self.devices[idx].last_session_started_at;
        self.devices[idx] = device;
        // 兼容手工编辑过的配置：顺序里缺这一项时补到末尾（正常路径不会走到）。
        if !self.device_list.manual_order.contains(&id) {
            self.device_list.manual_order.push(id.clone());
        }
        Ok(id)
    }

    /// 应用参数归一化：丢弃空包名、非对象取值与空取值，坏节点不影响整份配置。
    fn normalize_app_params(&mut self) {
        self.app_params.retain(|package, entry| {
            entry.normalize();
            !package.trim().is_empty() && !entry.is_empty()
        });
    }

    /// 删除设备：别名映射、参数覆盖、覆盖启停开关与手动顺序成员一并清除。
    ///
    /// 覆盖表必须一起删：留下孤儿覆盖后，设备 id 万一被复用，旧覆盖会毫无征兆地生效。
    /// 返回该设备是否存在（供命令层区分「删了」与「本来就没有」）。
    pub fn remove_device(&mut self, id: &str) -> bool {
        let before = self.devices.len();
        self.devices.retain(|d| d.id != id);
        self.overrides.remove(id);
        self.device_list.manual_order.retain(|x| x != id);
        self.devices.len() != before
    }

    /// 切换排序方式；未知取值不落盘。
    pub fn set_sort_mode(&mut self, mode: &str) -> Result<(), String> {
        if !matches!(
            mode,
            SORT_MANUAL | SORT_STATUS | SORT_NAME | SORT_LAST_CONNECTED
        ) {
            return Err(format!("排序方式不合法：{mode}"));
        }
        self.device_list.sort_mode = mode.to_string();
        Ok(())
    }

    /// 设置某种自动排序的升降序；手动模式没有方向，未知取值不落盘。
    pub fn set_sort_direction(&mut self, mode: &str, direction: &str) -> Result<(), String> {
        if !matches!(direction, SORT_ASC | SORT_DESC) {
            return Err(format!("排序方向不合法：{direction}"));
        }
        let slot = match mode {
            SORT_STATUS => &mut self.device_list.directions.status,
            SORT_NAME => &mut self.device_list.directions.name,
            SORT_LAST_CONNECTED => &mut self.device_list.directions.last_connected,
            _ => return Err("手动排序没有升降序".to_string()),
        };
        *slot = direction.to_string();
        Ok(())
    }

    /// 用拖放后的完整排列替换手动顺序，并切到手动模式。
    ///
    /// 只接受与当前设备集合**完全一致**的排列（不重复、不遗漏、不含未知 id）：
    /// 成员在拖动期间变化时宁可直接拒绝，也不猜用户想把它放到哪。
    pub fn reorder_devices(&mut self, ordered: &[String]) -> Result<(), String> {
        if ordered.len() != self.devices.len() {
            return Err("设备列表已变化，请重试".to_string());
        }
        let mut seen = std::collections::HashSet::new();
        for id in ordered {
            if !seen.insert(id) || !self.devices.iter().any(|d| &d.id == id) {
                return Err("设备列表已变化，请重试".to_string());
            }
        }
        self.device_list.manual_order = ordered.to_vec();
        self.device_list.sort_mode = SORT_MANUAL.to_string();
        Ok(())
    }

    /// 设备数据域（设备记录、排序方式、升降序与手动顺序，不含修订号）是否等价。
    pub fn device_domain_eq(&self, other: &AppConfig) -> bool {
        self.devices == other.devices
            && self.device_list.sort_mode == other.device_list.sort_mode
            && self.device_list.directions == other.device_list.directions
            && self.device_list.manual_order == other.device_list.manual_order
    }

    /// 设备列表快照（命令回执与状态事件共用）。
    pub fn device_list_snapshot(&self) -> (Vec<Device>, DeviceList) {
        (self.devices.clone(), self.device_list.clone())
    }
}

/// 新设备 id：时间戳 + 进程内序号，不为此引入 uuid 依赖（同一毫秒内连续新增也不会撞）。
fn new_device_id() -> String {
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    format!("dev-{}-{}", ms, SEQ.fetch_add(1, Ordering::Relaxed))
}

/// 应用数据目录名。spec 约定为 `%APPDATA%/FreeControl2`（不随 bundle identifier 变化）。
///
/// **刻意不跟着产品名改**：第一代的用户数据目录正是 `%APPDATA%/FreeControl`（WPF 版把扁平
/// 参数写在同一处的 `config.json`），占用那个名字会让两代互相覆盖配置 —— 两代交替打开时
/// 谁的设置都留不住。这个目录名因此兼作两代的隔离带：产品叫 FreeControl，数据目录仍叫
/// FreeControl2。等真有第三代或移动端产品时再统一另立新目录，不给这一轮再加一次搬迁。
pub const APP_DIR_NAME: &str = "FreeControl2";

/// 应用数据根目录：`%APPDATA%/FreeControl2`（design D7）。
///
/// 这里是**唯一**的数据根解析点：`config.json` 与 scrcpy 运行环境目录都挂在它下面，
/// 二者不会各自算出一个目录（tasks 3.1 要求「与配置的应用数据目录一致」）。
///
/// 不用 Tauri 的 `app_data_dir()`：它把 bundle identifier 当目录名用
/// （本工程即 `%APPDATA%/com.freecontrol`），与 spec 约定的目录名不符；
/// 改 identifier 也会顺带搬走用户数据。故以 `data_dir()`（Windows 下即 `%APPDATA%`）
/// 为基座拼固定目录名。
pub fn app_data_root(app: &AppHandle) -> Result<PathBuf, String> {
    let base = app.path().data_dir().map_err(|e| e.to_string())?;
    Ok(base.join(APP_DIR_NAME))
}

/// 配置文件在给定数据根下的路径（纯函数，便于用临时目录验证初始化与读写，tasks 5.1）。
pub fn config_path_in(root: &Path) -> PathBuf {
    root.join("config.json")
}

fn config_path(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(config_path_in(&app_data_root(app)?))
}

/// 从磁盘加载配置（应用数据根下的 `config.json`）。
pub fn load_config(app: &AppHandle) -> Result<AppConfig, String> {
    load_config_from(&config_path(app)?)
}

/// 从指定路径加载配置；文件不存在时按默认值初始化并立即落盘一次
/// （tasks 5.1 / design D7 Migration Plan）。
///
/// 8 组默认参数不在这里填：字段模型归前端所有（`src/lib/defaults.ts`），后端把 `defaults`
/// 当透明 JSON 存取；前端拿到空值后立即回写内置默认（`store.ts::initApp`），
/// 因此首次启动结束时盘上存的是完整默认参数，而不是一个空的 `null`。
/// 写坏 / 不兼容时的恢复方式也保持简单：删掉 `config.json` 即回到出厂默认。
pub fn load_config_from(path: &Path) -> Result<AppConfig, String> {
    if !path.exists() {
        let cfg = AppConfig::fresh();
        save_config_to(path, &cfg)?;
        return Ok(cfg);
    }
    let raw = fs::read_to_string(path).map_err(|e| e.to_string())?;
    let mut cfg: AppConfig = serde_json::from_str(&raw).map_err(|e| e.to_string())?;
    // 兼容：老文件缺 schemaVersion 时补默认值。
    if cfg.schema_version == 0 {
        cfg.schema_version = SCHEMA_VERSION;
    }
    // 外观设置归一化：未知主题 / 非法主题色退化为出厂默认（只影响这两个字段）。
    cfg.ui.normalize();
    // 更新检查偏好归一化：未知频率退「每次启动」。
    cfg.update.normalize();
    // 托盘偏好归一化：未知图标样式退彩色；关闭偏好已在反序列化时按 false 兜底。
    cfg.tray.normalize();
    // 访问密码归一化：未知时机退从不；哈希与盐缺一即整对清空。
    cfg.access.normalize();
    // 控制器偏好归一化：按钮目录补齐、未知项丢弃、吸附位置回退出厂值（右）。
    cfg.controller.normalize();
    // 设备排序偏好归一化：旧配置没有该段时按手动 + 登记顺序补齐。
    cfg.device_list.normalize(&cfg.devices);
    // 应用参数归一化：坏条目与空条目按「未设置」处理。
    cfg.normalize_app_params();
    Ok(cfg)
}

/// 应用数据根下的原子写入（命令层入口）。
///
/// 所有配置写入都走这里（前端保存、设备增删改、代理地址增删），因此写失败的日志也只在这里记一次 ——
/// 「界面说已保存、盘上却没变」这类问题，靠这一行才能定位（log-persistence tasks 5.4）。
pub fn save_config_to_disk(app: &AppHandle, cfg: &AppConfig) -> Result<(), String> {
    let result = config_path(app).and_then(|path| save_config_to(&path, cfg));
    if let Err(e) = &result {
        crate::logger::error("config", format!("写入配置失败：{e}"));
    }
    result
}

/// 原子写入（tasks 5.2）：唯一临时名 → `sync_all` → rename 覆盖，见 `fs_atomic`。
pub fn save_config_to(path: &Path, cfg: &AppConfig) -> Result<(), String> {
    let bytes = serde_json::to_vec_pretty(cfg).map_err(|e| e.to_string())?;
    crate::fs_atomic::write_atomic(path, &bytes, None)
}

/// 写配置的临时文件名前缀（仅测试构造残留文件用）。
#[cfg(test)]
pub const TMP_PREFIX: &str = "config.json.";

/// 启动时清理上次运行残留的临时文件（tasks 5.2：被强杀后不留垃圾）。
///
/// 只删 `config.json.<...>.tmp` 形状的文件，配置文件本身与其它文件不受影响。
pub fn cleanup_stale_tmp(root: &Path) {
    crate::fs_atomic::cleanup_stale(root, "config.json");
}

/// 在同一把它们都写进配置文件的地方，持锁完成「读最新 → 改副本 → 落盘 → 回填」。
///
/// 克隆后立刻放锁的旧写法会让两次保存互相覆盖（后写者用旧副本盖掉先写者的改动），
/// 而原子 rename 只保证文件不损坏。这里不执行 adb / 进程 / 事件 / 会话锁操作。
///
/// 设备数据域真的变化时递增修订号：前端据此拒绝迟到的旧设备快照。
pub(crate) fn update_config_file<F, E>(
    app: &AppHandle,
    state: &AppState,
    mutate: F,
    on_save_error: impl Fn(String) -> E,
) -> Result<AppConfig, E>
where
    F: FnOnce(&mut AppConfig) -> Result<(), E>,
{
    let path = config_path(app).map_err(&on_save_error)?;
    update_config_at(&path, &state.config, mutate, on_save_error)
}

/// 记录本次成功监听的端口；端口不是设备域数据，不递增设备修订号。
pub(crate) fn remember_local_control_port(app: &AppHandle, port: u16) {
    if port == 0 {
        return;
    }
    let state = app.state::<AppState>();
    if state.config.lock().unwrap().external_control.last_port == Some(port) {
        return;
    }
    let result = update_config_file(
        app,
        &state,
        |config| {
            config.external_control.last_port = Some(port);
            Ok::<(), String>(())
        },
        |error| error,
    );
    if let Err(error) = result {
        crate::logger::warn("config", format!("保存本地服务端口失败：{error}"));
    }
}

/// 事务内核（可脱离 Tauri 测试）：同一把锁内读最新值、改副本、落盘、回填。
pub(crate) fn update_config_at<F, E>(
    path: &Path,
    config: &std::sync::Mutex<AppConfig>,
    mutate: F,
    on_save_error: impl Fn(String) -> E,
) -> Result<AppConfig, E>
where
    F: FnOnce(&mut AppConfig) -> Result<(), E>,
{
    let mut guard = config.lock().unwrap();
    let mut candidate = guard.clone();
    mutate(&mut candidate)?;
    if !guard.device_domain_eq(&candidate) {
        candidate.device_list.revision = guard.device_list.revision.saturating_add(1);
    }
    save_config_to(path, &candidate).map_err(on_save_error)?;
    *guard = candidate.clone();
    Ok(candidate)
}

/// 合并前端保存的配置：只接受前端拥有的字段，其余以后端最新值（`latest`）为准。
fn merge_frontend_config(latest: &AppConfig, mut incoming: AppConfig) -> AppConfig {
    let mut merged = latest.clone();
    merged.defaults = incoming.defaults;
    merged.overrides = incoming
        .overrides
        .into_iter()
        .filter(|(id, _)| merged.devices.iter().any(|d| &d.id == id))
        .collect();
    // 应用参数按包名全局，与设备无关：整份由前端副本覆盖（不随设备增删变化）。
    merged.app_params = incoming.app_params;
    merged.normalize_app_params();
    // 前端拥有的迁移标记与 defaults 同等对待：整份由前端副本覆盖。
    merged.migrations = incoming.migrations;
    merged.ui = incoming.ui;
    merged.logging = incoming.logging;
    merged.update = incoming.update;
    // 前端写入的托盘偏好照常合并；落盘前再归一化一次，防止手工调用命令写入未知样式。
    incoming.tray.normalize();
    merged.tray = incoming.tray;
    // 访问密码由前端拥有：整段取前端副本，落盘前再归一化一次。
    incoming.access.normalize();
    merged.access = incoming.access;
    let last_port = merged.external_control.last_port;
    merged.external_control = incoming.external_control;
    merged.external_control.last_port = last_port;
    // 控制器偏好由前端拥有：整段取前端副本，落盘前再归一化一次。
    incoming.controller.normalize();
    merged.controller = incoming.controller;
    merged
}

// ── Tauri 命令 ─────────────────────────────────────────────

/// 把所有前端触发的配置写入串行化：tokio 的 Mutex 是公平 FIFO，保证阻塞线程池不会把
/// 「先到先写」的顺序重排。后台写入（serial 补全、端口记录）仍走既有配置锁，不参与此门。
pub(crate) async fn with_config_write<T, E, F>(task: F) -> Result<T, E>
where
    T: Send + 'static,
    E: From<String> + Send + 'static,
    F: FnOnce() -> Result<T, E> + Send + 'static,
{
    static GATE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    let _gate = GATE.lock().await;
    crate::download::run_blocking(task).await
}

#[tauri::command]
pub fn get_config(state: State<'_, AppState>) -> AppConfig {
    state.config.lock().unwrap().clone()
}

#[tauri::command]
pub async fn save_config(app: AppHandle, config: AppConfig) -> Result<(), String> {
    // 前端只拥有这些字段；设备记录、排序偏好、通道、目录与 schema 一律以后端最新值为准。
    // 否则一次去抖保存（可能仍带着旧的设备快照）会把刚保存的排序、时间或删除写回来。
    let retention = config.logging.retention_days();
    let handle = app.clone();
    let fuyu_enabled = with_config_write(move || {
        let state = handle.state::<AppState>();
        let mut guard = state.config.lock().unwrap();
        let merged = merge_frontend_config(&guard, config);
        let fuyu_enabled = merged.external_control.fuyu_enabled;
        // 设备域未变，修订号保持不变；先落盘再改内存。
        save_config_to_disk(&handle, &merged)?;
        *guard = merged;
        Ok::<bool, String>(fuyu_enabled)
    })
    .await?;
    // 日志保留策略随配置一起落盘，改完立即按新策略清理一次（tasks 4.2 / design D7）：
    // 放在这里而不是另开一条命令，是为了让前端不需要第二条保存通道，
    // 也就不会出现「界面改了、后端不知道」的空档。值没变时 `set_retention` 自己会跳过。
    crate::logger::set_retention(retention);
    let runtime = app
        .state::<crate::local_control::LocalControlRuntime>()
        .inner()
        .clone();
    let _ = tauri::async_runtime::spawn(async move {
        runtime.reconcile(fuyu_enabled).await;
    });
    // 控制器偏好可能变化（自动显示 / 吸附位置 / 按钮顺序），按新配置收敛窗口。
    // 命令已改为 async，这里不再占着事件循环。
    crate::controller::request_reconcile(&app);
    Ok(())
}

#[cfg(test)]
mod tests {
    //! 配置持久化的可验证部分（tasks 5.1–5.4）。
    //!
    //! 路径与读写都以「数据根目录」为参数（`config_path_in` / `load_config_from` /
    //! `save_config_to`），因此这些用例全程只碰临时目录，不会动用户真实的 `config.json`。

    use super::*;
    use std::sync::Arc;
    use std::thread;

    fn unique_temp_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!(
            "fcn-config-{}-{}-{}",
            tag,
            std::process::id(),
            nanos
        ))
    }

    fn usb(id: &str, alias: &str, serial: &str) -> Device {
        Device {
            id: id.to_string(),
            alias: alias.to_string(),
            kind: KIND_USB.to_string(),
            serial: serial.to_string(),
            ip: String::new(),
            port: 0,
            last_session_started_at: None,
        }
    }

    fn wifi(id: &str, alias: &str, ip: &str, port: u16) -> Device {
        Device {
            id: id.to_string(),
            alias: alias.to_string(),
            kind: KIND_WIFI.to_string(),
            serial: String::new(),
            ip: ip.to_string(),
            port,
            last_session_started_at: None,
        }
    }

    fn leftover_tmp_files(dir: &Path) -> Vec<String> {
        fs::read_dir(dir)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().to_string())
            .filter(|n| n.ends_with(".tmp"))
            .collect()
    }

    // ── tasks 5.1：初始化与 schemaVersion ─────────────────────

    #[test]
    fn missing_file_is_initialized_and_written() {
        let dir = unique_temp_dir("init");
        let path = config_path_in(&dir);
        assert!(!path.exists());

        let cfg = load_config_from(&path).unwrap();

        // 文件不存在 → 按默认值初始化并落盘一次。
        assert!(path.exists(), "配置文件应被创建");
        assert_eq!(cfg.schema_version, SCHEMA_VERSION);
        assert!(cfg.devices.is_empty());
        assert!(cfg.overrides.is_empty());
        // 出厂默认代理地址随首次创建写入（design D9）：两条、顺序固定。
        assert_eq!(cfg.channels.proxies, DEFAULT_PROXIES.to_vec());

        // 盘上确实带 schemaVersion 字段（而不是只在内存里）。
        let raw = fs::read_to_string(&path).unwrap();
        assert!(raw.contains("\"schemaVersion\""));
        assert!(raw.contains(&SCHEMA_VERSION.to_string()));

        // 再读一次读到的是同一份默认值（不是反复初始化）。
        assert_eq!(
            load_config_from(&path).unwrap().schema_version,
            SCHEMA_VERSION
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_schema_version_is_filled_on_load() {
        let dir = unique_temp_dir("schema");
        fs::create_dir_all(&dir).unwrap();
        let path = config_path_in(&dir);
        // 老文件（无 schemaVersion）：读进来时补上默认值，不因缺字段而失败。
        fs::write(
            &path,
            br#"{"devices":[],"defaults":null,"overrides":{},"channels":{"proxies":[]}}"#,
        )
        .unwrap();

        let cfg = load_config_from(&path).unwrap();

        assert_eq!(cfg.schema_version, SCHEMA_VERSION);
        // 老配置没有 `scrcpyDir`：读成 None，继续使用约定目录。
        assert_eq!(cfg.scrcpy_dir, None);
        // 老配置没有 `window`：读成 None，本次仍以默认尺寸启动。
        assert_eq!(cfg.window, None);
        let _ = fs::remove_dir_all(&dir);
    }

    // ── 日志保留策略（log-persistence tasks 4.1）────────────────

    #[test]
    fn logging_defaults_to_seven_days_when_field_absent() {
        let dir = unique_temp_dir("logging-default");
        fs::create_dir_all(&dir).unwrap();
        let path = config_path_in(&dir);
        // 老文件（无 logging 字段）：按出厂默认 7 天处理，其余字段照常读出。
        fs::write(
            &path,
            br#"{"devices":[],"defaults":null,"overrides":{},"channels":{"proxies":["https://x.example/"]}}"#,
        )
        .unwrap();

        let cfg = load_config_from(&path).unwrap();

        assert_eq!(cfg.logging.retention, RETENTION_7D);
        assert_eq!(cfg.logging.retention_days(), Some(DEFAULT_RETENTION_DAYS));
        assert_eq!(cfg.channels.proxies, vec!["https://x.example/".to_string()]);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn logging_retention_maps_values_and_unknown_falls_back() {
        let days = |v: &str| {
            Logging {
                retention: v.to_string(),
            }
            .retention_days()
        };

        assert_eq!(days(RETENTION_7D), Some(7));
        assert_eq!(days(RETENTION_30D), Some(30));
        assert_eq!(days(RETENTION_FOREVER), None);
        // 手工改错一个字段不该变成「日志全被删掉」或「再也不清理」
        assert_eq!(days("3d"), Some(DEFAULT_RETENTION_DAYS));
        assert_eq!(days(""), Some(DEFAULT_RETENTION_DAYS));
        assert_eq!(
            Logging::default().retention_days(),
            Some(DEFAULT_RETENTION_DAYS)
        );
    }

    #[test]
    fn logging_retention_round_trips_through_the_file() {
        let dir = unique_temp_dir("logging-round");
        let path = config_path_in(&dir);
        let mut cfg = load_config_from(&path).unwrap();
        cfg.logging.retention = RETENTION_FOREVER.to_string();
        save_config_to(&path, &cfg).unwrap();

        assert_eq!(
            load_config_from(&path).unwrap().logging.retention_days(),
            None
        );
        let _ = fs::remove_dir_all(&dir);
    }

    // ── 外观偏好（add-appearance-settings tasks 2.1）─────────────

    #[test]
    fn ui_defaults_when_field_absent() {
        let dir = unique_temp_dir("ui-default");
        fs::create_dir_all(&dir).unwrap();
        let path = config_path_in(&dir);
        // 老文件（无 ui 字段）：按出厂默认「跟随系统语言 + 跟随系统主题 + indigo」处理，其余字段照常读出。
        fs::write(
            &path,
            br#"{"devices":[],"defaults":null,"overrides":{},"channels":{"proxies":[]}}"#,
        )
        .unwrap();

        let cfg = load_config_from(&path).unwrap();

        assert_eq!(cfg.ui.language, DEFAULT_LANGUAGE);
        assert_eq!(cfg.ui.theme, THEME_SYSTEM);
        assert_eq!(cfg.ui.accent, DEFAULT_ACCENT);
        assert_eq!(
            cfg.ui.ui_scale, DEFAULT_UI_SCALE,
            "缺界面缩放字段应按 100% 处理"
        );
        assert!(
            cfg.ui.ui_font.is_none() && cfg.ui.code_font.is_none(),
            "缺字体字段应按系统默认处理"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn ui_unknown_values_fall_back() {
        let dir = unique_temp_dir("ui-fallback");
        fs::create_dir_all(&dir).unwrap();
        let path = config_path_in(&dir);
        fs::write(
            &path,
            br##"{"devices":[],"defaults":null,"overrides":{},"channels":{"proxies":[]},"ui":{"language":"fr","theme":"sepia","accent":"red","uiScale":"200"}}"##,
        )
        .unwrap();

        let cfg = load_config_from(&path).unwrap();

        // 手工改错四个字段只影响它们自己：语言回「跟随系统」、主题回「跟随系统」、
        // 主题色回 indigo、界面缩放回 100%。
        assert_eq!(cfg.ui.language, DEFAULT_LANGUAGE);
        assert_eq!(cfg.ui.theme, THEME_SYSTEM);
        assert_eq!(cfg.ui.accent, DEFAULT_ACCENT);
        assert_eq!(cfg.ui.ui_scale, DEFAULT_UI_SCALE);
        assert!(cfg.ui.ui_font.is_none() && cfg.ui.code_font.is_none());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn ui_accent_is_normalized_to_lowercase_and_round_trips() {
        let dir = unique_temp_dir("ui-round");
        let path = config_path_in(&dir);
        let mut cfg = load_config_from(&path).unwrap();
        cfg.ui.language = LANGUAGE_EN.to_string();
        cfg.ui.theme = THEME_LIGHT.to_string();
        cfg.ui.accent = "#ABCDEF".to_string();
        cfg.ui.ui_scale = UI_SCALE_130.to_string();
        cfg.ui.ui_font = Some("Alibaba PuHuiTi 3.0".to_string());
        cfg.ui.code_font = Some("Cascadia Mono".to_string());
        save_config_to(&path, &cfg).unwrap();

        let loaded = load_config_from(&path).unwrap();
        assert_eq!(loaded.ui.language, LANGUAGE_EN);
        assert_eq!(loaded.ui.theme, THEME_LIGHT);
        // 大小写归一：同一颜色不会因写法不同被判成「不是预设」。
        assert_eq!(loaded.ui.accent, "#abcdef");
        assert_eq!(loaded.ui.ui_scale, UI_SCALE_130);
        assert_eq!(loaded.ui.ui_font.as_deref(), Some("Alibaba PuHuiTi 3.0"));
        assert_eq!(loaded.ui.code_font.as_deref(), Some("Cascadia Mono"));

        // 落盘结构里带 ui 段（不是只在内存里）。
        let raw = fs::read_to_string(&path).unwrap();
        assert!(raw.contains("\"ui\""));
        assert!(raw.contains("\"language\""));
        assert!(raw.contains("\"theme\""));
        assert!(raw.contains("\"accent\""));
        assert!(raw.contains("\"uiScale\""));
        assert!(raw.contains("\"uiFont\""));
        assert!(raw.contains("\"codeFont\""));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn ui_font_fields_invalid_structure_falls_back() {
        let dir = unique_temp_dir("ui-fonts-invalid");
        fs::create_dir_all(&dir).unwrap();
        let path = config_path_in(&dir);
        // 两个字体字段被写成数字 / 数组：各自按 None 处理，其余字段照常读出。
        fs::write(
            &path,
            br##"{"devices":[],"defaults":null,"overrides":{},"channels":{"proxies":[]},"ui":{"language":"en","theme":"dark","accent":"#123456","uiFont":123,"codeFont":["Arial"]}}"##,
        )
        .unwrap();

        let cfg = load_config_from(&path).unwrap();

        assert!(cfg.ui.ui_font.is_none());
        assert!(cfg.ui.code_font.is_none());
        assert_eq!(cfg.ui.language, LANGUAGE_EN);
        assert_eq!(cfg.ui.theme, THEME_DARK);
        assert_eq!(cfg.ui.accent, "#123456");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn ui_old_fonts_array_is_ignored() {
        let dir = unique_temp_dir("ui-fonts-old");
        fs::create_dir_all(&dir).unwrap();
        let path = config_path_in(&dir);
        // 旧的 ui.fonts 数组从未随版本发布：不映射到两个新字段，其余配置照常读出。
        fs::write(
            &path,
            br##"{"devices":[],"defaults":null,"overrides":{},"channels":{"proxies":[]},"ui":{"language":"en","theme":"dark","accent":"#123456","fonts":["Arial","Consolas"]}}"##,
        )
        .unwrap();

        let cfg = load_config_from(&path).unwrap();

        assert!(cfg.ui.ui_font.is_none());
        assert!(cfg.ui.code_font.is_none());
        assert_eq!(cfg.ui.language, LANGUAGE_EN);
        assert_eq!(cfg.ui.accent, "#123456");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn ui_font_fields_trim_and_normalize() {
        let dir = unique_temp_dir("ui-fonts-normalize");
        fs::create_dir_all(&dir).unwrap();
        let path = config_path_in(&dir);
        fs::write(
            &path,
            br##"{"devices":[],"defaults":null,"overrides":{},"channels":{"proxies":[]},"ui":{"uiFont":"  Arial  ","codeFont":"   "}}"##,
        )
        .unwrap();

        let cfg = load_config_from(&path).unwrap();
        assert_eq!(cfg.ui.ui_font.as_deref(), Some("Arial"));
        assert!(cfg.ui.code_font.is_none());

        // 控制字符整条按系统默认处理；合法值去首尾空白。
        let mut ui = Ui {
            language: LANGUAGE_SYSTEM.to_string(),
            theme: THEME_SYSTEM.to_string(),
            accent: DEFAULT_ACCENT.to_string(),
            ui_scale: DEFAULT_UI_SCALE.to_string(),
            device_list_density: DEFAULT_DEVICE_DENSITY.to_string(),
            device_page_controls: DevicePageControls::default(),
            ui_font: Some("阿里\n巴巴".to_string()),
            code_font: Some("  Cascadia Mono  ".to_string()),
        };
        ui.normalize();
        assert!(ui.ui_font.is_none());
        assert_eq!(ui.code_font.as_deref(), Some("Cascadia Mono"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn ui_font_fields_unknown_family_is_preserved() {
        let mut ui = Ui {
            language: LANGUAGE_SYSTEM.to_string(),
            theme: THEME_SYSTEM.to_string(),
            accent: DEFAULT_ACCENT.to_string(),
            ui_scale: DEFAULT_UI_SCALE.to_string(),
            device_list_density: DEFAULT_DEVICE_DENSITY.to_string(),
            device_page_controls: DevicePageControls::default(),
            ui_font: Some("已卸载的字体".to_string()),
            code_font: Some("Arial".to_string()),
        };
        ui.normalize();
        // 归一化不查本机安装情况：已卸载 / 未知族名保留，由 CSS 跳过。
        assert_eq!(ui.ui_font.as_deref(), Some("已卸载的字体"));
        assert_eq!(ui.code_font.as_deref(), Some("Arial"));
    }

    #[test]
    fn ui_normalize_keeps_valid_values_and_rejects_malformed_hex() {
        let mut ui = Ui {
            language: LANGUAGE_ZH.to_string(),
            theme: THEME_DARK.to_string(),
            accent: "#3B82F6".to_string(),
            ui_scale: DEFAULT_UI_SCALE.to_string(),
            device_list_density: DEFAULT_DEVICE_DENSITY.to_string(),
            device_page_controls: DevicePageControls::default(),
            ui_font: None,
            code_font: None,
        };
        ui.normalize();
        assert_eq!(ui.language, LANGUAGE_ZH);
        assert_eq!(ui.theme, THEME_DARK);
        assert_eq!(ui.accent, "#3b82f6");

        for bad in ["#12345", "6366f1", "#gggggg", "", "#1234567", " #6366f1x "] {
            let mut ui = Ui {
                language: LANGUAGE_SYSTEM.to_string(),
                theme: THEME_SYSTEM.to_string(),
                accent: bad.to_string(),
                ui_scale: DEFAULT_UI_SCALE.to_string(),
                device_list_density: DEFAULT_DEVICE_DENSITY.to_string(),
            device_page_controls: DevicePageControls::default(),
                ui_font: None,
                code_font: None,
            };
            ui.normalize();
            assert_eq!(ui.accent, DEFAULT_ACCENT, "accent {bad:?} 应退回默认");
        }
    }

    #[test]
    fn ui_normalize_unknown_language_falls_back_to_system() {
        let mut ui = Ui {
            language: "fr".to_string(),
            theme: THEME_SYSTEM.to_string(),
            accent: DEFAULT_ACCENT.to_string(),
            ui_scale: DEFAULT_UI_SCALE.to_string(),
            device_list_density: DEFAULT_DEVICE_DENSITY.to_string(),
            device_page_controls: DevicePageControls::default(),
            ui_font: None,
            code_font: None,
        };
        ui.normalize();
        assert_eq!(ui.language, DEFAULT_LANGUAGE);

        // 缺字段同样按出厂默认处理；合法值原样保留。
        let mut ui = Ui::default();
        ui.language = LANGUAGE_EN.to_string();
        ui.normalize();
        assert_eq!(ui.language, LANGUAGE_EN);
    }

    #[test]
    fn ui_device_density_defaults_to_detailed_and_rejects_unknown() {
        // 缺字段：serde 默认取 detailed。
        let ui: Ui = serde_json::from_str("{}").unwrap();
        assert_eq!(ui.device_list_density, DEVICE_DENSITY_DETAILED);

        // 非法取值：归一化退回 detailed。
        let mut ui = Ui::default();
        ui.device_list_density = "spacious".to_string();
        ui.normalize();
        assert_eq!(ui.device_list_density, DEVICE_DENSITY_DETAILED);

        // 合法取值：原样保留。
        ui.device_list_density = DEVICE_DENSITY_COMPACT.to_string();
        ui.normalize();
        assert_eq!(ui.device_list_density, DEVICE_DENSITY_COMPACT);
    }

    #[test]
    fn ui_device_page_controls_default_to_shown_and_tolerate_bad_values() {
        // 缺字段：全显示。
        let ui: Ui = serde_json::from_str("{}").unwrap();
        assert_eq!(ui.device_page_controls, DevicePageControls::default());

        // 部分字段：只读取布尔，缺键按显示。
        let ui: Ui = serde_json::from_str(
            r#"{"devicePageControls":{"connectAll":false,"sort":false,"delete":true}}"#,
        )
        .unwrap();
        assert!(!ui.device_page_controls.connect_all);
        assert!(!ui.device_page_controls.sort);
        assert!(ui.device_page_controls.delete);
        assert!(ui.device_page_controls.disconnect_all);
        assert!(ui.device_page_controls.display_mode);
        assert!(ui.device_page_controls.app_list);
        assert!(ui.device_page_controls.params);
        assert!(ui.device_page_controls.controller);
        assert!(ui.device_page_controls.drag_handle);
        assert!(ui.device_page_controls.device_identifier);
        assert!(ui.device_page_controls.connection_kind);
        assert!(ui.device_page_controls.device_status);
        assert!(ui.device_page_controls.last_connected);
        assert!(ui.device_page_controls.command_preview);

        // 整段非对象：全显示。
        let ui: Ui = serde_json::from_str(r#"{"devicePageControls":"hidden"}"#).unwrap();
        assert_eq!(ui.device_page_controls, DevicePageControls::default());

        // 单项非布尔：该项按显示，其余合法项照常读取。
        let ui: Ui = serde_json::from_str(
            r#"{"devicePageControls":{"delete":"no","displayMode":null,"appList":0,"params":false}}"#,
        )
        .unwrap();
        assert!(!ui.device_page_controls.params);
        assert!(ui.device_page_controls.delete);
        assert!(ui.device_page_controls.display_mode);
        assert!(ui.device_page_controls.app_list);

        // 未知键忽略。
        let ui: Ui =
            serde_json::from_str(r#"{"devicePageControls":{"unknown":false,"params":false}}"#)
                .unwrap();
        assert!(!ui.device_page_controls.params);
        assert!(ui.device_page_controls.connect_all);

        // 序列化键名为 camelCase，可往返。
        let mut controls = DevicePageControls::default();
        controls.params = false;
        controls.command_preview = false;
        let json = serde_json::to_value(controls).unwrap();
        assert_eq!(json["params"].as_bool(), Some(false));
        assert_eq!(json["commandPreview"].as_bool(), Some(false));
        assert!(json.get("appList").is_some());
        assert!(json.get("app_list").is_none());
        let back: DevicePageControls = serde_json::from_value(json).unwrap();
        assert_eq!(back, controls);
    }

    #[test]
    fn ui_device_page_controls_card_fields_are_additive_and_tolerant() {
        // 老配置只有旧的八个入口键：新增五个字段键按显示补齐。
        let legacy: Ui = serde_json::from_str(
            r#"{"devicePageControls":{"connectAll":false,"sort":false,"delete":true}}"#,
        )
        .unwrap();
        assert!(!legacy.device_page_controls.connect_all);
        assert!(!legacy.device_page_controls.sort);
        assert!(legacy.device_page_controls.delete);
        assert!(legacy.device_page_controls.drag_handle);
        assert!(legacy.device_page_controls.device_identifier);
        assert!(legacy.device_page_controls.connection_kind);
        assert!(legacy.device_page_controls.device_status);
        assert!(legacy.device_page_controls.last_connected);
        assert!(legacy.device_page_controls.command_preview);

        // 新键部分为 false：只影响对应字段，其余新键仍为显示。
        let ui: Ui = serde_json::from_str(
            r#"{"devicePageControls":{"dragHandle":false,"deviceIdentifier":false,"connectionKind":false,"deviceStatus":false,"lastConnected":false}}"#,
        )
        .unwrap();
        assert!(!ui.device_page_controls.drag_handle);
        assert!(!ui.device_page_controls.device_identifier);
        assert!(!ui.device_page_controls.connection_kind);
        assert!(!ui.device_page_controls.device_status);
        assert!(!ui.device_page_controls.last_connected);
        assert!(ui.device_page_controls.connect_all);
        assert!(ui.device_page_controls.delete);

        let partial: Ui = serde_json::from_str(
            r#"{"devicePageControls":{"dragHandle":false,"deviceIdentifier":"no","connectionKind":null,"deviceStatus":0,"lastConnected":false}}"#,
        )
        .unwrap();
        assert!(!partial.device_page_controls.drag_handle);
        assert!(!partial.device_page_controls.last_connected);
        assert!(partial.device_page_controls.device_identifier);
        assert!(partial.device_page_controls.connection_kind);
        assert!(partial.device_page_controls.device_status);

        // 整段非对象仍按全显示。
        let bad: Ui = serde_json::from_str(r#"{"devicePageControls":["dragHandle"]}"#).unwrap();
        assert_eq!(bad.device_page_controls, DevicePageControls::default());

        // 新键序列化为 camelCase，并可保存往返。
        let mut controls = DevicePageControls::default();
        controls.drag_handle = false;
        controls.device_identifier = false;
        controls.last_connected = false;
        controls.command_preview = false;
        let json = serde_json::to_value(controls).unwrap();
        assert_eq!(json["dragHandle"].as_bool(), Some(false));
        assert_eq!(json["deviceIdentifier"].as_bool(), Some(false));
        assert_eq!(json["lastConnected"].as_bool(), Some(false));
        assert_eq!(json["commandPreview"].as_bool(), Some(false));
        assert!(json.get("drag_handle").is_none());
        let back: DevicePageControls = serde_json::from_value(json).unwrap();
        assert_eq!(back, controls);
    }

    #[test]
    fn ui_device_page_controls_command_preview_is_additive_and_tolerant() {
        // 缺 commandPreview 键：按显示补齐。
        let legacy: Ui = serde_json::from_str(
            r#"{"devicePageControls":{"dragHandle":false,"lastConnected":false}}"#,
        )
        .unwrap();
        assert!(!legacy.device_page_controls.drag_handle);
        assert!(!legacy.device_page_controls.last_connected);
        assert!(legacy.device_page_controls.command_preview);

        // 显式 false：保留隐藏。
        let hidden: Ui = serde_json::from_str(r#"{"devicePageControls":{"commandPreview":false}}"#)
            .unwrap();
        assert!(!hidden.device_page_controls.command_preview);
        assert!(hidden.device_page_controls.params);

        // 非布尔：按显示处理，不影响其它项。
        let bad: Ui = serde_json::from_str(
            r#"{"devicePageControls":{"commandPreview":"no","params":false}}"#,
        )
        .unwrap();
        assert!(bad.device_page_controls.command_preview);
        assert!(!bad.device_page_controls.params);
    }

    // ── 更新检查偏好（add-app-self-update tasks 8.5）────────────

    #[test]
    fn update_prefs_default_when_field_absent() {
        let dir = unique_temp_dir("update-default");
        fs::create_dir_all(&dir).unwrap();
        let path = config_path_in(&dir);
        // 老文件（无 update 字段）：按出厂默认处理，其余字段照常读出。
        fs::write(
            &path,
            br#"{"devices":[],"defaults":null,"overrides":{},"channels":{"proxies":[]}}"#,
        )
        .unwrap();

        let cfg = load_config_from(&path).unwrap();

        assert!(!cfg.update.auto_check);
        assert_eq!(cfg.update.frequency, FREQ_LAUNCH);
        assert_eq!(cfg.update.last_checked_at, None);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn update_unknown_frequency_falls_back_and_round_trips() {
        let dir = unique_temp_dir("update-round");
        fs::create_dir_all(&dir).unwrap();
        let path = config_path_in(&dir);
        fs::write(
            &path,
            br#"{"devices":[],"defaults":null,"overrides":{},"channels":{"proxies":[]},"update":{"autoCheck":true,"frequency":"yearly","lastCheckedAt":1729340000123}}"#,
        )
        .unwrap();

        let mut cfg = load_config_from(&path).unwrap();
        assert!(cfg.update.auto_check);
        assert_eq!(cfg.update.frequency, FREQ_LAUNCH, "未知频率应退回每次启动");
        assert_eq!(cfg.update.last_checked_at, Some(1_729_340_000_123));

        cfg.update.frequency = FREQ_WEEKLY.to_string();
        save_config_to(&path, &cfg).unwrap();

        let loaded = load_config_from(&path).unwrap();
        assert_eq!(loaded.update.frequency, FREQ_WEEKLY);
        assert!(loaded.update.auto_check);
        assert_eq!(loaded.update.last_checked_at, Some(1_729_340_000_123));

        // 落盘结构里带 update 段（不是只在内存里）。
        let raw = fs::read_to_string(&path).unwrap();
        assert!(raw.contains("\"update\""));
        assert!(raw.contains("\"autoCheck\""));
        assert!(raw.contains("\"lastCheckedAt\""));
        let _ = fs::remove_dir_all(&dir);
    }

    // ── 访问密码（add-access-lock tasks 1.2）────────────────────

    #[test]
    fn access_defaults_when_field_absent() {
        let dir = unique_temp_dir("access-default");
        fs::create_dir_all(&dir).unwrap();
        let path = config_path_in(&dir);
        // 老配置（无 access 段）：按未设置密码 + 从不锁定处理，其余字段照常读出。
        fs::write(
            &path,
            br#"{"devices":[],"defaults":null,"overrides":{},"channels":{"proxies":[]}}"#,
        )
        .unwrap();

        let cfg = load_config_from(&path).unwrap();

        assert!(!cfg.access.enabled());
        assert_eq!(cfg.access.password_hash, None);
        assert_eq!(cfg.access.salt, None);
        assert_eq!(cfg.access.lock_after, LOCK_AFTER_NEVER);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn access_unknown_lock_after_falls_back_to_never() {
        let dir = unique_temp_dir("access-bad-mode");
        fs::create_dir_all(&dir).unwrap();
        let path = config_path_in(&dir);
        fs::write(
            &path,
            br#"{"devices":[],"defaults":null,"overrides":{},"channels":{"proxies":[]},"access":{"passwordHash":"aa","salt":"bb","lockAfter":"yearly"}}"#,
        )
        .unwrap();

        let cfg = load_config_from(&path).unwrap();

        assert!(cfg.access.enabled());
        assert_eq!(cfg.access.lock_after, LOCK_AFTER_NEVER);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn access_malformed_fields_read_as_disabled() {
        let disabled_cases: [&[u8]; 3] = [
            // 整段不是对象。
            br#"{"devices":[],"defaults":null,"overrides":{},"channels":{"proxies":[]},"access":[]}"#,
            br#"{"devices":[],"defaults":null,"overrides":{},"channels":{"proxies":[]},"access":"on"}"#,
            // 单项不是字符串。
            br#"{"devices":[],"defaults":null,"overrides":{},"channels":{"proxies":[]},"access":{"passwordHash":123,"salt":["s"]}}"#,
        ];
        for raw in disabled_cases {
            let dir = unique_temp_dir("access-bad");
            fs::create_dir_all(&dir).unwrap();
            let path = config_path_in(&dir);
            fs::write(&path, raw).unwrap();

            let cfg = load_config_from(&path).unwrap();

            assert!(!cfg.access.enabled(), "坏结构按未设置访问密码处理");
            assert_eq!(cfg.access.lock_after, LOCK_AFTER_NEVER);
            let _ = fs::remove_dir_all(&dir);
        }

        // 时机不是字符串：密码本身有效时保持启用，只有时机退从不。
        let dir = unique_temp_dir("access-bad-mode-type");
        fs::create_dir_all(&dir).unwrap();
        let path = config_path_in(&dir);
        fs::write(
            &path,
            br#"{"devices":[],"defaults":null,"overrides":{},"channels":{"proxies":[]},"access":{"passwordHash":"h","salt":"s","lockAfter":42}}"#,
        )
        .unwrap();
        let cfg = load_config_from(&path).unwrap();
        assert!(cfg.access.enabled(), "密码有效时不因时机类型不对而清除");
        assert_eq!(cfg.access.lock_after, LOCK_AFTER_NEVER);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn access_hash_without_salt_is_disabled_but_keeps_timing() {
        let dir = unique_temp_dir("access-half");
        fs::create_dir_all(&dir).unwrap();
        let path = config_path_in(&dir);
        fs::write(
            &path,
            br#"{"devices":[],"defaults":null,"overrides":{},"channels":{"proxies":[]},"access":{"passwordHash":"h","lockAfter":"tray"}}"#,
        )
        .unwrap();

        let cfg = load_config_from(&path).unwrap();

        assert!(!cfg.access.enabled(), "哈希缺盐等同未设置密码");
        assert_eq!(cfg.access.password_hash, None);
        assert_eq!(cfg.access.salt, None);
        assert_eq!(cfg.access.lock_after, LOCK_AFTER_TRAY, "时机仍可独立保存");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn access_round_trips_and_normalizes_to_lowercase() {
        let dir = unique_temp_dir("access-round");
        let path = config_path_in(&dir);
        let mut cfg = load_config_from(&path).unwrap();
        cfg.access = Access {
            password_hash: Some("ABCDEF".to_string()),
            salt: Some("0011".to_string()),
            lock_after: LOCK_AFTER_HOUR_4.to_string(),
        };
        save_config_to(&path, &cfg).unwrap();

        let loaded = load_config_from(&path).unwrap();

        assert!(loaded.access.enabled());
        assert_eq!(loaded.access.password_hash.as_deref(), Some("abcdef"));
        assert_eq!(loaded.access.salt.as_deref(), Some("0011"));
        assert_eq!(loaded.access.lock_after, LOCK_AFTER_HOUR_4);
        let raw = fs::read_to_string(&path).unwrap();
        assert!(raw.contains("\"access\""));
        assert!(raw.contains("\"passwordHash\""));
        assert!(raw.contains("\"lockAfter\""));
        let _ = fs::remove_dir_all(&dir);
    }

    // ── tasks 5.2：去抖 + 原子替换 ──────────────────────────────

    #[test]
    fn concurrent_saves_never_leave_a_corrupted_file() {
        let dir = unique_temp_dir("atomic");
        let path = Arc::new(config_path_in(&dir));

        // 并发写：唯一临时名保证任何一次 rename 出去的都是某次完整写入的结果。
        let mut handles = Vec::new();
        for i in 0..8 {
            let path = Arc::clone(&path);
            handles.push(thread::spawn(move || {
                let mut cfg = AppConfig::fresh();
                cfg.devices.push(usb(
                    &format!("dev-{}", i),
                    &format!("设备{}", i),
                    &format!("SERIAL{}", i),
                ));
                // 目标文件可能被另一次 rename 短暂占用而失败，属预期；关键是不产生损坏内容。
                let _ = save_config_to(&path, &cfg);
            }));
        }
        for h in handles {
            h.join().unwrap();
        }

        // 最终文件始终可解析，且恰好是「一台设备」的完整内容（不是两次写入的混合体）。
        let cfg = load_config_from(&path).unwrap();
        assert_eq!(cfg.devices.len(), 1);
        assert!(cfg.devices[0].alias.starts_with("设备"));
        assert!(cfg.devices[0].serial.starts_with("SERIAL"));
        assert!(leftover_tmp_files(&dir).is_empty(), "不应残留临时文件");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn stale_tmp_files_are_cleaned_without_touching_config() {
        let dir = unique_temp_dir("stale");
        fs::create_dir_all(&dir).unwrap();
        let path = config_path_in(&dir);
        save_config_to(&path, &AppConfig::fresh()).unwrap();
        // 模拟上次运行被强杀：留下一个写了一半的临时文件。
        let stale = dir.join(format!("{}1-2-3.tmp", TMP_PREFIX));
        fs::write(&stale, b"{ half written").unwrap();

        cleanup_stale_tmp(&dir);

        assert!(!stale.exists(), "残留临时文件应被清掉");
        assert!(path.exists(), "配置文件本身不应被删");
        // 半成品不会被当成配置读进来。
        assert_eq!(
            load_config_from(&path).unwrap().schema_version,
            SCHEMA_VERSION
        );

        let _ = fs::remove_dir_all(&dir);
    }

    // ── tasks 5.3：设备列表的读写持久化 ────────────────────────

    #[test]
    fn connection_id_follows_device_kind() {
        assert_eq!(usb("", "", "ABC123").connection_id(), "ABC123");
        assert_eq!(
            wifi("", "", "192.168.1.5", 5555).connection_id(),
            "192.168.1.5:5555"
        );
    }

    #[test]
    fn serialized_device_carries_derived_connection_id() {
        // 前端展示与命令预览都用后端下发的 `connectionId`（tasks 6.1），
        // 它是派生值：写出时重算，改 serial 后立刻跟着变。
        let wifi = wifi("dev-1", "平板", " 192.168.1.7 ", 0);
        let json = serde_json::to_value(&wifi).unwrap();
        assert_eq!(json["connectionId"], "192.168.1.7:0");
        assert_eq!(json["kind"], "wifi");

        let usb_json = serde_json::to_value(usb("dev-2", "主力机", "ABC123")).unwrap();
        assert_eq!(usb_json["connectionId"], "ABC123");
        // serial 未知（待探测补全）时标识为空串，前端据此显示「待检测」。
        let pending = serde_json::to_value(usb("dev-3", "新设备", "")).unwrap();
        assert_eq!(pending["connectionId"], "");

        // 反序列化忽略该字段：前端把整份设备对象回传也不会把它写进配置结构。
        let back: Device =
            serde_json::from_value(serde_json::json!({ "id": "dev-4", "alias": "A", "kind": "usb", "serial": "S1", "ip": "", "port": 0, "connectionId": "被忽略的旧值" }))
                .unwrap();
        assert_eq!(back.connection_id(), "S1");
    }

    #[test]
    fn aliases_and_connection_ids_survive_restart() {
        let dir = unique_temp_dir("devices");
        let path = config_path_in(&dir);

        let mut cfg = load_config_from(&path).unwrap();
        cfg.upsert_device(usb("", "主力机", "ABC123")).unwrap();
        cfg.upsert_device(wifi("", "备用机", "192.168.1.5", 5555))
            .unwrap();
        save_config_to(&path, &cfg).unwrap();

        // 模拟重启：整份配置重新从磁盘读。
        let reloaded = load_config_from(&path).unwrap();
        let ids: Vec<String> = reloaded.devices.iter().map(|d| d.connection_id()).collect();
        assert_eq!(
            ids,
            vec!["ABC123".to_string(), "192.168.1.5:5555".to_string()]
        );
        assert_eq!(reloaded.devices[0].alias, "主力机");
        assert_eq!(reloaded.devices[0].kind, KIND_USB);
        assert_eq!(reloaded.devices[1].alias, "备用机");
        assert_eq!(reloaded.devices[1].kind, KIND_WIFI);
        // id 由后端分配且落盘，后续补全 serial 时不会换 id（换 id 会让覆盖与别名一起丢）。
        assert!(reloaded.devices[0].id.starts_with("dev-"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn usb_device_may_be_added_before_serial_is_known() {
        // spec 场景：新增 USB 设备时 serial 留空，后续探测到再补全连接标识。
        let mut cfg = AppConfig::fresh();
        let id = cfg.upsert_device(usb("", "新设备", "")).unwrap();
        assert_eq!(cfg.devices.len(), 1);
        assert_eq!(cfg.devices[0].connection_id(), "");

        let mut detected = cfg.devices[0].clone();
        detected.serial = "SERIAL-9".to_string();
        cfg.upsert_device(detected).unwrap();

        assert_eq!(cfg.devices.len(), 1, "补全 serial 不应变成新增");
        assert_eq!(cfg.devices[0].id, id);
        assert_eq!(cfg.devices[0].connection_id(), "SERIAL-9");
    }

    #[test]
    fn duplicate_connection_id_is_rejected() {
        let mut cfg = AppConfig::fresh();
        cfg.upsert_device(usb("", "A", "S1")).unwrap();

        let err = cfg.upsert_device(usb("", "B", "S1")).unwrap_err();

        assert!(err.contains("S1"));
        assert_eq!(cfg.devices.len(), 1);
        assert_eq!(cfg.devices[0].alias, "A", "校验失败时配置不应被修改");
    }

    #[test]
    fn wifi_device_requires_ip_and_fills_default_port() {
        let mut cfg = AppConfig::fresh();

        assert!(cfg.upsert_device(wifi("", "无 IP", "", 0)).is_err());
        assert!(cfg.devices.is_empty());

        // 只填 IP 时端口取默认 5555，前后空白被裁掉。
        cfg.upsert_device(wifi("", "平板", " 192.168.1.7 ", 0))
            .unwrap();
        assert_eq!(cfg.devices[0].connection_id(), "192.168.1.7:5555");

        // 类型非法直接拒绝（避免出现「USB 走 wifi 分支」这种不一致状态）。
        let mut bad = usb("", "怪设备", "S9");
        bad.kind = "bluetooth".to_string();
        assert!(cfg.upsert_device(bad).is_err());
    }

    #[test]
    fn updating_unknown_device_id_is_rejected() {
        let mut cfg = AppConfig::fresh();
        let err = cfg.upsert_device(usb("dev-404", "幽灵", "S1")).unwrap_err();
        assert!(err.contains("设备不存在"));
        assert!(cfg.devices.is_empty());
    }

    #[test]
    fn removing_device_clears_its_override_and_switch() {
        let mut cfg = AppConfig::fresh();
        let id = cfg.upsert_device(usb("", "A", "S1")).unwrap();
        cfg.overrides.insert(
            id.clone(),
            OverrideEntry {
                enabled: false,
                values: serde_json::json!({ "video": { "bitrate": 4 } }),
            },
        );

        assert!(cfg.remove_device(&id));

        assert!(cfg.devices.is_empty());
        assert!(!cfg.overrides.contains_key(&id), "覆盖值与开关应一并清除");
        // 再删一次：设备本就不存在，返回 false（命令层据此报「设备不存在」）。
        assert!(!cfg.remove_device(&id));
    }

    // ── tasks 5.4：默认参数持久化 ──────────────────────────────

    #[test]
    fn defaults_and_overrides_survive_restart() {
        let dir = unique_temp_dir("defaults");
        let path = config_path_in(&dir);

        let mut cfg = load_config_from(&path).unwrap();
        let id = cfg.upsert_device(usb("", "主力机", "ABC123")).unwrap();
        // `defaults` / 覆盖 `values` 是前端拥有的字段模型，后端只做透明存取。
        cfg.defaults = serde_json::json!({
            "video": { "videoCodec": "h265", "bitrate": 12 },
            "advanced": { "customArgs": "" }
        });
        cfg.overrides.insert(
            id.clone(),
            OverrideEntry {
                enabled: true,
                values: serde_json::json!({ "video": { "maxFps": 30 } }),
            },
        );
        // 前端拥有的迁移标记同样只做透明存取，重启后必须还在。
        cfg.migrations = serde_json::json!({ "inputModeDefaults": true });
        save_config_to(&path, &cfg).unwrap();

        let reloaded = load_config_from(&path).unwrap();

        assert_eq!(reloaded.defaults["video"]["bitrate"], 12);
        assert_eq!(reloaded.defaults["advanced"]["customArgs"], "");
        assert_eq!(reloaded.migrations["inputModeDefaults"], true);
        let entry = reloaded.overrides.get(&id).expect("覆盖应随配置一起保留");
        assert!(entry.enabled);
        assert_eq!(entry.values["video"]["maxFps"], 30);

        let _ = fs::remove_dir_all(&dir);
    }

    // ── 应用参数（app-launch-per-app-params）────────────────────

    #[test]
    fn missing_app_params_reads_as_empty() {
        let dir = unique_temp_dir("app-params-none");
        fs::create_dir_all(&dir).unwrap();
        let path = config_path_in(&dir);
        fs::write(
            &path,
            br#"{"devices":[],"defaults":null,"overrides":{},"channels":{"proxies":[]}}"#,
        )
        .unwrap();

        let cfg = load_config_from(&path).unwrap();

        assert!(cfg.app_params.is_empty(), "缺该节点应按「没有应用参数」处理");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn app_params_survive_restart() {
        let dir = unique_temp_dir("app-params");
        let path = config_path_in(&dir);

        let mut cfg = load_config_from(&path).unwrap();
        cfg.app_params.insert(
            "com.example.video".to_string(),
            AppParamEntry {
                enabled: true,
                values: serde_json::json!({ "video": { "bitrate": 8 }, "source": { "newDisplayRes": "1280x720" } }),
            },
        );
        save_config_to(&path, &cfg).unwrap();

        let reloaded = load_config_from(&path).unwrap();
        let entry = reloaded
            .app_params
            .get("com.example.video")
            .expect("应用参数应随配置一起保留");
        assert_eq!(entry.values["video"]["bitrate"], 8);
        assert_eq!(entry.values["source"]["newDisplayRes"], "1280x720");
        assert!(entry.enabled, "应用参数启用状态应随配置一起保留");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn malformed_app_params_reads_as_empty() {
        let cases: [&[u8]; 4] = [
            // 整节点不是对象。
            br#"{"devices":[],"defaults":null,"overrides":{},"channels":{"proxies":[]},"appParams":[]}"#,
            // 单个条目不是对象。
            br#"{"devices":[],"defaults":null,"overrides":{},"channels":{"proxies":[]},"appParams":{"a":"x"}}"#,
            // values 不是对象。
            br#"{"devices":[],"defaults":null,"overrides":{},"channels":{"proxies":[]},"appParams":{"a":{"values":"bad"}}}"#,
            // values 为空对象：等同未设置。
            br#"{"devices":[],"defaults":null,"overrides":{},"channels":{"proxies":[]},"appParams":{"a":{"values":{}}}}"#,
        ];
        for raw in cases {
            let dir = unique_temp_dir("app-params-bad");
            fs::create_dir_all(&dir).unwrap();
            let path = config_path_in(&dir);
            fs::write(&path, raw).unwrap();

            let cfg = load_config_from(&path).unwrap();

            assert!(cfg.app_params.is_empty(), "非法结构与空取值都按空处理");
            let _ = fs::remove_dir_all(&dir);
        }
    }

    #[test]
    fn removing_device_keeps_app_params() {
        let mut cfg = AppConfig::fresh();
        let id = cfg.upsert_device(usb("", "A", "S1")).unwrap();
        cfg.app_params.insert(
            "com.example.video".to_string(),
            AppParamEntry {
                enabled: true,
                values: serde_json::json!({ "video": { "maxFps": 30 } }),
            },
        );

        assert!(cfg.remove_device(&id));

        assert!(
            cfg.app_params.contains_key("com.example.video"),
            "应用参数按包名全局保存，删除设备不得清除"
        );
    }

    #[test]
    fn disabled_override_keeps_its_values() {
        // design D5：禁用只是不参与合并，值必须留在盘上（重启后仍能恢复）。
        let dir = unique_temp_dir("disabled");
        let path = config_path_in(&dir);

        let mut cfg = load_config_from(&path).unwrap();
        let id = cfg.upsert_device(usb("", "A", "S1")).unwrap();
        cfg.overrides.insert(
            id.clone(),
            OverrideEntry {
                enabled: false,
                values: serde_json::json!({ "window": { "fullscreen": true } }),
            },
        );
        save_config_to(&path, &cfg).unwrap();

        let reloaded = load_config_from(&path).unwrap();
        let entry = reloaded.overrides.get(&id).unwrap();

        assert!(!entry.enabled);
        assert_eq!(entry.values["window"]["fullscreen"], true);

        let _ = fs::remove_dir_all(&dir);
    }

    // ── 设备列表排序（add-device-list-sorting）──────────────────

    #[test]
    fn old_config_defaults_to_manual_registration_order_without_history() {
        let dir = unique_temp_dir("sort-default");
        fs::create_dir_all(&dir).unwrap();
        let path = config_path_in(&dir);
        // 旧配置：没有 deviceList，设备也没有最近启动时间。
        fs::write(
            &path,
            br#"{"devices":[{"id":"dev-b","alias":"B","kind":"usb","serial":"S2","ip":"","port":0},{"id":"dev-a","alias":"A","kind":"usb","serial":"S1","ip":"","port":0}],"defaults":null,"overrides":{},"channels":{"proxies":[]}}"#,
        )
        .unwrap();

        let cfg = load_config_from(&path).unwrap();

        assert_eq!(cfg.device_list.sort_mode, SORT_MANUAL);
        assert_eq!(cfg.device_list.manual_order, vec!["dev-b", "dev-a"]);
        assert_eq!(cfg.device_list.revision, 0);
        assert_eq!(cfg.device_list.directions, SortDirections::default());
        assert!(cfg
            .devices
            .iter()
            .all(|d| d.last_session_started_at.is_none()));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn device_list_normalization_dedupes_and_appends_missing_devices() {
        let mut cfg = AppConfig::fresh();
        cfg.devices.push(usb("a", "A", "S1"));
        cfg.devices.push(usb("b", "B", "S2"));
        cfg.device_list.sort_mode = "weird".to_string();
        cfg.device_list.directions.status = "sideways".to_string();
        cfg.device_list.directions.name = SORT_DESC.to_string();
        cfg.device_list.directions.last_connected = "".to_string();
        cfg.device_list.manual_order = vec!["ghost".to_string(), "b".to_string(), "b".to_string()];

        cfg.device_list.normalize(&cfg.devices);

        assert_eq!(cfg.device_list.sort_mode, SORT_MANUAL);
        assert_eq!(
            cfg.device_list.directions.status, SORT_ASC,
            "未知方向退回默认"
        );
        assert_eq!(cfg.device_list.directions.name, SORT_DESC, "合法方向保留");
        assert_eq!(
            cfg.device_list.directions.last_connected, SORT_DESC,
            "最后连接默认最近优先"
        );
        assert_eq!(cfg.device_list.manual_order, vec!["b", "a"]);
    }

    #[test]
    fn new_device_appends_to_manual_order_and_ignores_incoming_time() {
        let mut cfg = AppConfig::fresh();
        let mut d = usb("", "A", "S1");
        d.last_session_started_at = Some(123);
        let id = cfg.upsert_device(d).unwrap();

        assert_eq!(cfg.device_list.manual_order, vec![id.clone()]);
        let created = cfg.devices.iter().find(|x| x.id == id).unwrap();
        assert_eq!(
            created.last_session_started_at, None,
            "新设备不得携带历史时间"
        );
    }

    #[test]
    fn update_keeps_backend_time_and_serial_but_changes_alias() {
        let mut cfg = AppConfig::fresh();
        cfg.upsert_device(usb("", "A", "S1")).unwrap();
        cfg.devices[0].last_session_started_at = Some(999);

        let mut incoming = cfg.devices[0].clone();
        incoming.alias = "新名字".to_string();
        incoming.serial = "OLD".to_string();
        incoming.last_session_started_at = Some(1);
        cfg.upsert_device(incoming).unwrap();

        assert_eq!(cfg.devices[0].alias, "新名字");
        assert_eq!(cfg.devices[0].serial, "OLD");
        assert_eq!(cfg.devices[0].last_session_started_at, Some(999));
    }

    #[test]
    fn remove_device_clears_time_and_manual_order() {
        let mut cfg = AppConfig::fresh();
        let a = cfg.upsert_device(usb("", "A", "S1")).unwrap();
        let b = cfg.upsert_device(usb("", "B", "S2")).unwrap();
        cfg.devices[0].last_session_started_at = Some(5);

        assert!(cfg.remove_device(&a));
        assert_eq!(cfg.device_list.manual_order, vec![b.clone()]);
        assert_eq!(cfg.devices.len(), 1);
        assert_eq!(cfg.devices[0].id, b);
    }

    #[test]
    fn reorder_requires_exact_permutation_and_switches_to_manual() {
        let mut cfg = AppConfig::fresh();
        let a = cfg.upsert_device(usb("", "A", "S1")).unwrap();
        let b = cfg.upsert_device(usb("", "B", "S2")).unwrap();
        cfg.device_list.sort_mode = SORT_NAME.to_string();

        assert!(cfg.reorder_devices(&[b.clone(), b.clone()]).is_err());
        assert!(cfg.reorder_devices(&[a.clone()]).is_err());
        assert!(cfg
            .reorder_devices(&[a.clone(), "ghost".to_string()])
            .is_err());
        assert_eq!(cfg.device_list.sort_mode, SORT_NAME);

        cfg.reorder_devices(&[b.clone(), a.clone()]).unwrap();
        assert_eq!(cfg.device_list.manual_order, vec![b, a]);
        assert_eq!(cfg.device_list.sort_mode, SORT_MANUAL);
    }

    #[test]
    fn set_sort_mode_rejects_unknown_values() {
        let mut cfg = AppConfig::fresh();
        assert!(cfg.set_sort_mode("sideways").is_err());
        assert_eq!(cfg.device_list.sort_mode, SORT_MANUAL);
        cfg.set_sort_mode(SORT_LAST_CONNECTED).unwrap();
        assert_eq!(cfg.device_list.sort_mode, SORT_LAST_CONNECTED);
    }

    #[test]
    fn sort_direction_is_per_mode_and_validated() {
        let mut cfg = AppConfig::fresh();
        assert!(cfg.set_sort_direction(SORT_STATUS, "sideways").is_err());
        assert!(cfg.set_sort_direction(SORT_MANUAL, SORT_DESC).is_err());
        assert_eq!(cfg.device_list.directions, SortDirections::default());

        cfg.set_sort_direction(SORT_STATUS, SORT_DESC).unwrap();
        cfg.set_sort_direction(SORT_NAME, SORT_DESC).unwrap();

        assert_eq!(cfg.device_list.directions.status, SORT_DESC);
        assert_eq!(cfg.device_list.directions.name, SORT_DESC);
        assert_eq!(
            cfg.device_list.directions.last_connected, SORT_DESC,
            "改一种方式的方向不影响其他方式"
        );
    }

    #[test]
    fn device_time_is_serialized_and_round_trips() {
        let mut d = usb("dev-1", "A", "S1");
        d.last_session_started_at = Some(1_729_340_000_123);
        let json = serde_json::to_value(&d).unwrap();
        assert_eq!(json["lastSessionStartedAt"], 1_729_340_000_123_u64);

        let mut cfg = AppConfig::fresh();
        cfg.device_list.sort_mode = SORT_STATUS.to_string();
        cfg.device_list.directions.status = SORT_DESC.to_string();
        cfg.device_list.manual_order = vec!["dev-1".to_string()];
        cfg.devices.push(d);
        cfg.device_list.revision = 3;

        let dir = unique_temp_dir("sort-round");
        let path = config_path_in(&dir);
        save_config_to(&path, &cfg).unwrap();
        let loaded = load_config_from(&path).unwrap();

        assert_eq!(
            loaded.devices[0].last_session_started_at,
            Some(1_729_340_000_123)
        );
        assert_eq!(loaded.device_list.sort_mode, SORT_STATUS);
        assert_eq!(loaded.device_list.directions.status, SORT_DESC);
        assert_eq!(loaded.device_list.revision, 3);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn transaction_increments_revision_only_for_device_changes() {
        let dir = unique_temp_dir("tx-revision");
        let path = config_path_in(&dir);
        let lock = std::sync::Mutex::new(AppConfig::fresh());

        update_config_at(
            &path,
            &lock,
            |cfg| {
                cfg.ui.language = LANGUAGE_EN.to_string();
                Ok::<(), String>(())
            },
            |e| e,
        )
        .unwrap();
        assert_eq!(
            lock.lock().unwrap().device_list.revision,
            0,
            "纯外观改动不增修订号"
        );

        update_config_at(
            &path,
            &lock,
            |cfg| cfg.set_sort_mode(SORT_STATUS).map_err(|e| e.to_string()),
            |e| e,
        )
        .unwrap();
        assert_eq!(lock.lock().unwrap().device_list.revision, 1);

        // 重复提交同一种模式：设备域未变，修订号不再增长。
        update_config_at(
            &path,
            &lock,
            |cfg| cfg.set_sort_mode(SORT_STATUS).map_err(|e| e.to_string()),
            |e| e,
        )
        .unwrap();
        assert_eq!(lock.lock().unwrap().device_list.revision, 1);

        update_config_at(
            &path,
            &lock,
            |cfg| {
                cfg.set_sort_direction(SORT_STATUS, SORT_DESC)
                    .map_err(|e| e.to_string())
            },
            |e| e,
        )
        .unwrap();
        assert_eq!(
            lock.lock().unwrap().device_list.revision,
            2,
            "方向变化属于设备域"
        );

        update_config_at(
            &path,
            &lock,
            |cfg| {
                cfg.set_sort_direction(SORT_STATUS, SORT_DESC)
                    .map_err(|e| e.to_string())
            },
            |e| e,
        )
        .unwrap();
        assert_eq!(
            lock.lock().unwrap().device_list.revision,
            2,
            "同方向不重复递增"
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn concurrent_transactions_do_not_lose_updates() {
        let dir = unique_temp_dir("tx-concurrent");
        let path = Arc::new(config_path_in(&dir));
        let lock = Arc::new(std::sync::Mutex::new(AppConfig::fresh()));
        lock.lock().unwrap().defaults = serde_json::json!(0);

        let mut handles = Vec::new();
        for _ in 0..16 {
            let path = Arc::clone(&path);
            let lock = Arc::clone(&lock);
            handles.push(thread::spawn(move || {
                update_config_at(
                    &path,
                    &lock,
                    |cfg| {
                        let n = cfg.defaults.as_u64().unwrap_or(0);
                        cfg.defaults = serde_json::json!(n + 1);
                        Ok::<(), String>(())
                    },
                    |e| e,
                )
                .unwrap();
            }));
        }
        for h in handles {
            h.join().unwrap();
        }

        assert_eq!(lock.lock().unwrap().defaults, serde_json::json!(16));
        assert_eq!(
            load_config_from(&path).unwrap().defaults,
            serde_json::json!(16)
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn failed_write_leaves_memory_untouched() {
        let dir = unique_temp_dir("tx-fail");
        fs::create_dir_all(&dir).unwrap();
        // 把一个普通文件当成目录，落盘必然失败。
        let blocker = dir.join("blocked");
        fs::write(&blocker, b"x").unwrap();
        let path = blocker.join("config.json");
        let lock = std::sync::Mutex::new(AppConfig::fresh());

        let result = update_config_at(
            &path,
            &lock,
            |cfg| cfg.set_sort_mode(SORT_STATUS).map_err(|e| e.to_string()),
            |e| e,
        );

        assert!(result.is_err());
        assert_eq!(lock.lock().unwrap().device_list.sort_mode, SORT_MANUAL);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn frontend_save_cannot_overwrite_backend_device_domain() {
        let mut latest = AppConfig::fresh();
        let id = latest.upsert_device(usb("", "A", "S1")).unwrap();
        latest.devices[0].last_session_started_at = Some(42);
        latest.device_list.sort_mode = SORT_NAME.to_string();
        latest.device_list.revision = 7;
        latest.channels.proxies = vec!["https://kept.example/".to_string()];
        latest.scrcpy_dir = Some("C:/kept".to_string());
        latest.external_control.last_port = Some(54321);
        latest.window = Some(WindowGeometry {
            width: 1280,
            height: 800,
            x: 120,
            y: 80,
        });

        // 旧前端快照：设备数组为空、时间与排序都是旧的，还带一条已删设备的覆盖。
        let mut incoming = AppConfig::fresh();
        incoming.devices.clear();
        incoming.device_list.sort_mode = SORT_MANUAL.to_string();
        incoming.defaults = serde_json::json!({ "video": { "bitrate": 8 } });
        incoming.overrides.insert(
            "ghost".to_string(),
            OverrideEntry {
                enabled: true,
                values: serde_json::json!({}),
            },
        );
        incoming.channels.proxies = vec!["https://stale.example/".to_string()];
        incoming.scrcpy_dir = None;
        incoming.window = Some(WindowGeometry {
            width: 1100,
            height: 720,
            x: 0,
            y: 0,
        });
        incoming.tray.icon_style = TRAY_ICON_BLACK.to_string();
        incoming.tray.close_to_tray = true;
        incoming.external_control.fuyu_enabled = true;
        incoming.external_control.last_port = Some(11111);
        incoming.migrations = serde_json::json!({ "inputModeDefaults": true });

        let merged = merge_frontend_config(&latest, incoming);

        assert_eq!(merged.devices.len(), 1);
        assert_eq!(merged.devices[0].id, id);
        assert_eq!(merged.devices[0].last_session_started_at, Some(42));
        assert_eq!(merged.device_list.sort_mode, SORT_NAME);
        assert_eq!(merged.device_list.revision, 7);
        assert_eq!(
            merged.channels.proxies,
            vec!["https://kept.example/".to_string()]
        );
        assert_eq!(merged.scrcpy_dir.as_deref(), Some("C:/kept"));
        assert_eq!(
            merged.window, latest.window,
            "窗口几何归后端所有，前端保存不得覆盖"
        );
        assert!(merged.overrides.is_empty(), "已删设备的覆盖不得复活");
        assert_eq!(
            merged.defaults["video"]["bitrate"], 8,
            "前端拥有的字段照常合并"
        );
        assert_eq!(
            merged.migrations["inputModeDefaults"], true,
            "前端拥有的迁移标记照常合并"
        );
        assert_eq!(merged.tray.icon_style, TRAY_ICON_BLACK);
        assert!(merged.tray.close_to_tray);
        assert!(merged.external_control.fuyu_enabled);
        assert_eq!(
            merged.external_control.last_port,
            Some(54321),
            "端口归后端所有，前端保存不得覆盖"
        );
    }

    #[test]
    fn tray_prefs_default_and_lossy_read() {
        let dir = unique_temp_dir("tray-default");
        fs::create_dir_all(&dir).unwrap();
        let path = config_path_in(&dir);

        // 旧配置没有 tray 段：两项都取出厂默认。
        fs::write(&path, r#"{"devices":[]}"#).unwrap();
        let cfg = load_config_from(&path).unwrap();
        assert_eq!(cfg.tray.icon_style, TRAY_ICON_COLOR);
        assert!(!cfg.tray.close_to_tray);

        // 手工改坏两项：样式退彩色、关闭偏好退 false，其它字段照常读出。
        fs::write(
            &path,
            r#"{"devices":[],"tray":{"iconStyle":"purple","closeToTray":"yes"}}"#,
        )
        .unwrap();
        let cfg = load_config_from(&path).unwrap();
        assert_eq!(cfg.tray.icon_style, TRAY_ICON_COLOR);
        assert!(!cfg.tray.close_to_tray);
        assert_eq!(cfg.channels.proxies, DEFAULT_PROXIES.to_vec());

        // 非布尔结构同样按 false 处理，而不是让整份配置读不出来。
        fs::write(&path, r#"{"devices":[],"tray":{"closeToTray":1}}"#).unwrap();
        assert!(!load_config_from(&path).unwrap().tray.close_to_tray);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn tray_prefs_round_trip_through_disk() {
        let dir = unique_temp_dir("tray-roundtrip");
        let path = config_path_in(&dir);
        let mut cfg = AppConfig::fresh();
        cfg.tray.icon_style = TRAY_ICON_WHITE.to_string();
        cfg.tray.close_to_tray = true;

        save_config_to(&path, &cfg).unwrap();
        let loaded = load_config_from(&path).unwrap();

        assert_eq!(loaded.tray.icon_style, TRAY_ICON_WHITE);
        assert!(loaded.tray.close_to_tray);
        let raw = fs::read_to_string(&path).unwrap();
        assert!(raw.contains("\"tray\""));
        assert!(raw.contains("\"iconStyle\": \"white\""));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn frontend_save_reconciles_local_control_preference() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/src/config.rs");
        let raw = std::fs::read_to_string(path).unwrap();
        assert!(raw.contains("runtime.reconcile(fuyu_enabled).await"));
        assert!(raw.contains("merged.external_control = incoming.external_control"));
    }

    #[test]
    fn external_control_defaults_lossy_and_round_trips() {
        let dir = unique_temp_dir("external-control");
        fs::create_dir_all(&dir).unwrap();
        let path = config_path_in(&dir);

        fs::write(&path, r#"{"devices":[]}"#).unwrap();
        let defaults = load_config_from(&path).unwrap();
        assert!(!defaults.external_control.fuyu_enabled);
        assert_eq!(defaults.external_control.last_port, None);

        fs::write(
            &path,
            r#"{"devices":[],"externalControl":{"fuyuEnabled":"yes","lastPort":"not-a-port"}}"#,
        )
        .unwrap();
        let lossy = load_config_from(&path).unwrap();
        assert!(!lossy.external_control.fuyu_enabled);
        assert_eq!(lossy.external_control.last_port, None);

        let mut cfg = AppConfig::fresh();
        cfg.external_control.fuyu_enabled = true;
        cfg.external_control.last_port = Some(54321);
        save_config_to(&path, &cfg).unwrap();
        let loaded = load_config_from(&path).unwrap();
        assert!(loaded.external_control.fuyu_enabled);
        assert_eq!(loaded.external_control.last_port, Some(54321));
        let raw = fs::read_to_string(&path).unwrap();
        assert!(raw.contains("\"fuyuEnabled\": true"));
        assert!(raw.contains("\"lastPort\": 54321"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn controller_defaults_lossy_and_normalized() {
        let dir = unique_temp_dir("controller-defaults");
        fs::create_dir_all(&dir).unwrap();
        let path = config_path_in(&dir);

        fs::write(&path, r#"{"devices":[]}"#).unwrap();
        let defaults = load_config_from(&path).unwrap();
        assert!(!defaults.controller.auto_show);
        assert_eq!(defaults.controller.dock, CONTROLLER_DOCK_RIGHT);
        assert_eq!(defaults.controller.enabled.len(), 8);
        assert_eq!(defaults.controller.disabled, vec!["recents".to_string()]);

        fs::write(
            &path,
            r#"{"devices":[],"controller":{"autoShow":"yes","dock":"top","enabled":["home","home","nope"],"disabled":["home","back","recents","recents"]}}"#,
        )
        .unwrap();
        let lossy = load_config_from(&path).unwrap();
        assert!(!lossy.controller.auto_show);
        assert_eq!(lossy.controller.dock, CONTROLLER_DOCK_RIGHT);
        assert_eq!(lossy.controller.enabled, vec!["home".to_string()]);
        assert_eq!(
            lossy.controller.disabled,
            vec![
                "back".to_string(),
                "recents".to_string(),
                "menu".to_string(),
                "screenshot".to_string(),
                "volumeUp".to_string(),
                "volumeDown".to_string(),
                "mute".to_string(),
                "power".to_string(),
            ]
        );

        let mut prefs = ControllerPrefs {
            auto_show: true,
            dock: CONTROLLER_DOCK_BOTTOM.to_string(),
            enabled: vec!["nope".to_string()],
            disabled: vec!["recents".to_string()],
        };
        prefs.normalize();
        assert_eq!(prefs.enabled.len(), 8);
        assert_eq!(prefs.disabled, vec!["recents".to_string()]);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn merge_takes_frontend_controller_prefs() {
        let mut latest = AppConfig::fresh();
        latest.controller.dock = CONTROLLER_DOCK_LEFT.to_string();
        let mut incoming = AppConfig::fresh();
        incoming.controller.auto_show = true;
        incoming.controller.dock = CONTROLLER_DOCK_RIGHT.to_string();
        incoming.controller.enabled = vec!["back".to_string(), "home".to_string()];
        incoming.controller.disabled = vec!["recents".to_string()];

        let merged = merge_frontend_config(&latest, incoming);
        assert!(merged.controller.auto_show);
        assert_eq!(merged.controller.dock, CONTROLLER_DOCK_RIGHT);
        assert_eq!(
            merged.controller.enabled,
            vec!["back".to_string(), "home".to_string()]
        );
        assert_eq!(
            merged.controller.disabled,
            vec![
                "recents".to_string(),
                "menu".to_string(),
                "screenshot".to_string(),
                "volumeUp".to_string(),
                "volumeDown".to_string(),
                "mute".to_string(),
                "power".to_string(),
            ]
        );
    }

    #[test]
    fn window_geometry_round_trips_through_disk() {
        let dir = unique_temp_dir("window");
        let path = config_path_in(&dir);
        let mut cfg = AppConfig::fresh();
        cfg.window = Some(WindowGeometry {
            width: 1280,
            height: 800,
            x: -120,
            y: 64,
        });

        save_config_to(&path, &cfg).unwrap();
        let loaded = load_config_from(&path).unwrap();

        assert_eq!(loaded.window, cfg.window);
        let raw = fs::read_to_string(&path).unwrap();
        assert!(raw.contains("\"window\""));
        assert!(raw.contains("\"width\": 1280"));
        let _ = fs::remove_dir_all(&dir);
    }
}
