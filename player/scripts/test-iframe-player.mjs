#!/usr/bin/env node
// Exercises the retained CLI player against generated local media. No provider network.
/* global document, AudioContext, MediaStream, MediaRecorder, Blob, btoa, fetch, window, getComputedStyle */
import assert from 'node:assert/strict'
import {spawn} from 'node:child_process'
import {createHash,createCipheriv,randomBytes} from 'node:crypto'
import {once} from 'node:events'
import {createServer} from 'node:http'
import {mkdtemp,readFile,writeFile,rm,mkdir,cp,symlink} from 'node:fs/promises'
import {existsSync} from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import {fileURLToPath} from 'node:url'
import {chromium} from 'playwright'
const root=path.resolve(path.dirname(fileURLToPath(import.meta.url)),'../..')
const playerSource=process.env.NEKOSTREAM_TEST_PLAYER_DIR||path.join(root,'player')
if(process.argv.includes('--help')) {
  console.log('Usage: node player/scripts/test-iframe-player.mjs [--report path.json]\nRequires installed Electron, Playwright Chromium, and DISPLAY or xvfb-run.\nGenerates local VP8/Opus WebM and verifies iframe/direct video decoding, seek, pause/resume, error recovery and teardown. Synthetic results do not establish live provider playback.')
  process.exit(0)
}
const reportAt=process.argv.indexOf('--report')
const reportPath=reportAt<0?path.join(root,'rust/research/iframe-player-synthetic.json'):path.resolve(process.argv[reportAt+1])
const temp=await mkdtemp(path.join(os.tmpdir(),'nekostream-iframe-'))
const report={synthetic:true,liveProvider:false,scope:'Retained Electron player, HDX/DU iframe and direct Artplayer branches, locally generated VP8/Opus',caveat:'Local synthetic playback proves player/runtime mechanics only; it does not prove live provider availability, challenge clearance, credentials or remote media compatibility.',results:[]}
let generator,server,activeChild,activeBrowser,activeLogs=''
async function waitUntil(action,timeoutMs=20000) {
  const deadline=Date.now()+timeoutMs
  let last
  while(Date.now()<deadline) {
    try {const value=await action();if(value)return value} catch(error){last=error}
    await new Promise(resolve=>setTimeout(resolve,100))
  }
  throw Error(`Timed out after ${timeoutMs}ms${last?`: ${last.message}`:''}`)
}
const scanVideo=`(() => {function find(doc){const video=doc.querySelector('video');if(video)return video;for(const frame of doc.querySelectorAll('iframe')){try{const found=find(frame.contentDocument);if(found)return found}catch{}}return null}return find(document)})()`
async function inVideo(page,expression){return page.evaluate(async({scan,expression})=>{
  const view=document.querySelector('webview')
  const program=`(async()=>{const video=${scan};if(!video)throw Error('video absent');${expression}})()`
  return view ? view.executeJavaScript(program) : window.eval(program)
},{scan:scanVideo,expression})}
try {
  generator=await chromium.launch({headless:true,args:['--no-sandbox','--autoplay-policy=no-user-gesture-required']})
  const page=await generator.newPage()
  const encoded=await page.evaluate(async()=>{
    const canvas=document.createElement('canvas');canvas.width=320;canvas.height=180
    document.body.append(canvas)
    const ctx=canvas.getContext('2d');const audio=new AudioContext();await audio.resume()
    const tone=audio.createOscillator();const gain=audio.createGain();gain.gain.value=0.02
    const destination=audio.createMediaStreamDestination();tone.connect(gain).connect(destination);tone.start()
    const stream=new MediaStream([...canvas.captureStream(25).getVideoTracks(),...destination.stream.getAudioTracks()])
    const recorder=new MediaRecorder(stream,{mimeType:'video/webm;codecs=vp8,opus',videoBitsPerSecond:160000})
    const chunks=[];recorder.ondataavailable=event=>{if(event.data.size)chunks.push(event.data)}
    const done=new Promise(resolve=>{recorder.onstop=resolve})
    let tick=0;const drawing=setInterval(()=>{ctx.fillStyle=tick%2?'#172238':'#25446b';ctx.fillRect(0,0,320,180);ctx.fillStyle='#ff5d75';ctx.fillRect((tick*7)%280,55,40,60);ctx.fillStyle='white';ctx.fillText(`NekoStream synthetic frame ${tick++}`,8,20)},40)
    recorder.start(100);await new Promise(resolve=>setTimeout(resolve,3200));recorder.stop();await done
    clearInterval(drawing);tone.stop();await audio.close();stream.getTracks().forEach(track=>track.stop())
    const bytes=new Uint8Array(await new Blob(chunks,{type:recorder.mimeType}).arrayBuffer())
    let binary='';for(const byte of bytes)binary+=String.fromCharCode(byte)
    return btoa(binary)
  })
  const media=Buffer.from(encoded,'base64');assert(media.length>1000)
  await generator.close();generator=null
  report.media={bytes:media.length,video:'VP8 320x180 25fps',audio:'Opus oscillator tone',durationSeconds:3.2}
  const requests=[]
  const authenticatedMedia=[]
  server=createServer((request,response)=>{
    requests.push(request.url)
    if(request.url.startsWith('/api/anime/info/7667')){
      assert.equal(request.headers.authorization,'Bearer synthetic-session-token')
      response.writeHead(200,{'Content-Type':'application/json'});response.end(JSON.stringify({data:{title:'Anime47 · Kiểm thử iframe',link:'/phim/offline-fixture/m7667.html',poster:'/poster.jpg',description:'Authenticated local playback fixture',genres:[{name:'Action'}],year:2026,episodes:{total:1}}}))
    }else if(request.url.startsWith('/api/anime/7667/episodes')){
      assert.equal(request.headers.authorization,'Bearer synthetic-session-token')
      response.writeHead(200,{'Content-Type':'application/json'});response.end(JSON.stringify({teams:[{groups:[{episodes:[{number:1,title:'Tập 01',link:'/xem/offline-fixture/ep-1-91'}]}]}]}))
    }else if(request.url.startsWith('/api/anime/watch/episode/91')){
      assert.equal(request.headers.authorization,'Bearer synthetic-session-token')
      response.writeHead(200,{'Content-Type':'application/json'});response.end(JSON.stringify({id:91,streams:[{id:1,server_name:'Watch Page',player_type:'iframe',url:'/xem/offline-fixture/ep-1-91',quality:'HD',is_default:1}]}))
    }else if(request.url.startsWith('/xem/offline-fixture/')){
      response.writeHead(200,{'Content-Type':'text/html'});response.end('<!doctype html><html><head><title>Anime47 local fixture</title></head><body style="margin:0;background:#000"><main id="player"><iframe src="/a47/embed" style="width:100vw;height:100vh;border:0" allow="autoplay"></iframe></main></body></html>')
    }else if(request.url.startsWith('/a47/embed')){
      response.writeHead(200,{'Content-Type':'text/html'});response.end(`<!doctype html><html><head><title>Authenticated Anime47 iframe fixture</title></head><body style="margin:0;background:black;overflow:hidden"><video id="synthetic-media" controls autoplay loop playsinline style="display:block;width:100vw;height:100vh"></video><script>window.syntheticFramesPresented=0;const video=document.querySelector('video');function frame(){window.syntheticFramesPresented++;video.requestVideoFrameCallback(frame)}video.requestVideoFrameCallback(frame);if(sessionStorage.getItem('access_token')==='synthetic-session-token'&&localStorage.getItem('refresh_token')==='synthetic-refresh-token'){fetch('/media.webm?a47=1',{headers:{Authorization:'Bearer '+sessionStorage.getItem('access_token')}}).then(r=>{if(!r.ok)throw Error('auth rejected');return r.blob()}).then(blob=>{video.src=URL.createObjectURL(blob);video.play().catch(()=>{})})}</script></body></html>`)
    }else if(request.url.startsWith('/media.webm')){
      if(request.url.includes('a47=1')){const authenticated=request.headers.authorization==='Bearer synthetic-session-token';authenticatedMedia.push(authenticated);if(!authenticated){response.writeHead(401);response.end();return}}

      const range=/bytes=(\d+)-(\d*)/.exec(request.headers.range||'')
      if(range){const start=Number(range[1]);const end=Math.min(range[2]?Number(range[2]):media.length-1,media.length-1);response.writeHead(206,{'Content-Type':'video/webm','Accept-Ranges':'bytes','Content-Range':`bytes ${start}-${end}/${media.length}`,'Content-Length':end-start+1});response.end(media.subarray(start,end+1))}
      else{response.writeHead(200,{'Content-Type':'video/webm','Accept-Ranges':'bytes','Content-Length':media.length});response.end(media)}
    }else if(request.url==='/missing.webm'){
      response.writeHead(404);response.end('Missing fixture media')
    }else if(request.url.includes('/embed')){
      response.writeHead(200,{'Content-Type':'text/html'});response.end(`<!doctype html><html><head><title>Synthetic iframe fixture</title></head><body style="margin:0;background:black;overflow:hidden"><video id="synthetic-media" controls autoplay loop playsinline style="display:block;width:100vw;height:100vh" src="/media.webm"></video><script>window.syntheticFramesPresented=0;const video=document.querySelector('video');function frame(){window.syntheticFramesPresented++;video.requestVideoFrameCallback(frame)}video.requestVideoFrameCallback(frame);video.play().catch(()=>{});</script></body></html>`)
    }else{response.writeHead(200,{'Content-Type':'text/html'});response.end('<!doctype html><html><head><title>Local provider bootstrap</title></head><body><p>Provider page fixture used only by this playback test.</p></body></html>')}
  })
  server.listen(0,'127.0.0.1');await once(server,'listening')
  const base=`http://127.0.0.1:${server.address().port}`
  const electron=process.env.NEKOSTREAM_ELECTRON_PATH||path.join(root,'player/node_modules/electron/dist',process.platform==='win32'?'electron.exe':'electron')
  assert(existsSync(electron),'Install Electron before running synthetic player test')
  const runtime=path.join(temp,'player');await mkdir(path.join(runtime,'player-runtime'),{recursive:true})
  for(const asset of ['player-main.js','player-context.cjs','player-proxy.cjs','player.html','webview-preload.js','isolate.js','isolate.css','player-runtime'])await cp(path.join(playerSource,asset),path.join(runtime,asset),{recursive:true})
  await symlink(path.join(playerSource,'node_modules'),path.join(runtime,'node_modules'),process.platform==='win32'?'junction':'dir')
  report.electronVersion=await readFile(path.join(path.dirname(electron),'version'),'utf8').then(s=>s.trim()).catch(()=>null)
  for(const [label,embedPath] of [['HDX','/abyss/embed'],['DU','/googleapiscdn.com/embed'],['Direct','/media.webm'],...(process.env.NEKOSTREAM_TEST_ANIME47_PLAYER?[['Anime47','/xem/offline-fixture/ep-1-91']]:[])]) {
    const direct=label==='Direct'
    const profile=path.join(temp,label);await mkdir(profile,{recursive:true})
    const contextPath=path.join(profile,'context.json');await writeFile(contextPath,JSON.stringify({version:1,sessions:[]}),{mode:0o600})
    const debugListener=createServer();debugListener.listen(0,'127.0.0.1');await once(debugListener,'listening');const debugPort=debugListener.address().port;await new Promise(resolve=>debugListener.close(resolve))
    const stream={url:base+embedPath,type:direct?'mp4':'iframe',quality:'FHD',provider:direct?'anime47':'animevietsub',title:'Dandadan',episodeTitle:'Tập 01',serverName:label,headers:{Referer:base+'/provider.html',Origin:base,'User-Agent':'Mozilla/5.0 Chrome/124.0.0.0 Safari/537.36'}}
    const env={...process.env,NEKOSTREAM_CLI_STREAM:Buffer.from(JSON.stringify(stream)).toString('base64'),NEKOSTREAM_CLI_CONTEXT_FILE:contextPath,NEKOSTREAM_DATA_DIR:profile,NEKOSTREAM_CLI_DEBUG:'0',XDG_CONFIG_HOME:profile}
    delete env.ELECTRON_RUN_AS_NODE
    const electronArgs=[`--remote-debugging-port=${debugPort}`,'--remote-debugging-address=127.0.0.1','--no-sandbox','--disable-gpu','--autoplay-policy=no-user-gesture-required',`--user-data-dir=${profile}`,path.join(runtime,'player-main.js')]
    if(label==='Anime47'){
      const storage={provider:'anime47',authConfirmed:true,cookies:[],accessToken:'synthetic-session-token',localStorageState:{refresh_token:'synthetic-refresh-token'},sessionStorageState:{access_token:'synthetic-session-token',user:JSON.stringify({id:1}),token_expires_at:String(Date.now()+3600000)}}
      const key=createHash('sha256').update(`nekostream-cli:${os.hostname()}:${os.userInfo().username}:auth-v1`).digest();const iv=randomBytes(12);const cipher=createCipheriv('aes-256-gcm',key,iv);const encrypted=Buffer.concat([cipher.update(JSON.stringify(storage),'utf8'),cipher.final()]);const encoded=`gcm1:${iv.toString('hex')}:${cipher.getAuthTag().toString('hex')}:${encrypted.toString('base64')}`
      await writeFile(path.join(profile,'auth-sessions.json'),JSON.stringify({anime47:encoded}),{mode:0o600})
      await writeFile(path.join(profile,'settings.json'),JSON.stringify({discordRpcEnabled:false}),{mode:0o600})
      const wrapper=path.join(profile,'electron-wrapper');const quote=value=>"'"+value.replaceAll("'", "'\"'\"'")+"'"
      await writeFile(wrapper,`#!/bin/sh\nexec ${quote(electron)} ${electronArgs.slice(0,-1).map(quote).join(' ')} "$@"\n`,{mode:0o700})
      const binary=process.env.NEKOSTREAM_RUST_BINARY||path.join(root,'target/debug/nekostream')
      const cliArgs=['--provider','anime47','--base-url',base,'--data-dir',profile,'--player-dir',runtime,'watch','offline-fixture-m7667','--episode','1','--server','1']
      const nativeEnv={...env,NEKOSTREAM_ELECTRON_PATH:wrapper};delete nativeEnv.NEKOSTREAM_CLI_STREAM;delete nativeEnv.NEKOSTREAM_CLI_CONTEXT_FILE
      activeChild=process.env.DISPLAY?spawn(binary,cliArgs,{env:nativeEnv,stdio:['ignore','pipe','pipe'],detached:true}):spawn('xvfb-run',['-a','-s','-screen 0 1280x720x24',binary,...cliArgs],{env:nativeEnv,stdio:['ignore','pipe','pipe'],detached:true})
    }else{
      activeChild=process.env.DISPLAY?spawn(electron,electronArgs,{env,stdio:['ignore','pipe','pipe'],detached:process.platform!=='win32'}):spawn('xvfb-run',['-a','-s','-screen 0 1280x720x24',electron,...electronArgs],{env,stdio:['ignore','pipe','pipe'],detached:process.platform!=='win32'})
    }
    activeLogs='';activeChild.stdout.on('data',part=>{activeLogs=(activeLogs+part.toString()).slice(-10000)});activeChild.stderr.on('data',part=>{activeLogs=(activeLogs+part.toString()).slice(-10000)})
    const exited=once(activeChild,'exit')
    await waitUntil(async()=>{if(activeChild.exitCode!==null)throw Error(`Player exited ${activeChild.exitCode}: ${activeLogs}`);return fetch(`http://127.0.0.1:${debugPort}/json/version`).then(r=>r.ok).catch(()=>false)},20000)
    // Attaching CDP while Electron is registering its webview custom element can
    // suppress guest initialization. Discover the guest first without attaching.
    await waitUntil(async()=>{const targets=await fetch(`http://127.0.0.1:${debugPort}/json/list`).then(r=>r.json());return targets.some(target=>direct?target.url.includes('player.html'):target.type==='webview'||target.url.startsWith(base))},25000)
    activeBrowser=await chromium.connectOverCDP(`http://127.0.0.1:${debugPort}`)
    const player=await waitUntil(()=>activeBrowser.contexts().flatMap(context=>context.pages()).find(page=>page.url().includes('player.html')))
    await waitUntil(()=>inVideo(player,direct?`return video.readyState>=3&&video.videoWidth>0&&video.getVideoPlaybackQuality().totalVideoFrames>=3`:`return video.readyState>=3&&video.videoWidth>0&&video.ownerDocument.defaultView.syntheticFramesPresented>=3`),25000)
    await waitUntil(()=>player.evaluate(()=>getComputedStyle(document.querySelector('#loading-overlay')).display==='none'),2000)
    assert.equal(await player.locator('#player-title').textContent(),label==='Anime47'?'Anime47 · Kiểm thử iframe':'Dandadan')
    assert.equal(await player.locator('#server-label').textContent(),label==='Anime47'?'Watch Page':label)
    const windowControls=[]
    for(const id of ['window-minimize','window-maximize','window-close']) {
      const button=player.locator(`#${id}`)
      assert(await button.isVisible())
      const bounds=await button.evaluate(element=>{const box=element.getBoundingClientRect();return {id:element.id,x:box.x,y:box.y,width:box.width,height:box.height,right:box.right,bottom:box.bottom,viewportWidth:window.innerWidth,viewportHeight:window.innerHeight}})
      assert(bounds.x>=0&&bounds.y>=0&&bounds.right<=bounds.viewportWidth&&bounds.bottom<=bounds.viewportHeight,`${label} ${id} must stay inside the viewport`)
      windowControls.push(bounds)
    }
    const layout=await player.evaluate(()=>{const r=e=>e?({width:e.getBoundingClientRect().width,height:e.getBoundingClientRect().height,y:e.getBoundingClientRect().y}):null;return {viewport:window.innerHeight,container:r(document.querySelector('#player-container')),webview:r(document.querySelector('webview'))}})
    layout.windowControls=windowControls
    layout.video=await inVideo(player,`return {viewport:video.ownerDocument.defaultView.innerHeight,height:video.getBoundingClientRect().height,width:video.getBoundingClientRect().width,y:video.getBoundingClientRect().y,scrollHeight:video.ownerDocument.documentElement.scrollHeight}`)
    if(process.env.NEKOSTREAM_TEST_SCREENSHOT_DIR){
      await mkdir(process.env.NEKOSTREAM_TEST_SCREENSHOT_DIR,{recursive:true})
      await player.screenshot({path:path.join(process.env.NEKOSTREAM_TEST_SCREENSHOT_DIR,`player-${label.toLowerCase()}.png`)})
    }
    const playing=await inVideo(player,`await video.play();return {iframe:video.ownerDocument.defaultView!==video.ownerDocument.defaultView.top,documentUrl:video.ownerDocument.location.href,width:video.videoWidth,height:video.videoHeight,framesPresented:video.ownerDocument.defaultView.syntheticFramesPresented,decodedFrames:video.getVideoPlaybackQuality().totalVideoFrames,audioBytes:video.webkitAudioDecodedByteCount||0,videoBytes:video.webkitVideoDecodedByteCount||0,currentTime:video.currentTime}`)
    assert.equal(playing.iframe,!direct,direct?'direct video must render in Artplayer':'video must remain nested in the iframe bootstrap')
    if(direct){
      assert.equal(await player.locator('.art-video-player').count(),1)
      assert.equal(stream.subtitles,undefined,'direct fixture must exercise no-subtitle constructor')
      playing.hlsSupported=await player.evaluate(()=>window.Hls?.isSupported()||false)
    }
    assert(playing.decodedFrames>=3,'expected decoded video frames');assert(playing.audioBytes>0,'expected Opus audio bytes decoded')
    const pause=await inVideo(player,`video.pause();const at=video.currentTime;await new Promise(resolve=>setTimeout(resolve,250));return {paused:video.paused,delta:Math.abs(video.currentTime-at)}`)
    assert.equal(pause.paused,true);assert(pause.delta<0.08)
    const seek=await inVideo(player,`const done=new Promise((resolve,reject)=>{video.addEventListener('seeked',()=>resolve(video.currentTime),{once:true});setTimeout(()=>reject(Error('seek timed out')),5000)});video.currentTime=0.3;return {seeked:await done}`)
    assert(Math.abs(seek.seeked-0.3)<0.15)
    const resumed=await inVideo(player,`const at=video.currentTime;await video.play();await new Promise(resolve=>setTimeout(resolve,350));return {paused:video.paused,delta:video.currentTime-at}`)
    assert.equal(resumed.paused,false);assert(resumed.delta>0.1)
    let errorRecovery
    if(direct){
      await inVideo(player,`video.src=${JSON.stringify(base+'/missing.webm')};video.load()`)
      await waitUntil(()=>player.evaluate(()=>document.querySelector('#loading-overlay').dataset.state==='error'&&getComputedStyle(document.querySelector('#loading-overlay')).display==='flex'),10000)
      const failure=await player.evaluate(()=>({spinner:getComputedStyle(document.querySelector('.spinner')).display,actions:getComputedStyle(document.querySelector('#loading-actions')).display,heading:document.querySelector('#loading-title').textContent}))
      assert.equal(failure.spinner,'none');assert.equal(failure.actions,'flex');assert.equal(failure.heading,'Chưa tải được video')
      if(process.env.NEKOSTREAM_TEST_SCREENSHOT_DIR)await player.screenshot({path:path.join(process.env.NEKOSTREAM_TEST_SCREENSHOT_DIR,'player-direct-error.png')})
      const requestsBeforeRetry=requests.filter(url=>url.startsWith('/media.webm')).length
      await player.locator('#retry-player').click()
      await waitUntil(()=>inVideo(player,`return video.readyState>=3&&video.videoWidth>0&&video.getVideoPlaybackQuality().totalVideoFrames>=3`),10000)
      await waitUntil(()=>player.evaluate(()=>getComputedStyle(document.querySelector('#loading-overlay')).display==='none'),2000)
      const recovered=await inVideo(player,`const at=video.currentTime;await video.play();await new Promise(resolve=>setTimeout(resolve,300));return {width:video.videoWidth,frames:video.getVideoPlaybackQuality().totalVideoFrames,audioBytes:video.webkitAudioDecodedByteCount,advanced:video.currentTime-at}`)
      assert(recovered.width>0&&recovered.frames>=3&&recovered.audioBytes>0&&recovered.advanced>0.1)
      assert(requests.filter(url=>url.startsWith('/media.webm')).length>requestsBeforeRetry,'retry must request the original source again')
      errorRecovery={failure,recovered}
    }
    await player.evaluate(()=>window.close())
    const [exitCode]=await Promise.race([exited,new Promise((_,reject)=>setTimeout(()=>reject(Error('player did not exit after close')),8000))])
    assert.equal(exitCode,0)
    await activeBrowser.close().catch(()=>{});activeBrowser=null;activeChild=null
    if(label==='Anime47'){
      assert(authenticatedMedia.length>0&&authenticatedMedia.every(Boolean),'Expected sessionStorage JWT authorization on media request')
      const history=JSON.parse(await readFile(path.join(profile,'history.json'),'utf8'));assert(history.some(v=>v.provider==='anime47'&&v.animeId==='offline-fixture-m7667'))
    }
    report.results.push({server:label,streamType:stream.type,rustWatch:label==='Anime47',authenticatedMedia:label==='Anime47'?authenticatedMedia:undefined,playing,pause,seek,resumed,errorRecovery,layout,exitCode})
  }
  if(process.env.NEKOSTREAM_TEST_ANIME47_PLAYER) {
    assert(requests.some(url=>url.startsWith('/api/anime/watch/episode/91')), 'Native watch must resolve the actual authenticated episode stream API')
    report.anime47WatchApi=true
  }
  report.documentRequests=requests.filter(url=>url.includes('/embed')).length
  report.mediaRequests=requests.filter(url=>url.startsWith('/media.webm')).length
  report.passed=true
  await mkdir(path.dirname(reportPath),{recursive:true});await writeFile(reportPath,JSON.stringify(report,null,2)+'\n')
  console.log(JSON.stringify(report,null,2))
} catch(error){
  report.passed=false;report.error=error.stack||String(error);report.diagnosticLog=activeLogs
  await mkdir(path.dirname(reportPath),{recursive:true});await writeFile(reportPath,JSON.stringify(report,null,2)+'\n')
  console.error(report.error);process.exitCode=1
} finally{
  await activeBrowser?.close().catch(()=>{});if(activeChild){try{if(process.platform!=='win32')process.kill(-activeChild.pid,'SIGTERM');else activeChild.kill('SIGTERM')}catch{}}
  await generator?.close().catch(()=>{})
  if(server)await new Promise(resolve=>server.close(resolve))
  await rm(temp,{recursive:true,force:true,maxRetries:10,retryDelay:200}).catch(()=>{})
}
