import assert from 'node:assert/strict';

// Bound each lifetime by wake requests, not shown events: the renderer can
// submit before the probe observes the window, and Windows can reuse an HWND.
export function checkWindowLifetime(events, hwnd, trayClose) {
  const window = events.filter(e => e.hwnd === hwnd);
  const first = window.filter(e => e.event === 'gpu-first-present');
  assert.equal(first.length, 1, `expected one first present for HWND ${hwnd}`);
  assert(Number.isFinite(first[0].us) && first[0].us >= 0 && ['swap-chain', 'direct-composition'].includes(first[0].path));
  const gone = window.findIndex(e => e.event === 'windowGone');
  const submitted = window.indexOf(first[0]);
  assert(gone < 0 || submitted < gone, 'first present after window destruction');

  // Process exit need not suspend the last window. A fallback may never
  // attach a bitmap, and a resize can attach more than one per lifetime.
  const bitmap = window.findLastIndex(e => e.event === 'gpu-composed-present');
  if (!trayClose || bitmap < 0) return;
  const releases = window.filter(e => e.event === 'gpu-composed-release');
  assert.equal(releases.length, 1, `expected one composition release before wake for HWND ${hwnd}`);
  const released = window.indexOf(releases[0]);
  assert(released > Math.max(bitmap, submitted), 'composition released before last bitmap or first present');
  assert(gone < 0 || released < gone, 'composition released after window destruction');
}

export function checkGpuGrowth(results) {
  const gpuLocal = results.map(({usage}) => (usage.extended?.at(-1) ?? usage.settled).gpuLocal);
  assert(gpuLocal.length >= 2 && gpuLocal.every(Number.isFinite), 'missing per-process GPU local memory samples');
  const mib = 1024 * 1024;
  assert(Math.max(...gpuLocal) <= gpuLocal[0] + 8 * mib,
    `GPU local memory grew across window lifetimes: ${gpuLocal.map(bytes => (bytes / mib).toFixed(2)).join(', ')} MiB`);
}
