import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { BUILTIN_DEFAULTS } from './defaults.ts';
import {
  appRequestsVirtualDisplay,
  buildArgs,
  mergeParams,
  mergeParamsForApp,
  normalizeAppOpenSource,
} from './command.ts';

const fixture = JSON.parse(
  readFileSync(new URL('../../tests/fixtures/local-control-argv.json', import.meta.url), 'utf8'),
);

function deviceKeysOf(override) {
  if (!override || override.enabled === false) return [];
  return Object.entries(override.values ?? {}).flatMap(([group, values]) =>
    values && typeof values === 'object' && !Array.isArray(values)
      ? Object.keys(values).map((key) => `${group}.${key}`)
      : [],
  );
}

test('argv fixture base stays aligned with built-in defaults', () => {
  assert.equal(fixture.version, 1);
  assert.deepEqual(fixture.base, BUILTIN_DEFAULTS);
  assert.equal(new Set(fixture.cases.map((item) => item.name)).size, fixture.cases.length);
});

for (const item of fixture.cases) {
  test(`argv fixture: ${item.name}`, () => {
    let params = mergeParams(fixture.base, item.global);
    if (item.override && item.override.enabled !== false) {
      params = mergeParams(params, item.override.values);
    }
    const errors = Object.fromEntries(item.errors.map((key) => [key, 'invalid']));
    const actual = buildArgs(params, errors, new Set(deviceKeysOf(item.override)));
    assert.deepEqual(actual, item.expected);
  });
}

// ── 应用参数（app-launch-per-app-params）──────────────────────

function keysOf(values) {
  return deviceKeysOf({ enabled: true, values });
}

/** 复刻 store 的拼装口径：全局 ← 设备 ← 应用，再归一显示源，受保护键含归一的 ref。 */
function appArgs(globalDefaults, deviceValues, appValues) {
  const merged = mergeParamsForApp(
    mergeParams(globalDefaults, deviceValues),
    appValues,
  );
  const keys = new Set([...keysOf(deviceValues), ...keysOf(appValues)]);
  for (const key of normalizeAppOpenSource(merged)) keys.add(key);
  return buildArgs(merged, undefined, keys);
}

test('应用参数覆盖设备与全局，未设置项回落', () => {
  const device = mergeParams(BUILTIN_DEFAULTS, { video: { maxFps: 30, bitrate: 10 } });
  const params = mergeParamsForApp(device, { video: { bitrate: 4 } });

  assert.equal(params.video.bitrate, 4, '应用覆盖设备与全局');
  assert.equal(params.video.maxFps, 30, '未设置项沿用设备参数');
  assert.equal(params.source.displayMode, BUILTIN_DEFAULTS.source.displayMode);
});

test('同一 flag 只保留应用项，设备与全局同名项被去重', () => {
  const args = appArgs(
    { ...BUILTIN_DEFAULTS, video: { bitrate: 10 } },
    { video: { maxFps: 30 } },
    { video: { bitrate: 4 } },
  );

  assert.ok(args.includes('-b 4M'), '应用码率');
  assert.ok(!args.includes('-b 10M'), '全局同名项不出现');
  assert.ok(args.includes('--max-fps=30'), '设备侧未冲突项保留');
});

test('应用设置尺寸即以虚拟显示器启动且不下发 --display-id', () => {
  const args = appArgs(BUILTIN_DEFAULTS, { source: { displayId: 2 } }, {
    source: { newDisplayRes: '800x600' },
  });

  assert.ok(args.includes('--new-display=800x600'));
  assert.ok(!args.some((a) => a.startsWith('--display-id')), '虚拟显示器下不下发 --display-id');
});

test('设备 flex 叠加应用尺寸时保留 flex', () => {
  const device = mergeParams(BUILTIN_DEFAULTS, { source: { displayMode: 'flex' } });
  const params = mergeParamsForApp(device, { source: { newDisplayRes: '800x600' } });
  assert.equal(params.source.displayMode, 'flex');

  const args = appArgs(BUILTIN_DEFAULTS, { source: { displayMode: 'flex' } }, {
    source: { newDisplayRes: '800x600' },
  });
  assert.ok(args.includes('--new-display=800x600'));
  assert.ok(args.includes('--flex-display'));
});

test('应用虚拟化时全局 --new-display 被去重，只保留应用尺寸', () => {
  const args = appArgs(
    { ...BUILTIN_DEFAULTS, source: { displayMode: 'new', newDisplayRes: '1920x1080' } },
    {},
    { source: { newDisplayRes: '1280x720' } },
  );

  assert.deepEqual(
    args.filter((a) => a.startsWith('--new-display')),
    ['--new-display=1280x720'],
  );
});

test('应用尺寸为空串不触发虚拟化', () => {
  assert.equal(appRequestsVirtualDisplay({ source: { newDisplayRes: '  ' } }), false);
  const params = mergeParamsForApp(BUILTIN_DEFAULTS, { source: { newDisplayRes: '' } });
  assert.equal(params.source.displayMode, BUILTIN_DEFAULTS.source.displayMode);
});

