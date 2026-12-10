import test from 'node:test';
import assert from 'node:assert/strict';
import { ACCENTS, inkFor, solidColors } from './theme.ts';

function hexRgb(hex) {
  return [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16));
}

function parseRgb(css) {
  const m = /^rgb\((\d+), (\d+), (\d+)\)$/.exec(css);
  assert.ok(m, `不是 rgb() 取值：${css}`);
  return [Number(m[1]), Number(m[2]), Number(m[3])];
}

function contrast(a, b) {
  const lum = (rgb) => {
    const c = rgb.map((v) => {
      const x = v / 255;
      return x <= 0.03928 ? x / 12.92 : Math.pow((x + 0.055) / 1.055, 2.4);
    });
    return 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
  };
  const [hi, lo] = [lum(a), lum(b)].sort((x, y) => y - x);
  return (hi + 0.05) / (lo + 0.05);
}

test('深色 + 白墨取 90% / 90% / 84%（靛蓝）', () => {
  const s = solidColors('#6366f1', 'dark', '#fff');
  assert.equal(s.solid, 'rgb(89, 92, 217)');
  assert.equal(s.solidInk, 'rgb(239, 240, 254)');
  assert.equal(s.solidHover, 'rgb(83, 86, 202)');
});

test('深色主题八个预设：白墨对比度 ≥4.5，黑墨与实底直通原值', () => {
  for (const { value } of ACCENTS) {
    const ink = inkFor(value);
    const s = solidColors(value, 'dark', ink);
    if (ink === '#fff') {
      const c = contrast(parseRgb(s.solid), parseRgb(s.solidInk));
      assert.ok(c >= 4.5, `${value} 实底墨色 ${c.toFixed(2)}`);
      assert.notEqual(s.solid, value);
      const hover = contrast(parseRgb(s.solidHover), parseRgb(s.solidInk));
      assert.ok(hover >= 5, `${value} 悬停 ${hover.toFixed(2)}`);
    } else {
      assert.equal(s.solid, value);
      assert.equal(s.solidInk, '#000');
      assert.ok(contrast(hexRgb(value), [0, 0, 0]) >= 4.5, `${value} 黑字对比度`);
    }
  }
});

test('浅色主题直通主题色与墨色，悬停保持 88% 压暗', () => {
  const sun = solidColors('#f1c40f', 'light', '#000');
  assert.equal(sun.solid, '#f1c40f');
  assert.equal(sun.solidInk, '#000');
  assert.equal(sun.solidHover, 'rgb(212, 172, 13)');

  const indigo = solidColors('#6366f1', 'light', '#fff');
  assert.equal(indigo.solid, '#6366f1');
  assert.equal(indigo.solidInk, '#fff');
});

test('深色自定义深色（#312e81）：白墨退让后仍不低于 4.5', () => {
  const s = solidColors('#312e81', 'dark', '#fff');
  assert.notEqual(s.solid, '#312e81');
  assert.notEqual(s.solidInk, 'rgb(255, 255, 255)');
  const c = contrast(parseRgb(s.solid), parseRgb(s.solidInk));
  assert.ok(c >= 4.5, `对比度 ${c.toFixed(2)}`);
});

test('深色自定义亮色（#fde047）：保持主题色实底与黑墨', () => {
  const s = solidColors('#fde047', 'dark', '#000');
  assert.equal(s.solid, '#fde047');
  assert.equal(s.solidInk, '#000');
});
