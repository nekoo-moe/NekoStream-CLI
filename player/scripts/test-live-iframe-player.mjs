/* global WebSocket, fetch */
// Opt-in remote-provider acceptance. Signed URLs remain in memory, never in evidence.
import assert from 'node:assert/strict'
import {spawn,execFile} from 'node:child_process'
import {promisify} from 'node:util'
import {once} from 'node:events'
import {createServer} from 'node:http'
import {mkdtemp,mkdir,cp,symlink,writeFile,rm} from 'node:fs/promises'
import os from 'node:os'
import path from 'node:path'
import {fileURLToPath} from 'node:url'
const root=path.resolve(path.dirname(fileURLToPath(import.meta.url)),'../..')
if(!process.env.NEKOSTREAM_TEST_LIVE_PLAYER){console.log('Opt-in: NEKOSTREAM_TEST_LIVE_PLAYER=1 node player/scripts/test-live-iframe-player.mjs');process.exit(0)}
const run=promisify(execFile),temp=await mkdtemp(path.join(os.tmpdir(),'nekostream-live-player-'))
const report={liveProvider:true,synthetic:false,date:new Date().toISOString(),provider:'animevietsub',results:[],caveat:'A single anonymous live run; provider availability and signed media can change. No cookies, payloads or signed URLs are retained.'}
let child,socket
async function delay(ms){await new Promise(resolve=>setTimeout(resolve,ms))}
async function cli(args){const result=await run(process.env.NEKOSTREAM_RUST_BINARY||path.join(root,'target/debug/nekostream'),[...args,'--json','--data-dir',path.join(temp,'data'),'--base-url',process.env.NEKOSTREAM_TEST_LIVE_BASE||'https://animevietsub.zone'],{cwd:temp,timeout:65000,maxBuffer:8*1024*1024,env:{...process.env}});return JSON.parse(result.stdout).data}
function cdp(ws){let id=0;const pending=new Map(),contexts=new Map();ws.addEventListener('message',event=>{const v=JSON.parse(event.data);if(v.id){const p=pending.get(v.id);if(p){pending.delete(v.id);if(v.error)p.reject(Error(v.error.message));else p.resolve(v.result)}}else if(v.method==='Runtime.executionContextCreated'){const c=v.params.context;contexts.set(`${v.sessionId}:${c.id}`,{sessionId:v.sessionId,id:c.id,default:c.auxData?.isDefault})}});return {contexts,send(method,params={},sessionId){return new Promise((resolve,reject)=>{const n=++id;const timeout=setTimeout(()=>{pending.delete(n);reject(Error('CDP command timeout'))},5000);pending.set(n,{resolve:value=>{clearTimeout(timeout);resolve(value)},reject:error=>{clearTimeout(timeout);reject(error)}});ws.send(JSON.stringify({id:n,method,params,...(sessionId?{sessionId}:{})}))})}}}
try{
 const cards=await cli(['search',process.env.NEKOSTREAM_TEST_QUERY||'one piece']);assert(cards.length,'empty search');
 let ep,servers;
 for(const card of cards.slice(0,process.env.NEKOSTREAM_TEST_SERVER?8:1)){
  const episodes=await cli(['episodes',card.id]);if(!episodes.length)continue;
  ep=episodes[0].href||episodes[0].id;servers=await cli(['servers',ep]);
  if(!process.env.NEKOSTREAM_TEST_SERVER||servers.some(s=>s.name.toUpperCase().includes(process.env.NEKOSTREAM_TEST_SERVER)))break;
 }
 assert(servers,'empty episodes');report.availableServers=servers.map(s=>s.name);
 const player=path.join(temp,'player');await mkdir(player,{recursive:true});
 for(const asset of ['player-main.js','player-context.cjs','player-proxy.cjs','player.html','webview-preload.js','isolate.js','isolate.css','player-runtime'])await cp(path.join(root,'player',asset),path.join(player,asset),{recursive:true});
 await symlink(path.join(root,'player/node_modules'),path.join(player,'node_modules'),process.platform==='win32'?'junction':'dir');
 for(const label of process.env.NEKOSTREAM_TEST_SERVER?[process.env.NEKOSTREAM_TEST_SERVER]:['HDX','DU']){
  if(!servers.some(s=>s.name.toUpperCase().includes(label))){report.results.push({server:label,offered:false,decoded:false});continue}
  const stream=await cli(['resolve',ep,'--server',label]);assert.equal(stream.type,'iframe');
  const result={server:label,offered:true,streamType:stream.type,embedHost:new URL(stream.url).hostname,decoded:false};
  const profile=path.join(temp,label);await mkdir(profile,{recursive:true});const context=path.join(profile,'context.json');await writeFile(context,JSON.stringify({version:1,sessions:[]}),{mode:0o600});
  const listener=createServer();listener.listen(0,'127.0.0.1');await once(listener,'listening');const port=listener.address().port;await new Promise(resolve=>listener.close(resolve));
  const electron=process.env.NEKOSTREAM_ELECTRON_PATH||path.join(root,'player/node_modules/electron/dist/electron');
  const env={...process.env,NEKOSTREAM_CLI_STREAM:Buffer.from(JSON.stringify(stream)).toString('base64'),NEKOSTREAM_CLI_CONTEXT_FILE:context,NEKOSTREAM_DATA_DIR:profile,NEKOSTREAM_CLI_DEBUG:'0',XDG_CONFIG_HOME:profile};delete env.ELECTRON_RUN_AS_NODE;
  child=spawn('xvfb-run',['-a',electron,`--remote-debugging-port=${port}`,'--remote-debugging-address=127.0.0.1','--no-sandbox','--disable-gpu','--autoplay-policy=no-user-gesture-required',`--user-data-dir=${profile}`,path.join(player,'player-main.js')],{env,stdio:'ignore',detached:true});
  let version;for(let i=0;i<100&&!version;i++){try{version=await fetch(`http://127.0.0.1:${port}/json/version`).then(r=>r.json())}catch{}await delay(100)}assert(version,'Electron debugging endpoint absent');
  // Let Electron initialize its guest before connecting the CDP inspector.
  await delay(3000);socket=new WebSocket(version.webSocketDebuggerUrl);await once(socket,'open');const client=cdp(socket),attached=new Set();
  const start=Date.now();const snapshots=[];const previous=new Map();
  while(Date.now()-start<60000&&!result.decoded){
   const targets=(await client.send('Target.getTargets')).targetInfos;
   for(const target of targets.filter(t=>['page','webview','iframe'].includes(t.type)&&!attached.has(t.targetId))){try{const {sessionId}=await client.send('Target.attachToTarget',{targetId:target.targetId,flatten:true});attached.add(target.targetId);await client.send('Runtime.enable',{},sessionId)}catch{}}
   await delay(200);
   for(const context of client.contexts.values()){
    if(!context.default)continue;
    try{const evaluation=await client.send('Runtime.evaluate',{contextId:context.id,returnByValue:true,userGesture:true,expression:"(() => {const v=document.querySelector('video');if(!v)return null;v.play().catch(()=>{});return {width:v.videoWidth,height:v.videoHeight,frames:v.getVideoPlaybackQuality().totalVideoFrames,audioBytes:v.webkitAudioDecodedByteCount||0,videoBytes:v.webkitVideoDecodedByteCount||0,time:v.currentTime,duration:Number.isFinite(v.duration)?v.duration:null,readyState:v.readyState,error:v.error?.code||null,paused:v.paused}})()"},context.sessionId);const v=evaluation.result?.value;if(v){snapshots.push(v);const key=`${context.sessionId}:${context.id}`;const before=previous.get(key);previous.set(key,v);if(v.frames>=3&&v.width>0&&v.audioBytes>0&&v.readyState>=2&&!v.error&&!v.paused&&before&&v.time-before.time>0.2&&v.frames>before.frames&&v.audioBytes>before.audioBytes){result.decoded=true;result.playing=v;result.elapsedMs=Date.now()-start;result.continuousPlayback={timeAdvanced:v.time-before.time,framesAdvanced:v.frames-before.frames,audioBytesAdvanced:v.audioBytes-before.audioBytes}}}}catch{}
   }
   await delay(1000);
  }
  if(!result.decoded){result.elapsedMs=Date.now()-start;result.lastVideo=snapshots.at(-1)||null;result.targets=attached.size;result.failure='No continuously advancing decoded video and audio observed within60s in default frame contexts'}
  socket.close();socket=null;try{process.kill(-child.pid,'SIGTERM')}catch{}child=null;report.results.push(result);
 }
 report.passed=report.results.filter(r=>r.offered).length>0&&report.results.filter(r=>r.offered).every(r=>r.decoded);
}catch(error){report.passed=false;report.error=error.code==='ETIMEDOUT'?'Provider CLI request timed out':error.name==='AssertionError'?error.message:'Live acceptance failed (URL-bearing diagnostics omitted)'}
finally{socket?.close();if(child){try{process.kill(-child.pid,'SIGTERM')}catch{}}await writeFile(path.join(root,process.env.NEKOSTREAM_LIVE_REPORT||'rust/research/iframe-player-live.json'),JSON.stringify(report,null,2)+'\n');console.log(JSON.stringify(report,null,2));await rm(temp,{recursive:true,force:true,maxRetries:10,retryDelay:200}).catch(()=>{})}
