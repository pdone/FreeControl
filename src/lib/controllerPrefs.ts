import type { MessageKey } from './i18n';
import type {
  ControllerButtonId,
  ControllerDock,
  ControllerPrefs,
} from './types';

/** 九个稳定按钮标识；顺序即出厂顺序（前八个启用，最近任务停用）。 */
export const CONTROLLER_BUTTON_IDS = [
  'home',
  'back',
  'menu',
  'screenshot',
  'volumeUp',
  'volumeDown',
  'mute',
  'power',
  'recents',
] as const satisfies readonly ControllerButtonId[];

export const DEFAULT_CONTROLLER_ENABLED: ControllerButtonId[] = [
  ...CONTROLLER_BUTTON_IDS.slice(0, 8),
];

export const DEFAULT_CONTROLLER_PREFS: ControllerPrefs = {
  autoShow: false,
  dock: 'right',
  enabled: [...DEFAULT_CONTROLLER_ENABLED],
  disabled: ['recents'],
};

export const CONTROLLER_DOCKS: readonly ControllerDock[] = [
  'left',
  'right',
  'bottom',
];

/** 与图标无关的动作元数据；纯数据，便于单测与目录完整性检查。 */
export interface ControllerButtonActionMeta {
  labelKey: MessageKey;
  kind: 'key' | 'screenshot';
  keyCode?: number;
}

export const CONTROLLER_BUTTON_META: Record<ControllerButtonId, ControllerButtonActionMeta> = {
  home: { labelKey: 'controller.button.home', kind: 'key', keyCode: 3 },
  back: { labelKey: 'controller.button.back', kind: 'key', keyCode: 4 },
  menu: { labelKey: 'controller.button.menu', kind: 'key', keyCode: 82 },
  screenshot: { labelKey: 'controller.button.screenshot', kind: 'screenshot' },
  volumeUp: { labelKey: 'controller.button.volumeUp', kind: 'key', keyCode: 24 },
  volumeDown: { labelKey: 'controller.button.volumeDown', kind: 'key', keyCode: 25 },
  mute: { labelKey: 'controller.button.mute', kind: 'key', keyCode: 164 },
  power: { labelKey: 'controller.button.power', kind: 'key', keyCode: 26 },
  recents: { labelKey: 'controller.button.recents', kind: 'key', keyCode: 187 },
};

export function isControllerDock(value: unknown): value is ControllerDock {
  return value === 'left' || value === 'right' || value === 'bottom';
}

export function isControllerButtonId(value: unknown): value is ControllerButtonId {
  return (
    typeof value === 'string' &&
    (CONTROLLER_BUTTON_IDS as readonly string[]).includes(value)
  );
}

function readButtons(raw: unknown): string[] {
  return Array.isArray(raw) ? raw.filter((id): id is string => typeof id === 'string') : [];
}

/**
 * 合并缺省并逐项容忍：未知 id 丢弃、重复去重、启用为空回退第一代八键、
 * 缺失的已知按钮补进未启用区。与后端 `ControllerPrefs::normalize` 同一口径。
 */
export function resolveControllerPrefs(raw: unknown): ControllerPrefs {
  const source =
    raw && typeof raw === 'object' && !Array.isArray(raw)
      ? (raw as Record<string, unknown>)
      : {};

  const dock = isControllerDock(source.dock) ? source.dock : 'right';
  const autoShow = source.autoShow === true;

  const seen = new Set<string>();
  let enabled = readButtons(source.enabled).filter((id) => {
    if (!isControllerButtonId(id) || seen.has(id)) return false;
    seen.add(id);
    return true;
  }) as ControllerButtonId[];

  if (enabled.length === 0) {
    enabled = [...DEFAULT_CONTROLLER_ENABLED];
    seen.clear();
    for (const id of enabled) seen.add(id);
  }

  const disabled: ControllerButtonId[] = [];
  for (const id of readButtons(source.disabled)) {
    if (!isControllerButtonId(id) || seen.has(id)) continue;
    seen.add(id);
    disabled.push(id);
  }
  for (const id of CONTROLLER_BUTTON_IDS) {
    if (seen.has(id)) continue;
    seen.add(id);
    disabled.push(id);
  }

  return { autoShow, dock, enabled, disabled };
}

/** 已启用数量（设置页摘要用）。 */
export function enabledControllerCount(prefs: ControllerPrefs): number {
  return prefs.enabled.length;
}

/** 某个按钮当前是否启用。 */
export function isControllerButtonEnabled(
  prefs: ControllerPrefs,
  id: ControllerButtonId,
): boolean {
  return prefs.enabled.includes(id);
}

/**
 * 眼睛动作：已启用 → 移到未启用末尾；未启用 → 追加到已启用末尾。
 * 最后一个启用项不允许停用，返回 null。
 */
export function toggleControllerButton(
  prefs: ControllerPrefs,
  id: ControllerButtonId,
): ControllerPrefs | null {
  if (prefs.enabled.includes(id)) {
    if (prefs.enabled.length <= 1) return null;
    return {
      ...prefs,
      enabled: prefs.enabled.filter((item) => item !== id),
      disabled: [...prefs.disabled, id],
    };
  }
  return {
    ...prefs,
    enabled: [...prefs.enabled, id],
    disabled: prefs.disabled.filter((item) => item !== id),
  };
}

/** 跨区拖拽后的落位结果；`zone` 决定放进哪个数组。 */
export function moveControllerButton(
  prefs: ControllerPrefs,
  id: ControllerButtonId,
  zone: 'enabled' | 'disabled',
  index: number,
): ControllerPrefs | null {
  const fromEnabled = prefs.enabled.includes(id);
  if (zone === 'disabled' && fromEnabled && prefs.enabled.length <= 1) return null;

  const enabled = prefs.enabled.filter((item) => item !== id);
  const disabled = prefs.disabled.filter((item) => item !== id);
  if (zone === 'enabled') {
    const target = Math.max(0, Math.min(index, enabled.length));
    enabled.splice(target, 0, id);
  } else {
    const target = Math.max(0, Math.min(index, disabled.length));
    disabled.splice(target, 0, id);
  }
  return { ...prefs, enabled, disabled };
}
