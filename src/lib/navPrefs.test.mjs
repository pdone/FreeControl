import test from 'node:test';
import assert from 'node:assert/strict';
import {
  NAV_GLOBAL_EXPANDED_KEY,
  SIDEBAR_COLLAPSED_KEY,
  readGroupExpanded,
  readSidebarCollapsed,
  writeGroupExpanded,
  writeSidebarCollapsed,
} from './navPrefs.ts';

function memStorage(init = {}) {
  const map = new Map(Object.entries(init));
  return {
    map,
    getItem: (key) => (map.has(key) ? map.get(key) : null),
    setItem: (key, value) => {
      map.set(key, String(value));
    },
  };
}

const throwingStorage = {
  getItem() {
    throw new Error('blocked');
  },
  setItem() {
    throw new Error('blocked');
  },
};

test('键名与设计一致', () => {
  assert.equal(NAV_GLOBAL_EXPANDED_KEY, 'freecontrol-ui-nav-global-expanded');
  assert.equal(SIDEBAR_COLLAPSED_KEY, 'freecontrol-ui-sidebar-collapsed');
});

test('无记录时默认分组展开、侧栏未收起', () => {
  const storage = memStorage();
  assert.equal(readGroupExpanded(storage), true);
  assert.equal(readSidebarCollapsed(storage), false);
  assert.equal(readGroupExpanded(null), true);
  assert.equal(readSidebarCollapsed(null), false);
});

test('分组状态只认 0 为收起，其余按展开', () => {
  assert.equal(readGroupExpanded(memStorage({ [NAV_GLOBAL_EXPANDED_KEY]: '0' })), false);
  assert.equal(readGroupExpanded(memStorage({ [NAV_GLOBAL_EXPANDED_KEY]: '1' })), true);
  for (const value of ['', 'false', '收起', '00']) {
    assert.equal(readGroupExpanded(memStorage({ [NAV_GLOBAL_EXPANDED_KEY]: value })), true);
  }
});

test('侧栏状态只认 1 为收起，其余按展开', () => {
  assert.equal(readSidebarCollapsed(memStorage({ [SIDEBAR_COLLAPSED_KEY]: '1' })), true);
  assert.equal(readSidebarCollapsed(memStorage({ [SIDEBAR_COLLAPSED_KEY]: '0' })), false);
  for (const value of ['', 'true', '收起', '11']) {
    assert.equal(readSidebarCollapsed(memStorage({ [SIDEBAR_COLLAPSED_KEY]: value })), false);
  }
});

test('写入分组状态使用 1 / 0', () => {
  const storage = memStorage();
  writeGroupExpanded(false, storage);
  assert.equal(storage.map.get(NAV_GLOBAL_EXPANDED_KEY), '0');
  writeGroupExpanded(true, storage);
  assert.equal(storage.map.get(NAV_GLOBAL_EXPANDED_KEY), '1');
});

test('写入侧栏状态使用 1 / 0', () => {
  const storage = memStorage();
  writeSidebarCollapsed(true, storage);
  assert.equal(storage.map.get(SIDEBAR_COLLAPSED_KEY), '1');
  writeSidebarCollapsed(false, storage);
  assert.equal(storage.map.get(SIDEBAR_COLLAPSED_KEY), '0');
});

test('存储抛错时读取回退默认、写入不抛出', () => {
  assert.equal(readGroupExpanded(throwingStorage), true);
  assert.equal(readSidebarCollapsed(throwingStorage), false);
  assert.doesNotThrow(() => writeGroupExpanded(false, throwingStorage));
  assert.doesNotThrow(() => writeSidebarCollapsed(true, throwingStorage));
  assert.doesNotThrow(() => writeGroupExpanded(false, null));
  assert.doesNotThrow(() => writeSidebarCollapsed(true, null));
});
