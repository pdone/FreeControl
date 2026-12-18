import test from 'node:test';
import assert from 'node:assert/strict';
import {
  DEFAULT_DEVICE_PAGE_CONTROLS,
  DEVICE_PAGE_CONTROL_IDS,
  allDevicePageControlsHidden,
  allDevicePageControlsVisible,
  resolveDevicePageControls,
} from './devicePageControls.ts';

test('缺省与非法结构全部显示', () => {
  for (const raw of [undefined, null, 'hidden', 42, [], {}]) {
    assert.deepEqual(resolveDevicePageControls(raw), DEFAULT_DEVICE_PAGE_CONTROLS);
  }
});

test('只认显式 false，缺键与非布尔按显示', () => {
  const controls = resolveDevicePageControls({
    connectAll: false,
    sort: false,
    params: 'false',
    displayMode: null,
    commandPreview: 'no',
    unknown: false,
  });
  assert.equal(controls.connectAll, false);
  assert.equal(controls.sort, false);
  assert.equal(controls.disconnectAll, true);
  assert.equal(controls.params, true);
  assert.equal(controls.displayMode, true);
  assert.equal(controls.appList, true);
  assert.equal(controls.controller, true);
  assert.equal(controls.delete, true);
  assert.equal(controls.dragHandle, true);
  assert.equal(controls.deviceIdentifier, true);
  assert.equal(controls.connectionKind, true);
  assert.equal(controls.deviceStatus, true);
  assert.equal(controls.lastConnected, true);
  assert.equal(controls.commandPreview, true);
});

test('老配置只有旧八键时新增五字段与命令预览按显示补齐', () => {
  const controls = resolveDevicePageControls({
    connectAll: false,
    disconnectAll: false,
    sort: false,
    displayMode: false,
    appList: false,
    params: false,
    controller: false,
    delete: false,
  });
  assert.equal(controls.connectAll, false);
  assert.equal(controls.delete, false);
  assert.equal(controls.dragHandle, true);
  assert.equal(controls.deviceIdentifier, true);
  assert.equal(controls.connectionKind, true);
  assert.equal(controls.deviceStatus, true);
  assert.equal(controls.lastConnected, true);
  assert.equal(controls.commandPreview, true);
});

test('新增五字段逐项只认显式 false', () => {
  const controls = resolveDevicePageControls({
    dragHandle: false,
    deviceIdentifier: false,
    connectionKind: 'false',
    deviceStatus: null,
    lastConnected: 0,
  });
  assert.equal(controls.dragHandle, false);
  assert.equal(controls.deviceIdentifier, false);
  assert.equal(controls.connectionKind, true);
  assert.equal(controls.deviceStatus, true);
  assert.equal(controls.lastConnected, true);
  assert.equal(controls.connectAll, true);
  assert.equal(controls.commandPreview, true);
});

test('命令预览只认显式 false', () => {
  assert.equal(resolveDevicePageControls({ commandPreview: false }).commandPreview, false);
  assert.equal(resolveDevicePageControls({ commandPreview: true }).commandPreview, true);
  assert.equal(resolveDevicePageControls({ commandPreview: 'false' }).commandPreview, true);
  assert.equal(
    resolveDevicePageControls({ connectAll: false }).commandPreview,
    true,
  );
});

test('全显判定只随十四项变化', () => {
  assert.equal(DEVICE_PAGE_CONTROL_IDS.length, 14);
  assert.equal(allDevicePageControlsVisible(DEFAULT_DEVICE_PAGE_CONTROLS), true);
  for (const id of DEVICE_PAGE_CONTROL_IDS) {
    assert.equal(
      allDevicePageControlsVisible({ ...DEFAULT_DEVICE_PAGE_CONTROLS, [id]: false }),
      false,
    );
  }
});

test('全隐判定只随十四项变化', () => {
  const hidden = { ...DEFAULT_DEVICE_PAGE_CONTROLS };
  for (const id of DEVICE_PAGE_CONTROL_IDS) hidden[id] = false;
  assert.equal(allDevicePageControlsHidden(hidden), true);
  assert.equal(allDevicePageControlsHidden(DEFAULT_DEVICE_PAGE_CONTROLS), false);
  assert.equal(allDevicePageControlsHidden({ ...hidden, params: true }), false);
  assert.equal(allDevicePageControlsHidden({ ...hidden, lastConnected: true }), false);
  assert.equal(allDevicePageControlsHidden({ ...hidden, commandPreview: true }), false);
});