// ── 应用列表「打开」的显示源归一（app-launch-per-app-params D7/D8）────────────────

test('应用打开始终以普通虚拟显示器启动，并剔除显示 ID', () => {
  const args = appArgs(
    { ...BUILTIN_DEFAULTS, source: { displayMode: 'main', displayId: 2 } },
    {},
    {},
  );
  assert.ok(args.includes('--new-display'));
  assert.ok(!args.some((a) => a.startsWith('--display-id')));
});

test('设备 Flex 在应用打开时保留', () => {
  const args = appArgs(BUILTIN_DEFAULTS, { source: { displayMode: 'flex' } }, {});
  assert.ok(args.includes('--new-display'));
  assert.ok(args.includes('--flex-display'));
});

test('应用打开剔除摄像头源与无窗口', () => {
  const args = appArgs(
    { ...BUILTIN_DEFAULTS, source: { videoSource: 'camera' }, record: { noWindow: true } },
    {},
    {},
  );
  assert.ok(!args.includes('--video-source=camera'));
  assert.ok(!args.includes('--no-window'));
  assert.ok(args.includes('--new-display'));
});

test('显示源归一不改写原始配置', () => {
  const global = mergeParams(BUILTIN_DEFAULTS, {
    source: { displayMode: 'main', displayId: 2, videoSource: 'camera' },
    record: { noWindow: true },
  });
  const before = JSON.stringify(global);
  const merged = mergeParamsForApp(global, {});
  normalizeAppOpenSource(merged);
  assert.equal(JSON.stringify(global), before, '合并副本被改写，原配置保持不变');
});

test('应用参数设置输入法显示策略时下发 --display-ime-policy', () => {
  const args = appArgs(BUILTIN_DEFAULTS, {}, { source: { displayImePolicy: 'hide' } });
  assert.ok(args.includes('--display-ime-policy=hide'));
});

test('主屏与摄像头源不下发 --display-ime-policy', () => {
  const main = buildArgs(
    mergeParams(BUILTIN_DEFAULTS, { source: { displayImePolicy: 'local' } }),
  );
  assert.ok(!main.some((a) => a.startsWith('--display-ime-policy')));

  const camera = buildArgs(
    mergeParams(BUILTIN_DEFAULTS, {
      source: { videoSource: 'camera', displayImePolicy: 'local' },
    }),
  );
  assert.ok(!camera.some((a) => a.startsWith('--display-ime-policy')));

  const virtual = buildArgs(
    mergeParams(BUILTIN_DEFAULTS, {
      source: { displayMode: 'new', displayImePolicy: 'local' },
    }),
  );
  assert.ok(virtual.includes('--display-ime-policy=local'));
});

// ── 输入模式默认值与跳过判定（change default-keyboard-uhid）────────────────

test('出厂命令下发 --keyboard=uhid，鼠标与手柄不下发', () => {
  const args = buildArgs(BUILTIN_DEFAULTS);
  assert.ok(args.includes('--keyboard=uhid'));
  assert.ok(!args.some((a) => a.startsWith('--mouse')));
  assert.ok(!args.some((a) => a.startsWith('--gamepad')));
});

test('显式选择 sdk 不产生 --keyboard，uhid 与其它取值照常下发', () => {
  const sdk = buildArgs(mergeParams(BUILTIN_DEFAULTS, { control: { keyboard: 'sdk' } }));
  assert.ok(!sdk.some((a) => a.startsWith('--keyboard')));

  for (const mode of ['uhid', 'aoa', 'disabled']) {
    const args = buildArgs(mergeParams(BUILTIN_DEFAULTS, { control: { keyboard: mode } }));
    assert.ok(args.includes(`--keyboard=${mode}`), mode);
  }
});

test('鼠标与手柄默认仍按 scrcpy 默认跳过，非默认取值照常下发', () => {
  const args = buildArgs(
    mergeParams(BUILTIN_DEFAULTS, { control: { mouse: 'uhid', gamepad: 'uhid' } }),
  );
  assert.ok(args.includes('--keyboard=uhid'));
  assert.ok(args.includes('--mouse=uhid'));
  assert.ok(args.includes('--gamepad=uhid'));
});

test('全局默认 uhid 被设备覆盖为 sdk 时不下发 --keyboard', () => {
  const params = mergeParams(mergeParams(BUILTIN_DEFAULTS, {}), {
    control: { keyboard: 'sdk' },
  });
  const args = buildArgs(params, undefined, new Set(['control.keyboard']));
  assert.ok(!args.some((a) => a.startsWith('--keyboard')));
});

test('设备覆盖 uhid 时同名 flag 只保留一份', () => {
  const params = mergeParams(mergeParams(BUILTIN_DEFAULTS, {}), {
    control: { keyboard: 'uhid' },
  });
  const args = buildArgs(params, undefined, new Set(['control.keyboard']));
  assert.equal(args.filter((a) => a.startsWith('--keyboard')).length, 1);
  assert.ok(args.includes('--keyboard=uhid'));
});
