import test from 'node:test';
import assert from 'node:assert/strict';
import {
  DEFAULT_LAUNCHER_PREFS,
  launcherOf,
  withVirtualDisplayDefault,
} from './launcher.ts';

test('缺字段时按出厂开启读取', () => {
  assert.equal(launcherOf(null).virtualDisplayDefault, true);
  assert.equal(launcherOf({}).virtualDisplayDefault, true);
  assert.equal(DEFAULT_LAUNCHER_PREFS.virtualDisplayDefault, true);
});

test('已有取值原样读出', () => {
  assert.equal(
    launcherOf({ launcher: { virtualDisplayDefault: false } }).virtualDisplayDefault,
    false,
  );
});

test('写入后 config.launcher.virtualDisplayDefault 更新且不改原对象', () => {
  const before = { launcher: { virtualDisplayDefault: true }, other: 1 };
  const after = withVirtualDisplayDefault(before, false);

  assert.equal(after.launcher.virtualDisplayDefault, false);
  assert.equal(after.other, 1);
  assert.equal(before.launcher.virtualDisplayDefault, true, '原对象不被修改');
});

test('缺 launcher 段时写入会补全该段', () => {
  const after = withVirtualDisplayDefault({}, false);
  assert.equal(after.launcher.virtualDisplayDefault, false);
});
