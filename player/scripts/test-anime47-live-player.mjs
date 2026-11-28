/* global WebSocket, fetch */
// Opt-in: exercises the real Rust watch command using an isolated copy of the
// existing encrypted Anime47 login. Never logs session contents or media URLs.
import assert from 'node:assert/strict'
import { spawn, execFile } from 'node:child_process'
import { promisify } from 'node:util'
import { once } from 'node:events'
import { createServer } from 'node:http'
import { mkdtemp, readFile, writeFile, mkdir, rm } from 'node:fs/promises'
import { fileURLToPath } from 'node:url'
import path from 'node:path'
import os from 'node:os'

if (!process.env.NEKOSTREAM_TEST_ANIME47_LIVE) {
  console.log('Opt-in: NEKOSTREAM_TEST_ANIME47_LIVE=1 node player/scripts/test-anime47-live-player.mjs')
  process.exit(0)
}
const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..')
const run = promisify(execFile)
const temporary = await mkdtemp(path.join(os.tmpdir(), 'nekostream-a47-live-'))
const binary = process.env.NEKOSTREAM_RUST_BINARY || path.join(root, 'target/debug/nekostream')
const playerDirectory = process.env.NEKOSTREAM_TEST_PLAYER_DIR || path.join(root, 'player')
const data = path.join(temporary, 'data')
const report = {
  date: new Date().toISOString(), provider: 'anime47', synthetic: false,
  liveProvider: true, rustWatch: true, isolatedData: true,
  originalSessionModified: false,
  caveat: 'One playback sample using an existing account login; not a long playback soak. Tokens, cookies and signed media URLs are excluded.'
}
const wait = ms => new Promise(resolve => setTimeout(resolve, ms))
const safeError = value => String(value).split('\n')[0].replace(/(?:https?|file|nekostream-media):\S+/g, '[url]').slice(0, 240)
let child, socket
function cdp(ws) {
  let nextId = 0
  const pending = new Map(), contexts = new Map()
  ws.addEventListener('message', event => {
    const message = JSON.parse(event.data)
    if (message.id) {
      const promise = pending.get(message.id)
      if (promise) {
        pending.delete(message.id)
        if (message.error) promise.reject(Error('CDP evaluation rejected'))
        else promise.resolve(message.result)
      }
    } else if (message.method === 'Runtime.executionContextCreated') {
      const context = message.params.context
      contexts.set(`${message.sessionId}:${context.id}`, {
        sessionId: message.sessionId, id: context.id, default: context.auxData?.isDefault
      })
    } else if (message.method === 'Runtime.executionContextDestroyed') {
      contexts.delete(`${message.sessionId}:${message.params.executionContextId}`)
    } else if (message.method === 'Runtime.exceptionThrown') {
      const details = message.params.exceptionDetails
      const messageText = details.exception?.description || details.text
      report.rendererErrors ||= []
      if (report.rendererErrors.length < 8) report.rendererErrors.push(safeError(messageText))
    } else if (message.method === 'Log.entryAdded') {
      if (message.params.entry.level === 'error') {
        report.browserErrors ||= []
        const entry = safeError(message.params.entry.text)
        if (report.browserErrors.length < 8 && !report.browserErrors.includes(entry)) report.browserErrors.push(entry)
      }
    } else if (message.method === 'Network.responseReceived') {
      const response = message.params.response
      let host
      try { host = new URL(response.url).hostname } catch {}
      if (host) {
        report.networkResponses ||= {}
        const key = `${host}:${response.status}:${message.params.type}`
        report.networkResponses[key] = (report.networkResponses[key] || 0) + 1
      }
    } else if (message.method === 'Network.loadingFailed') {
      report.networkFailures ||= []
      const value = {type: message.params.type, error: safeError(message.params.errorText)}
      if (report.networkFailures.length < 12) report.networkFailures.push(value)
    }
  })
  return { contexts, send(method, params = {}, sessionId) {
    return new Promise((resolve, reject) => {
      const id = ++nextId
      const timeout = setTimeout(() => { pending.delete(id); reject(Error('CDP command timeout')) }, 15000)
      pending.set(id, {
        resolve: value => { clearTimeout(timeout); resolve(value) },
        reject: error => { clearTimeout(timeout); reject(error) }
      })
      ws.send(JSON.stringify({ id, method, params, ...(sessionId ? { sessionId } : {}) }))
    })
  }
  }
}
async function cli(args) {
  try {
    const result = await run(binary, ['--provider', 'anime47', '--data-dir', data, ...args, '--json'], {
      cwd: temporary, timeout: 65000, maxBuffer: 8 * 1024 * 1024
    })
    return JSON.parse(result.stdout).data
  } catch (error) {
    // execFile errors may contain token-bearing child output. Keep diagnostics
    // limited to the stable JSON error code from the native command.
    let code
    try { code = JSON.parse(error.stdout || error.stderr).error?.code } catch {}
    throw Error(`Native ${args[0]} failed${code ? `: ${code}` : ''}`)
  }
}
async function evaluate(client, context, expression) {
  const result = await client.send('Runtime.evaluate', {
    contextId: context.id, expression, returnByValue: true, userGesture: true, awaitPromise: true
  }, context.sessionId)
  if (result.exceptionDetails) throw Error('Video evaluation failed')
  return result.result?.value
}
try {
  await mkdir(data, { mode: 0o700 })
  const sourceData = process.env.NEKOSTREAM_TEST_AUTH_DATA_DIR || path.join(os.homedir(), '.nekostream-cli')
  const sessions = JSON.parse(await readFile(path.join(sourceData, 'auth-sessions.json'), 'utf8'))
  assert(sessions.anime47, 'Missing saved Anime47 login; run nekostream --provider anime47 auth login')
  await writeFile(path.join(data, 'auth-sessions.json'), JSON.stringify({ anime47: sessions.anime47 }), { mode: 0o600 })
  await writeFile(path.join(data, 'settings.json'), JSON.stringify({ discordRpcEnabled: false, autoPlayNext: false }), { mode: 0o600 })
  const status = await cli(['auth', 'status'])
  assert(status.authenticated, 'Saved session is not authenticated')
  const query = process.env.NEKOSTREAM_TEST_QUERY || 'one piece'
  const cards = await cli(['search', query])
  assert(cards.length, 'Search has no results')
  const card = cards.find(card => card.title.toLowerCase() === query.toLowerCase()) || cards[0]
  const episodes = await cli(['episodes', card.id])
  assert(episodes.length, 'Provider returned no episodes')
  const episode = process.env.NEKOSTREAM_TEST_EPISODE
    ? episodes.find(episode => Number(episode.number) === Number(process.env.NEKOSTREAM_TEST_EPISODE))
    : episodes[0]
  assert(episode, 'Requested episode does not exist')
  report.title = card.title
  report.episode = Number(episode.number)
  const listener = createServer()
  listener.listen(0, '127.0.0.1'); await once(listener, 'listening')
  const port = listener.address().port
  await new Promise(resolve => listener.close(resolve))
  const electron = process.env.NEKOSTREAM_ELECTRON_PATH || path.join(root, 'player/node_modules/electron/dist/electron')
  const wrapper = path.join(temporary, 'electron-wrapper')
  const quote = value => "'" + value.replaceAll("'", "'\"'\"'") + "'"
  const electronArgs = [
    `--remote-debugging-port=${port}`, '--remote-debugging-address=127.0.0.1',
    '--no-sandbox', '--disable-gpu', '--autoplay-policy=no-user-gesture-required',
    `--user-data-dir=${path.join(temporary, 'electron-profile')}`
  ]
  await writeFile(wrapper, `#!/bin/sh\nexec ${[electron, ...electronArgs].map(quote).join(' ')} "$@"\n`, { mode: 0o700 })
  const args = [binary, '--provider', 'anime47', '--data-dir', data, '--player-dir', playerDirectory,
    'watch', card.id, '--episode', String(episode.number), '--server', '1']
  const env = { ...process.env, NEKOSTREAM_ELECTRON_PATH: wrapper, XDG_CONFIG_HOME: path.join(temporary, 'config') }
  delete env.ELECTRON_RUN_AS_NODE
  child = spawn('xvfb-run', ['-a', '-s', '-screen 0 1280x800x24', ...args], { env, stdio: 'ignore', detached: true })
  const exited = once(child, 'exit')
  let version
  const launchDeadline = Date.now() + 65000
  while (!version && Date.now() < launchDeadline && child.exitCode === null) {
    try { version = await fetch(`http://127.0.0.1:${port}/json/version`).then(response => response.json()) } catch {}
    await wait(150)
  }
  assert(version, 'Rust watch did not open the player')
  // Do not attach while Electron is registering the guest webview element.
  await wait(3000)
  socket = new WebSocket(version.webSocketDebuggerUrl)
  await once(socket, 'open')
  const client = cdp(socket), attached = new Set(), previous = new Map()
  let videoContext
  const started = Date.now()
  const playbackDeadline = started + 90000
  while (!videoContext && Date.now() < playbackDeadline) {
    const targets = (await client.send('Target.getTargets')).targetInfos
    for (const target of targets.filter(target => ['page', 'webview', 'iframe'].includes(target.type) && !attached.has(target.targetId))) {
      try {
        const { sessionId } = await client.send('Target.attachToTarget', { targetId: target.targetId, flatten: true })
        attached.add(target.targetId)
        await client.send('Runtime.enable', {}, sessionId)
        await client.send('Log.enable', {}, sessionId)
        await client.send('Network.enable', {}, sessionId)
      } catch {}
    }
    for (const [key, context] of client.contexts) {
      if (!context.default) continue
      try {
        const state = await evaluate(client, context, `(() => {const v=document.querySelector('video');if(!v)return null;v.play().catch(()=>{});return {width:v.videoWidth,height:v.videoHeight,frames:v.getVideoPlaybackQuality().totalVideoFrames,audioBytes:v.webkitAudioDecodedByteCount||0,time:v.currentTime,duration:Number.isFinite(v.duration)?v.duration:null,readyState:v.readyState,error:v.error?.code||null,paused:v.paused,nested:window!==window.top}})()`)
        if (!state) {
          const shell = await evaluate(client, context, `(() => {const overlay=document.querySelector('#loading-overlay');if(!overlay)return null;return {title:document.querySelector('#player-title')?.textContent,loading:document.querySelector('#loading-title')?.textContent,overlayDisplay:getComputedStyle(overlay).display,webviews:document.querySelectorAll('webview').length,artplayers:document.querySelectorAll('.art-video-player').length}})()`)
          if (shell) report.playerShell = shell
          continue
        }
        const before = previous.get(key)
        previous.set(key, state)
        report.lastVideo = state
        if (before && state.width > 0 && state.frames >= 3 && state.audioBytes > 0 &&
            !state.paused && !state.error && state.time - before.time > 0.2 &&
            state.frames > before.frames && state.audioBytes > before.audioBytes) {
          report.playing = state
          report.continuousPlayback = {
            timeAdvanced: state.time - before.time, framesAdvanced: state.frames - before.frames,
            audioBytesAdvanced: state.audioBytes - before.audioBytes
          }
          report.elapsedMs = Date.now() - started
          videoContext = context
          break
        }
      } catch {}
    }
    await wait(800)
  }
  assert(videoContext, 'No continuously advancing video and audio observed within 90 seconds')
  const subtitleDeadline = Date.now() + 12000
  do {
    report.subtitles = await evaluate(client, videoContext, `(() => {const art=window.Artplayer?.instances?.[0];if(!art)return null;const setting=art.setting.find('subtitles');return {available:setting?.selector?.filter(item=>item.url).length||0,selected:setting?.tooltip||null,cues:art.subtitle.cues?.length||0,enabled:art.subtitle.show}})()`)
    if (!report.subtitles?.available || report.subtitles.cues > 0) break
    await wait(400)
  } while (Date.now() < subtitleDeadline)
  if (report.subtitles?.available) assert(report.subtitles.cues > 0, 'Provider subtitles did not load')
  report.pause = await evaluate(client, videoContext, `(async()=>{const v=document.querySelector('video');v.pause();const t=v.currentTime;await new Promise(r=>setTimeout(r,300));return {paused:v.paused,delta:Math.abs(v.currentTime-t)}})()`)
  assert(report.pause.paused && report.pause.delta < 0.1, 'Pause did not hold position')
  report.seek = await evaluate(client, videoContext, `(async()=>{const v=document.querySelector('video');const target=Math.min(v.currentTime+35,v.duration-1);const done=new Promise((resolve,reject)=>{v.addEventListener('seeked',()=>resolve(v.currentTime),{once:true});setTimeout(()=>reject(Error('Seek timeout')),12000)});v.currentTime=target;return {target,time:await done}})()`)
  assert(Math.abs(report.seek.time - report.seek.target) < 0.5, 'Seek did not reach target')
  report.resume = await evaluate(client, videoContext, `(async()=>{const v=document.querySelector('video');const t=v.currentTime;await v.play();await new Promise(r=>setTimeout(r,700));return {paused:v.paused,delta:v.currentTime-t}})()`)
  assert(!report.resume.paused && report.resume.delta > 0.1, 'Resume did not advance')
  const targets = (await client.send('Target.getTargets')).targetInfos
  const outer = targets.find(target => target.url.includes('player.html'))
  assert(outer, 'Player window target absent')
  await client.send('Target.closeTarget', { targetId: outer.targetId })
  const [exitCode] = await Promise.race([exited, wait(8000).then(() => { throw Error('Player did not exit after close') })])
  report.exitCode = exitCode
  assert.equal(exitCode, 0)
  const history = JSON.parse(await readFile(path.join(data, 'history.json'), 'utf8'))
  report.historySaved = history.some(item => item.provider === 'anime47' && item.animeId === card.id)
  assert(report.historySaved, 'Successful watch did not save isolated history')
  report.passed = true
} catch (error) {
  report.passed = false
  // All errors above have intentionally URL-free messages.
  report.error = safeError(error.message)
  process.exitCode = 1
} finally {
  socket?.close()
  if (child?.exitCode === null) { try { process.kill(-child.pid, 'SIGTERM') } catch {} }
  const destination = path.join(root, process.env.NEKOSTREAM_LIVE_REPORT || 'rust/research/anime47-live-player.json')
  await mkdir(path.dirname(destination), { recursive: true })
  await writeFile(destination, JSON.stringify(report, null, 2) + '\n')
  console.log(JSON.stringify(report, null, 2))
  await rm(temporary, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 }).catch(() => {})
}
