import type { Defaults } from './types';

/**
 * 三项输入模式的 scrcpy 默认取值（doc/scrcpy 的 `doc/keyboard.md` / `mouse.md` / `gamepad.md`：
 * 键盘与鼠标默认 `sdk`，手柄默认 `disabled`）。
 *
 * 命令拼装按「等于 scrcpy 默认」跳过对应 flag，一次性归一（`migrateInputModes`）也以它为目标值；
 * 它不随界面出厂显示值（`FACTORY_INPUT_MODE_DEFAULTS`）变化。
 */
export const INPUT_MODE_DEFAULTS = {
  keyboard: 'sdk',
  mouse: 'sdk',
  gamepad: 'disabled',
} as const;

/**
 * 三项输入模式的出厂默认取值：在 scrcpy 默认之上把键盘改为 `uhid`。
 * `sdk` 只支持 ASCII；`uhid` 把电脑键盘模拟成设备上的物理键盘，配合手机侧输入法可输入全部字符。
 * 电脑侧中文输入法开启时按键仍会先被电脑输入法截获（`uhid` 同样收不到按键），需先切到英文。
 */
export const FACTORY_INPUT_MODE_DEFAULTS = {
  ...INPUT_MODE_DEFAULTS,
  keyboard: 'uhid',
} as const;

/**
 * 内置默认参数（与 ui-design/launcher-prototype.html 中 `defaults` 一致）。
 * 后端 config.json 的 `defaults` 为空（Null）时，前端以此作为出厂默认，
 * 并在首次保存时写回磁盘（design D7）。flag 名称均对照 doc/scrcpy 源码。
 *
 * 出厂默认的原则是「**不替用户预设**」（change `defaults-tuning`）：能不传的参数就不传，
 * 让 scrcpy 自身的默认行为生效。因此音频转发默认关闭（出厂即下发 `--no-audio`）、
 * `--shortcut-mod` 默认不设置、自定义参数默认为空。**数值型同样不预设**：`--video-codec`
 * 取空串、`--video-bit-rate` 与 `--audio-bit-rate` 取 `0`（即界面上的「自动」），
 * 三者出厂状态下都不产生对应 flag，编码与码率由 scrcpy 自身默认决定。
 *
 * **显示源组同样不预设**（change `source-params-no-preset-and-flex-fix`）：尺寸、密度、摄像头
 * 朝向、摄像头尺寸与帧率都取空串。它的空值语义**分两类**，别混同 —— `--new-display` 取空时仍会
 * 下发该 flag、只是不带取值（该 flag 是否存在由显示模式决定），其余四个取空则不产生各自的 flag。
 *
 * 注意：盘上已存在 `defaults` 时它优先（`store.ts::defaults` 的合并顺序），
 * 改动本文件的出厂值不会覆盖用户已保存过的取值。
 */
