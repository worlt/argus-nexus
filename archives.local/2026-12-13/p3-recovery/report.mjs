import fs from 'node:fs';
import assert from 'node:assert/strict';
const median=a=>{a.sort((x,y)=>x-y);return (a[Math.floor(a.length/2)]+a[Math.floor((a.length-1)/2)])/2};
const groups={};
for(const name of fs.readdirSync('.').filter(f=>f.endsWith('.log'))){const dir=fs.readFileSync(name,'utf16le').split(/\r?\n/)[0].split('\\').pop();if(!dir.startsWith('tray-rebuild-'))continue;
const r=JSON.parse(fs.readFileSync(`../${dir}/result.json`));assert.equal(r.code,0);assert.equal(r.results.length,r.rounds);assert(r.events.some(e=>e.event==='exited'&&e.focusViolations===0));groups[name.slice(0,-4)]=r.results;
console.log(name,dir,r.sha256.slice(0,8),r.rounds,r.results.map(x=>x.replyMs).join(','),r.events.filter(e=>e.stage==='device').map(e=>((e.after.privateWorkingSet-e.before.privateWorkingSet)/2**20).toFixed(3)));}
for (const group of ['base','next','repeat','final-cold','final-desktop','prior','current']){let rows=groups[group]??[...groups[group+'1'],...groups[group+'2']];console.log(group,rows.reduce((n,r)=>n+r.observation.samples,0),...['showMs','replyMs','handles'].map(k=>median(rows.map(r=>r[k]))));for(const stage of ['hidden','settled','restored'])console.log(stage,...['privateBytes','privateWorkingSet','heapCommitted','gpuLocal'].map(k=>(median(rows.map(r=>r.usage[stage][k]))/2**20).toFixed(3)));}
