import type { DevicePageControlId, DevicePageControls } from './types';

/** 设备页八个入口、五个设备卡片字段与底部命令条的固定显示顺序；弹窗分组与遍历共用。 */
export const DEVICE_PAGE_CONTROL_IDS = [
  'connectAll',
  'disconnectAll',
  'sort',
  'displayMode',
  'appList',
  'params',
  'controller',
  'delete',
  'dragHandle',
  'deviceIdentifier',
  'connectionKind',
  'deviceStatus',
  'lastConnected',
  'commandPreview',
] as const satisfies readonly DevicePageControlId[];

export const DEFAULT_DEVICE_PAGE_CONTROLS: DevicePageControls = {
  connectAll: true,
  disconnectAll: true,
  sort: true,
  displayMode: true,
  appList: true,
  params: true,
  controller: true,
  delete: true,
  dragHandle: true,
  deviceIdentifier: true,
  connectionKind: true,
  deviceStatus: true,
  lastConnected: true,
  commandPreview: true,
};

/**
 * 合并缺省并逐项容忍：只有显式 `false` 才隐藏；缺键、非布尔、整段非对象一律显示。
 *
 * 后端已有同样的兜底；这里保证前端兜底快照、老配置与测试路径得到同一结果，
 * 组件不必为「读到没见过的形状」准备分支。
 */
export function resolveDevicePageControls(raw: unknown): DevicePageControls {
  const source =
    raw && typeof raw === 'object' && !Array.isArray(raw)
      ? (raw as Record<string, unknown>)
      : {};
  const controls = { ...DEFAULT_DEVICE_PAGE_CONTROLS };
  for (const id of DEVICE_PAGE_CONTROL_IDS) {
    controls[id] = source[id] !== false;
  }
  return controls;
}

export function allDevicePageControlsVisible(controls: DevicePageControls): boolean {
  return DEVICE_PAGE_CONTROL_IDS.every((id) => controls[id]);
}

export function allDevicePageControlsHidden(controls: DevicePageControls): boolean {
  return DEVICE_PAGE_CONTROL_IDS.every((id) => controls[id] === false);
}
