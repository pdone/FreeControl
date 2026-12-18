// 侧边栏与全局参数分组的展开状态记忆（纯本地界面状态，不写入 config.json）。
// 读写全部包 try/catch：存储不可用或值非法时按默认状态工作，不阻塞导航交互。
export const NAV_GLOBAL_EXPANDED_KEY = 'freecontrol-ui-nav-global-expanded';
export const SIDEBAR_COLLAPSED_KEY = 'freecontrol-ui-sidebar-collapsed';

export type NavPrefStorage = Pick<Storage, 'getItem' | 'setItem'>;

function defaultStorage(): NavPrefStorage | null {
  try {
    return typeof localStorage === 'undefined' ? null : localStorage;
  } catch {
    return null;
  }
}

/** 全局参数分组是否展开：仅 `'0'` 为收起，缺省、非法值与读取异常均按展开。 */
export function readGroupExpanded(storage: NavPrefStorage | null = defaultStorage()): boolean {
  if (!storage) return true;
  try {
    return storage.getItem(NAV_GLOBAL_EXPANDED_KEY) !== '0';
  } catch {
    return true;
  }
}

export function writeGroupExpanded(
  open: boolean,
  storage: NavPrefStorage | null = defaultStorage(),
): void {
  if (!storage) return;
  try {
    storage.setItem(NAV_GLOBAL_EXPANDED_KEY, open ? '1' : '0');
  } catch {
    // 存储不可用时仅本次不保留。
  }
}

/** 侧边栏是否收起：仅 `'1'` 为收起，缺省、非法值与读取异常均按展开。 */
export function readSidebarCollapsed(storage: NavPrefStorage | null = defaultStorage()): boolean {
  if (!storage) return false;
  try {
    return storage.getItem(SIDEBAR_COLLAPSED_KEY) === '1';
  } catch {
    return false;
  }
}

export function writeSidebarCollapsed(
  collapsed: boolean,
  storage: NavPrefStorage | null = defaultStorage(),
): void {
  if (!storage) return;
  try {
    storage.setItem(SIDEBAR_COLLAPSED_KEY, collapsed ? '1' : '0');
  } catch {
    // 存储不可用时仅本次不保留。
  }
}
