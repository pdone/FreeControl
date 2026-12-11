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
});

test('全显判定只随八项变化', () => {
  assert.equal(DEVICE_PAGE_CONTROL_IDS.length, 8);
  assert.equal(allDevicePageControlsVisible(DEFAULT_DEVICE_PAGE_CONTROLS), true);
  for (const id of DEVICE_PAGE_CONTROL_IDS) {
    assert.equal(
      allDevicePageControlsVisible({ ...DEFAULT_DEVICE_PAGE_CONTROLS, [id]: false }),
      false,
    );
  }
});

test('全隐判定只随八项变化', () => {
  const hidden = { ...DEFAULT_DEVICE_PAGE_CONTROLS };
  for (const id of DEVICE_PAGE_CONTROL_IDS) hidden[id] = false;
  assert.equal(allDevicePageControlsHidden(hidden), true);
  assert.equal(allDevicePageControlsHidden(DEFAULT_DEVICE_PAGE_CONTROLS), false);
  assert.equal(allDevicePageControlsHidden({ ...hidden, params: true }), false);
});