export const BUILTIN_DEFAULTS: Defaults = {
  video: {
    // 「自动」：空串 / 0 都不产生对应 flag，编码与码率交给 scrcpy 自身默认。
    videoCodec: '',
    // 编码器留空 = 不传 `--video-encoder`，由 scrcpy 自动选择。
    videoEncoder: '',
    // 硬件解码「自动」（空串）= 不传 `--hwdec`，由 scrcpy 自身默认决定
    // （优先第一个可用的硬件解码器，失败回退软件解码）。
    hwdec: '',
    bitrate: 0,
    maxSize: 0,
    maxFps: 0,
    crop: '',
    angle: '0',
    renderFit: 'letterbox',
    videoBuffer: 0,
  },
  source: {
    videoSource: 'display',
    displayMode: 'main',
    // 0 = 主屏（不传 `--display-id`）；虚拟显示器与摄像头源下该参数被剔除。
    displayId: 0,
    // 尺寸与密度留空 ⇒ 只下发**不带取值**的 `--new-display`（该 flag 是否存在由显示模式决定），
    // 尺寸与密度交给 scrcpy：非 Flex 场合用主屏尺寸与密度，Flex Display 场合用 1280x960/160
    // （doc/scrcpy 的 server/.../video/NewDisplayCapture.java:99-127）。
    newDisplayRes: '',
    newDisplayDpi: '',
    noVdDestroy: true,
    // 摄像头组同样不预设：朝向留空 = 不传 `--camera-facing`（界面把它标注为「自动」，落盘值是
    // 空串），由 scrcpy 用检测到的第一个摄像头；尺寸留空 = 由 scrcpy 自动选择 —— 这还顺带解掉
    // 一处必然冲突（`--camera-size` 与 `-m`/`--max-size` 互斥，doc/scrcpy/doc/camera.md:107）；
    // 帧率留空 = 用 Android 默认的 30 fps。
    cameraFacing: '',
    cameraSize: '',
    cameraFps: '',
    cameraZoom: 1,
    cameraTorch: false,
  },
  audio: {
    // 出厂不转发设备音频：默认转发会让部分拒绝 AudioRecord 的机型一开会话就退出，
    // 而这属于用户没做任何操作就会踩到的默认值问题。
    // 该开关语义是「禁用音频转发」（开 ⇒ 下发 `--no-audio`），故出厂值取 `true`。
    audioOff: true,
    audioSource: 'output',
    audioCodec: 'opus',
    // 留空 = 不传 `--audio-encoder`，由 scrcpy 自动选择。
    audioEncoder: '',
    audioDup: false,
    // 「自动」= 不传 `--audio-bit-rate`（与视频码率同形）。
    audioBitrate: 0,
    audioBuffer: 50,
    audioOutBuffer: 10,
  },
  control: {
    noControl: false,
    // 输入模式按出厂默认显示：键盘 uhid（支持中文输入），鼠标与手柄保持 scrcpy 默认。
    keyboard: FACTORY_INPUT_MODE_DEFAULTS.keyboard,
    // 关 = 不传 `--no-key-repeat`，按住按键时照常转发重复事件（scrcpy 默认）。
    noKeyRepeat: false,
    mouse: FACTORY_INPUT_MODE_DEFAULTS.mouse,
    gamepad: FACTORY_INPUT_MODE_DEFAULTS.gamepad,
    // 空数组 = 不产生 `--shortcut-mod`，快捷键沿用 scrcpy 自身的默认修饰键。
    shortMod: [],
    showTouches: false,
    turnScreenOff: false,
    // 0 = 不传 `--screen-off-timeout`，不修改设备的息屏超时。
    screenOffTimeout: 0,
    stayAwake: false,
    keepActive: false,
    powerOffOnClose: false,
    // 开关语义是「禁用双向同步」：开 ⇒ 下发 `--no-clipboard-autosync`；
    // 出厂不选中 ⇒ 不下发该 flag，双向同步按 scrcpy 自身默认启用。
    clipboardOff: false,
  },
  record: {
    recordOn: false,
    recordPath: 'D:/Recordings/session.mp4',
    recordFormat: 'mp4',
    recordOrientation: '0',
    noWindow: false,
    timeLimit: 0,
    pauseOnExit: 'false',
  },
  window: {
    // 出厂为空：不下发 `--window-title`，窗口标题由 scrcpy 用设备名（见 doc/scrcpy `app/src/scrcpy.c`）。
    windowTitle: '',
    borderless: false,
    fullscreen: false,
    alwaysOnTop: false,
    // 开关语义是「禁用宽高比锁定」：开 ⇒ 下发 `--no-window-aspect-ratio-lock`；
    // 出厂不选中 ⇒ 不下发该 flag，窗口按 scrcpy 自身默认锁定比例。
    aspectLockOff: false,
    bgColor: '#222222',
    windowWidth: 0,
    windowHeight: 0,
    windowX: 0,
    windowY: 0,
  },
  apps: {
    startApp: '',
  },
  advanced: {
    // 出厂为空：不向最终命令追加任何内容（透传框由用户按需填写）。
    customArgs: '',
    verbosity: 'info',
    printFps: false,
    // 开关语义是「禁用退出清理」：开 ⇒ 下发 `--no-cleanup`；
    // 出厂不选中 ⇒ 不下发该 flag，退出时按 scrcpy 自身默认清理设备状态。
    cleanupOff: false,
    port: '27183:27199',
    tunnelHost: 'localhost',
  },
};

