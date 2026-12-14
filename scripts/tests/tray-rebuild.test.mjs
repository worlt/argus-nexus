import assert from 'node:assert/strict';
import { test } from 'node:test';
import { checkGpuGrowth, checkWindowLifetime } from '../lib/tray-rebuild.mjs';

const event = (event, hwnd = 1) => ({event, hwnd});
const bitmap = event('gpu-composed-present');
const first = {...event('gpu-first-present'), path: 'direct-composition', us: 1};
const gone = event('windowGone');

test('each tray lifetime owns its bitmap even with resize, early submission and HWND reuse', () => {
  const closed = [bitmap, first, event('shown'), bitmap, event('gpu-composed-release'), gone];
  checkWindowLifetime(closed, 1, true);
  const reused = [bitmap, first, event('gpu-composed-release', 2), gone];
  assert.throws(() => checkWindowLifetime(reused, 1, true), /one composition release/);
  assert.throws(() => checkWindowLifetime([...closed, event('gpu-composed-release')], 1, true), /one composition release/);
  assert.throws(() => checkWindowLifetime([first, event('gpu-composed-release'), bitmap, gone], 1, true), /released before/);
  assert.throws(() => checkWindowLifetime([bitmap, first, gone, event('gpu-composed-release')], 1, true), /after window destruction/);
});

test('fallback and process exit need no bitmap release but still need one successful frame', () => {
  checkWindowLifetime([{...first, path: 'swap-chain'}, event('gpu-composed-present', 2), gone], 1, true);
  for (const end of [[], [gone]]) {
    checkWindowLifetime([bitmap, first, ...end], 1, false);
    for (const frames of [[], [first, first], [{...first, hwnd: 2}]]) {
      assert.throws(() => checkWindowLifetime([...frames, ...end], 1, false), /one first present/);
    }
  }
  assert.throws(() => checkWindowLifetime([gone, first], 1, true), /after window destruction/);
});

const round = (gpuLocal, ...extended) => ({usage: {settled: {gpuLocal}, extended: extended.map(gpuLocal => ({gpuLocal}))}});

test('GPU guard compares every final reading to round one, allowing exactly 8 MiB', () => {
  const limit = 8 * 1024 * 1024;
  checkGpuGrowth([round(0), round(limit)]);
  checkGpuGrowth([round(0, 1), round(2 * limit, 1)]);
  assert.throws(() => checkGpuGrowth([round(0), round(limit), round(limit + 1), round(0)]), /grew/);
  assert.throws(() => checkGpuGrowth([round(0), round(0, limit + 1)]), /grew/);
  assert.throws(() => checkGpuGrowth([round(0), round(0, null)]), /missing/);
});
