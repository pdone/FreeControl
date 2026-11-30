import type { LauncherPrefs } from './types';

/** 出厂偏好：应用列表「新窗口打开」默认落到虚拟显示器。 */
export const DEFAULT_LAUNCHER_PREFS: LauncherPrefs = {
  virtualDisplayDefault: true,
};

/** 配置里的启动偏好；缺字段（旧配置）按出厂开启处理。 */
export function launcherOf(
  config: { launcher?: LauncherPrefs } | null | undefined,
): LauncherPrefs {
  return config?.launcher ?? DEFAULT_LAUNCHER_PREFS;
}

/** 写入启动偏好：返回新配置对象，原对象不改（供 store 的不可变更新复用）。 */
export function withVirtualDisplayDefault<T extends { launcher?: LauncherPrefs }>(
  config: T,
  virtualDisplayDefault: boolean,
): T {
  return {
    ...config,
    launcher: { ...launcherOf(config), virtualDisplayDefault },
  };
}
