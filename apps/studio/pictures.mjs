// Takes pictures of a built Studio for review.
// usage: node apps/studio/pictures.mjs <dist folder> '[{"out":"a.png","url":"#topic","file":"a.scene.json","t":1000,"w":900,"h":700,"dark":true,"scale":2}]'
import { createRequire } from 'module'; const { chromium } = createRequire(import.meta.url)('playwright');
import http from 'http'; import fs from 'fs'; import path from 'path';
const dir=process.argv[2]; const jobs=JSON.parse(process.argv[3]);
const types={'.html':'text/html','.js':'text/javascript','.css':'text/css','.wasm':'application/wasm','.svg':'image/svg+xml'};
const srv=http.createServer((q,r)=>{const f=path.join(dir,decodeURIComponent(q.url.split('?')[0]).replace(/\/$/,'/index.html'));fs.readFile(f,(e,d)=>{if(e){r.writeHead(404).end();return}r.writeHead(200,{'content-type':types[path.extname(f)]||'application/octet-stream'}).end(d)})}).listen(0);
const port=srv.address().port; const b=await chromium.launch(); 
for(const j of jobs){const p=await b.newPage({viewport:{width:j.w??1100,height:j.h??800},deviceScaleFactor:j.scale??1,colorScheme:j.dark?'dark':'light'});p.on('console',m=>m.type()!='log'&&console.log(j.out,m.text()));p.on('pageerror',e=>console.log(j.out,e.message));
await p.goto(`http://127.0.0.1:${port}/${j.url??''}`);
if(j.file)await p.setInputFiles('input[type=file]',j.file);
if(j.t!=null){await p.waitForSelector('.gm-timeline input');await p.evaluate(t=>{const i=document.querySelector('.gm-timeline input');Object.getOwnPropertyDescriptor(HTMLInputElement.prototype,'value').set.call(i,t);i.dispatchEvent(new Event('input',{bubbles:true}))},j.t)}
if(j.js)await p.evaluate(j.js);
await p.waitForTimeout(j.wait??700);await p.screenshot({path:j.out});await p.close()}
await b.close();srv.close();
