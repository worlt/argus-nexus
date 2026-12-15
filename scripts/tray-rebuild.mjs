// Exercise the real WM_CLOSE path. Only the owned probe displays the rebuilt window.
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { once } from 'node:events';
import { mkdirSync, mkdtempSync, writeFileSync, existsSync, readdirSync, statSync, readFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { resolve } from 'node:path';
import { createInterface } from 'node:readline';
import { setTimeout as sleep } from 'node:timers/promises';
import { cleanupTestProfile, testDirectories, testIdentifier } from './lib/owned-test.mjs';
import { checkWindowLifetime, checkGpuGrowth } from './lib/tray-rebuild.mjs';
import { windowProbe } from './lib/window-probe.mjs';

process.chdir(resolve(import.meta.dirname, '..'));
const rounds = Number(process.argv[2] ?? 20);
assert(Number.isSafeInteger(rounds) && rounds > 0 && rounds <= 100);
const available = ['tray', 'desktop', 'taskbar', 'history'];
const selection = process.argv.find(arg => arg.startsWith('--components='));
const live = !!selection || process.argv.includes('--components');
const components = selection ? selection.slice('--components='.length).split(',') : live ? available : [];
assert(components.every(name => available.includes(name)), 'unknown component');
const [tray, desktop, taskbar, history] = available.map(name => components.includes(name));
const option = name => process.argv.slice(3).find(arg=>arg.startsWith(`--${name}=`))?.slice(name.length+3);
const executable = resolve(option('exe') ?? 'target/debug/argus.exe');
const sha256 = createHash('sha256').update(readFileSync(executable)).digest('hex');
const interactions = process.argv.includes('--interactions');
const profile = process.argv.includes('--memory');
const checkDevice = process.argv.includes('--check-device');
const guardGpuGrowth = process.argv.includes('--check-gpu-growth');
const software = process.argv.includes('--software-rendering');
const recovery = Number(option('recovery-seconds') ?? 0);
const hiddenSeconds = Number(option('hidden-seconds') ?? 0);
assert(Number.isInteger(recovery) && recovery >= 0 && recovery <= 3600);
assert(hiddenSeconds === 0 || (Number.isInteger(hiddenSeconds) && hiddenSeconds >= 10 && hiddenSeconds <= 3600));
assert(!(recovery || hiddenSeconds) || (profile && live), 'extended sampling requires --components and --memory');
assert(!checkDevice || live || interactions, 'device check needs --components or --interactions');
if (guardGpuGrowth) {
  assert(live && profile && rounds >= 2, 'GPU growth check needs at least two rounds with --components and --memory');
  assert(!checkDevice && process.env.ARGUS_GPUI_DIAGNOSTICS === undefined && process.env.ARGUS_GPUI_FRAME_TRACE === undefined,
    'run the GPU growth check separately from diagnostics and frame tracing');
}
assert(!interactions || (!live && rounds >= 4), 'use at least 4 fixture rounds for --interactions');
const output = resolve('target/native-validation');
mkdirSync(output, { recursive: true });
const root = mkdtempSync(resolve(output, 'tray-rebuild-'));
const env = { ...process.env, ARGUS_TEST_DATA_ROOT: root, ARGUS_TEST_TRAY_DELAY_MS: '1', ARGUS_TEST_HISTORY: history ? '1' : '0', ARGUS_TEST_KEEP_MAIN: '0' };
if (checkDevice) env.ARGUS_GPUI_DIAGNOSTICS = '1';
const id = testIdentifier(`tray-rebuild-${process.pid}`);
const [config, local] = testDirectories(id, env);
mkdirSync(config, { recursive: true });
writeFileSync(resolve(config, 'settings.json'), JSON.stringify({
  language: 'zh-CN', onboarding: 1, closeToTray: true, ultraLightweight: true,
  ...(software ? {hardwareAcceleration:false} : {}),
  updateCheck: false, hotkeyEnabled: false, history, trayInterval: 1000,
  trayIcon: tray ? 'load' : 'logo',
  desktopMonitor: {enabled: desktop, metrics: ['cpu']},
  taskbarMonitor: {enabled: taskbar, metrics: ['memory']},
}));
const probe = spawn(windowProbe().path, ['run',executable,'--hidden','--test','--identifier',id,
  '--stop-after',String(100+rounds*(15+hiddenSeconds+recovery)), ...(live ? [] : ['--fixture',resolve('tools/window-probe/fixtures/desktop.json')])],
  {windowsHide:true, env, stdio:['pipe','pipe','pipe']});
const done = once(probe, 'close');
const events = [];
probe.stderr.on('data', b => process.stderr.write(b));
createInterface({input:probe.stdout}).on('line', line=>{
  if (line.startsWith('{')) events.push(JSON.parse(line));
});
const send = text => probe.stdin.write(`${text}\n`);
const app = data => send(`app ${JSON.stringify(data)}`);
async function wait(event, from, timeout=10000) {
  const end = performance.now()+timeout;
  while (performance.now()<end && probe.exitCode === null) {
    const match = events.slice(from).find(e=>e.event===event);
    if (match) return match;
    await sleep(10);
  }
  throw Error(`Missing ${event}, recent events: ${events.slice(-8).map(e=>e.event)}`);
}
async function inspect(label) {
  const start = events.length;
  app({inspectLayout:label});
  const row = await wait('ui-layout',start);
  assert.equal(row.label,label);
  if (!live) {
    assert.equal(row.page,'processes');
    assert.equal(row.processTree.searching,true);
    assert.equal(row.processTree.view,'list');
    assert.equal(row.navExpanded,true);
    assert.equal(row.selectedRow,'Google Chrome');
    assert.equal(row.restoredQuery,'chrome');
  }
  return row;
}
const historyBytes = () => {
  const dir = resolve(local,'history');
  if (!existsSync(dir)) return 0;
  // The ownership marker exists even when recording is disabled.
  return readdirSync(dir,{recursive:true}).filter(p=>p!=='.argus-nexus-owner.json')
    .map(p=>statSync(resolve(dir,p))).reduce((n,s)=>n+(s.isFile()?s.size:0),0);
};
async function markProcess(tag, pid) {
  const from = events.length;
  send(`mark ${tag}`);
  const mark = await wait('mark',from);
  assert.equal(mark.tag,tag);
  const memory = mark.processes.find(p=>p.pid===pid);
  assert(memory);
  return {mark,memory};
}
async function snapshot({mark,memory}) {
  const from = events.length;
  app({inspectHeap:true});
  const heap = await wait('defaultHeap',from);
  const gpuBytes = counter => {
    const values = Object.entries(mark.gpu?.[counter] ?? {})
      .filter(([key])=>key.startsWith(`pid_${memory.pid}_`)).map(([,value])=>value);
    return values.length && values.every(Number.isFinite) ? values.reduce((a,b)=>a+b,0) : null;
  };
  return {atMs:mark.atMs,workingSet:memory.workingSet,privateBytes:memory.privateBytes,peakPrivateBytes:memory.peakPrivateBytes,
    privateWorkingSet:memory.privateWorkingSet,heapAllocated:heap.allocated,heapCommitted:heap.committed,
    gpuLocal:gpuBytes('gpuDedicated'),gpuNonLocal:gpuBytes('gpuShared')};
}
async function timeline(phase, round, pid, start, seconds) {
  const series = [];
  for (const offset of new Set([1,3,5,10,15,30,60,120,300,600,seconds])) {
    if (offset > seconds || (phase === 'hidden' && offset < 10)) continue;
    await sleep(Math.max(0,start+offset*1000-performance.now()));
    series.push({seconds:offset,...await snapshot(await markProcess(`${phase}-${round}-${offset}`,pid))});
  }
  return series;
}
const results = [];
const isDevice = e => e.event === 'gpu-memory' && e.stage === 'device';
let lifetimeStart = 0;
let shown;
console.log(root);
try {
  shown = await wait('shown',0,60000);
  await sleep(live?4000:1100);
  if (!live) {
    app({page:'processes',view:'list',navPosition:'left',navExpanded:true});
    await sleep(300);
    app({query:'chrome'});
    await sleep(400);
    app({selectRow:0});
    await sleep(250);
  }
  await inspect('source');
  if (checkDevice) assert.equal(events.filter(isDevice).length,1,'missing initial device trace');
  for (let n=1;n<=rounds;n++) {
    const usage = profile ? {visible:await snapshot(await markProcess(`visible-${n}`,shown.pid))} : undefined;
    const before = events.length;
    send('close');
    const gone = await wait('windowGone',before);
    const goneAt = performance.now();
    assert.equal(gone.hwnd,shown.hwnd);
    await sleep(900);
    const early = await markProcess(`hidden-${n}`,shown.pid);
    const {memory} = early;
    if (profile) usage.hidden = await snapshot(early);
    let observation;
    if (live) {
      const hidden = events.length;
      const bytes = historyBytes();
      await sleep(6500);
      if (profile) usage.settled = await snapshot(await markProcess(`settled-${n}`,shown.pid));
      if (hiddenSeconds) usage.extended = await timeline('hidden',n,shown.pid,goneAt,hiddenSeconds);
      const samples = events.slice(hidden).filter(e=>e.event==='backgroundSample');
      observation = {samples:samples.length, historyDelta:historyBytes()-bytes};
      console.log({samples,observation});
      assert(samples.length>=2 && samples.every((e,i)=>e.desktop===desktop && e.taskbar===taskbar
        && (!i || e.seq>samples[i-1].seq)), 'missing or stale component readings');
      if (tray) assert(samples.at(-1).trayWrites > samples[0].trayWrites);
      if (history) assert(observation.historyDelta>0);
      else assert.equal(historyBytes(),0);
      if (hiddenSeconds) assert(samples.length >= hiddenSeconds-3 && samples.every((e,i)=>e.seq===samples[0].seq+i),
        'interrupted background sampling');
    }
    // Exercise all four wake sources both within and beyond the grace period.
    const cold = checkDevice && interactions && (n-1)%8 >= 4;
    if (cold) await sleep(3200);
    const index = events.length;
    const start = performance.now();
    const wake = interactions ? ['tray','hotkey','taskbar','notification'][(n-1)%4] : 'show';
    app(interactions ? {wakeMain:wake} : {reopenMain:true});
    const next = await wait('shown',index);
    assert.equal(next.pid,shown.pid);
    if (next.dpi === shown.dpi) {
      assert(Math.abs(next.width-shown.width)<=1 && Math.abs(next.height-shown.height)<=1,
        'client size changed across rebuild');
    }
    assert.equal(events.slice(before).filter(e=>e.event==='shown').length,1);
    shown = next;
    const showMs = Math.round(performance.now()-start);
    const restored = await inspect(`restore-${n}`);
    const replyMs = Math.round(performance.now()-start);
    if (checkDevice) {
      checkWindowLifetime(events.slice(lifetimeStart,index), gone.hwnd, true);
      lifetimeStart = index;
      const expected = cold || (live && !desktop) ? 1 : 0;
      assert.equal(events.slice(before,index).filter(isDevice).length,0,'device recreated while hidden');
      assert.equal(events.slice(index).filter(isDevice).length,expected,`unexpected device count at wake ${n}`);
    }
    const repliedAt = performance.now();
    if (profile) usage.restored = await snapshot(await markProcess(`restored-${n}`,shown.pid));
    if (recovery) usage.recovery = await timeline('recovery',n,shown.pid,repliedAt,recovery);
    results.push({round:n,wake,showMs,replyMs,observation,usage,
      handles:memory.handles,gdiObjects:memory.gdiObjects,userObjects:memory.userObjects,
      peakPrivateMiB:memory.peakPrivateBytes/1048576,
      privateWorkingSetMiB:Number.isFinite(memory.privateWorkingSet) ? memory.privateWorkingSet/1048576 : null,
      privateMiB:memory.privateBytes/1048576,workingSetMiB:memory.workingSet/1048576});
    console.log(results.at(-1));
    if (wake === 'notification') {
      assert.equal(restored.dialog?.kind,'update');
      await sleep(300);
      app({keys:['escape']});
      await sleep(350);
      assert.equal((await inspect(`dismissed-${n}`)).dialog,null);
    }
    await sleep(300);
  }
} finally {
  if (probe.exitCode===null) app({exit:true});
  const [code] = await done;
  cleanupTestProfile(id,{environment:env,logs:resolve(root,'logs')});
  const retained = events.filter(e=>['windowGone','shown','exited','backgroundSample'].includes(e.event)
    || ['gpu-first-present','gpu-recovery-request','gpu-recovery-reply','gpu-renderer-drop-begin','gpu-renderer-drop-end','gpu-context-drop-begin','gpu-context-drop-snapshot','gpu-context-drop-binding','gpu-composed-present','gpu-composed-release','gpu-atlas-page','gpu-atlas-reuse','gpu-flip-buffers','gpu-draw-buffers','gpu-memory'].includes(e.event)
    || (e.event==='ui-work-slice' && e.what?.startsWith('desktop-')));
  const diagnostics = env.ARGUS_GPUI_DIAGNOSTICS !== undefined;
  const composed = env.ARGUS_GPUI_COMPOSED_PRESENT !== undefined;
  writeFileSync(resolve(root,'result.json'), JSON.stringify({code,rounds,sha256,components,interactions,
    profile,checkDevice,checkGpuGrowth:guardGpuGrowth,software,diagnostics,composed,
    frameTrace:env.ARGUS_GPUI_FRAME_TRACE !== undefined,hiddenSeconds,recovery,results,events:retained},null,2));
  assert.equal(code,0);
  assert(events.some(e=>e.event==='exited' && e.focusViolations===0));
  assert(!existsSync(config) && !existsSync(local));
}

if (checkDevice && shown) checkWindowLifetime(events.slice(lifetimeStart), shown.hwnd, false);
if (guardGpuGrowth) checkGpuGrowth(results);