/**
 * 三个否定式 flag 的开关曾以「正向」键落盘（`clipboard` / `aspectLock` / `cleanup`），
 * 本变更把它们的语义翻成负向键（`…Off`：真 = 禁用 = 下发对应 flag）。读盘时按本表换算：
 * `新键 = 旧值 === false`（旧「关」= 用户曾显式禁用 → 新「开」），并删除旧键，
 * 避免盘上长期留两份语义相反的取值。只在「新键不存在且旧键存在」时动手，因此幂等。
 *
 * 就地修改传入对象：`defaults` 与 `overrides[*].values` 共用同一张表 —— 拼装读的是
 * 合并后的参数，手改过的设备级旧键同样会改变该设备的命令。返回是否发生改动，
 * 调用方据此决定是否回写一次（迁移失败下次启动会重跑）。
 */
const NEGATED_TOGGLE_KEYS: readonly { group: string; from: string; to: string }[] = [
  { group: 'control', from: 'clipboard', to: 'clipboardOff' },
  { group: 'window', from: 'aspectLock', to: 'aspectLockOff' },
  { group: 'advanced', from: 'cleanup', to: 'cleanupOff' },
];

export function migrateToggleKeys(values: Record<string, unknown> | null | undefined): boolean {
  if (!values || typeof values !== 'object') return false;
  let changed = false;
  for (const { group, from, to } of NEGATED_TOGGLE_KEYS) {
    const fields = values[group];
    if (!fields || typeof fields !== 'object' || Array.isArray(fields)) continue;
    const bag = fields as Record<string, unknown>;
    if (to in bag || !(from in bag)) continue;
    bag[to] = bag[from] === false;
    delete bag[from];
    changed = true;
  }
  return changed;
}

/** 一次性归一所需的最小配置形状（与 `AppConfig` 结构兼容，避免 defaults 反向依赖类型模块）。 */
export interface InputModeMigrationTarget {
  defaults?: unknown;
  overrides?: Record<string, { values?: unknown } | null | undefined> | null;
  migrations?: Record<string, unknown> | null;
}

const INPUT_MODE_KEYS = ['keyboard', 'mouse', 'gamepad'] as const;

/**
 * 一次性归一（change `fix-input-mode-defaults`）：旧版从未把 `uhid` 下发，故升级时把
 * `defaults.control` 与各设备覆盖中的 `uhid` 改写为固定的 scrcpy 默认值（`INPUT_MODE_DEFAULTS`，
 * 不随键盘出厂默认改为 `uhid` 而变），保留升级前的实际输入行为；随后落下
 * `migrations.inputModeDefaults` 标记，用户之后主动选择 `uhid` 不再被归一。
 *
 * 只认恰好等于 `uhid` 的字符串；`sdk` / `aoa` / `disabled`、其它字段与自定义参数原样保留。
 * 无论是否改到取值都会补标记 —— 新装用户没有旧 `uhid`，同样需要在首次运行时落下标记。
 * 就地修改传入对象，返回是否发生改动（调用方据此决定是否回写）。
 */
export function migrateInputModes(target: InputModeMigrationTarget): boolean {
  const migrations = (target.migrations ?? {}) as Record<string, unknown>;
  // 标记已落下即为一次性迁移完成：之后用户主动选择的 `uhid` 必须原样保留。
  if (migrations.inputModeDefaults === true) return false;

  const normalize = (values: unknown) => {
    if (!values || typeof values !== 'object' || Array.isArray(values)) return;
    const control = (values as Record<string, unknown>).control;
    if (!control || typeof control !== 'object' || Array.isArray(control)) return;
    const bag = control as Record<string, unknown>;
    for (const key of INPUT_MODE_KEYS) {
      if (bag[key] === 'uhid') bag[key] = INPUT_MODE_DEFAULTS[key];
    }
  };
  normalize(target.defaults);
  for (const entry of Object.values(target.overrides ?? {})) normalize(entry?.values);
  // 即使没有改到取值也要补标记，否则新装用户之后选择 `uhid` 会在下次启动被误归一。
  target.migrations = { ...migrations, inputModeDefaults: true };
  return true;
}
