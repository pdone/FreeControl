import test from 'node:test';
import assert from 'node:assert/strict';
import {
  CONTROLLER_BUTTON_IDS,
  CONTROLLER_BUTTON_META,
  DEFAULT_CONTROLLER_PREFS,
  moveControllerButton,
  resolveControllerPrefs,
  toggleControllerButton,
} from './controllerPrefs.ts';

test('默认启用第一代八键，最近任务停用', () => {
  assert.equal(CONTROLLER_BUTTON_IDS.length, 9);
  assert.deepEqual(DEFAULT_CONTROLLER_PREFS.enabled, CONTROLLER_BUTTON_IDS.slice(0, 8));
  assert.deepEqual(DEFAULT_CONTROLLER_PREFS.disabled, ['recents']);
  assert.equal(DEFAULT_CONTROLLER_PREFS.autoShow, false);
  assert.equal(DEFAULT_CONTROLLER_PREFS.dock, 'right');
});

test('存量显式取值不被改写', () => {
  const prefs = resolveControllerPrefs({ dock: 'left' });
  assert.equal(prefs.dock, 'left');
});

test('九个按钮都有文案与动作映射', () => {
  for (const id of CONTROLLER_BUTTON_IDS) {
    const meta = CONTROLLER_BUTTON_META[id];
    assert.ok(meta, `${id} 缺少动作元数据`);
    assert.ok(meta.labelKey.startsWith('controller.button.'), `${id} 文案键异常`);
    if (meta.kind === 'key') {
      assert.equal(typeof meta.keyCode, 'number', `${id} 缺少 keycode`);
      assert.ok(meta.keyCode > 0);
    } else {
      assert.equal(id, 'screenshot');
    }
  }
  for (const id of ['home', 'back', 'menu', 'screenshot', 'volumeUp', 'volumeDown', 'mute', 'power', 'recents']) {
    assert.ok(CONTROLLER_BUTTON_META[id], `目录缺少 ${id}`);
  }
});

test('缺省、非法结构与未知位置回退默认', () => {
  for (const raw of [undefined, null, 'x', 42, [], {}]) {
    assert.deepEqual(resolveControllerPrefs(raw), DEFAULT_CONTROLLER_PREFS);
  }
  const prefs = resolveControllerPrefs({
    autoShow: 'yes',
    dock: 'top',
    enabled: [],
    disabled: [],
  });
  assert.equal(prefs.autoShow, false);
  assert.equal(prefs.dock, 'right');
  assert.deepEqual(prefs.enabled, CONTROLLER_BUTTON_IDS.slice(0, 8));
  assert.deepEqual(prefs.disabled, ['recents']);
});

test('未知按钮丢弃、重复去重、缺失项补到未启用', () => {
  const prefs = resolveControllerPrefs({
    enabled: ['home', 'home', 'nope'],
    disabled: ['home', 'back', 'recents', 'recents'],
  });
  assert.deepEqual(prefs.enabled, ['home']);
  assert.deepEqual(prefs.disabled.slice(0, 2), ['back', 'recents']);
  assert.equal(prefs.disabled.length, 8);
  assert.ok(!prefs.disabled.includes('home'));
});

test('眼睛：移到另一组末尾，最后一项拒绝停用', () => {
  const toggled = toggleControllerButton(DEFAULT_CONTROLLER_PREFS, 'home');
  assert.deepEqual(toggled.enabled[0], 'back');
  assert.equal(toggled.disabled.at(-1), 'home');

  const readded = toggleControllerButton(toggled, 'recents');
  assert.equal(readded.enabled.at(-1), 'recents');
  assert.ok(!readded.disabled.includes('recents'));

  const onlyOne = {
    ...DEFAULT_CONTROLLER_PREFS,
    enabled: ['home'],
    disabled: CONTROLLER_BUTTON_IDS.slice(1),
  };
  assert.equal(toggleControllerButton(onlyOne, 'home'), null);
});

test('跨区拖拽按目标位置插入，最后一项不能拖走', () => {
  const moved = moveControllerButton(DEFAULT_CONTROLLER_PREFS, 'home', 'disabled', 1);
  assert.deepEqual(moved.enabled[0], 'back');
  assert.deepEqual(moved.disabled.slice(0, 2), ['recents', 'home']);

  const backToEnabled = moveControllerButton(moved, 'home', 'enabled', 0);
  assert.equal(backToEnabled.enabled[0], 'home');

  const onlyOne = {
    ...DEFAULT_CONTROLLER_PREFS,
    enabled: ['home'],
    disabled: CONTROLLER_BUTTON_IDS.slice(1),
  };
  assert.equal(moveControllerButton(onlyOne, 'home', 'disabled', 0), null);
});
