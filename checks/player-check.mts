import assert from 'node:assert/strict'
import {
  hostnameOf,
  isAnime47ApiUrl,
  hostMatches,
  isProviderHost,
  isStreamHost,
  isPlaybackHost,
  parseMediaProxyUrl,
  parseStreamPayload,
  isIntrusiveAdHost
} from '../player-policy.ts'

console.log('--- Player Policy Checks ---')

// 1. hostnameOf
assert.equal(hostnameOf('https://animevietsub.site/phim/123'), 'animevietsub.site')
assert.equal(hostnameOf('https://CDN.ANIME47.BEST/xem/'), 'cdn.anime47.best')
assert.equal(hostnameOf('invalid-url'), '')
assert.equal(hostnameOf(null), '')
assert.equal(hostnameOf(undefined), '')
console.log('  ok  hostnameOf normalization')

// 2. hostMatches
assert.equal(hostMatches('abyss.to', ['abyss.to', 'hydrax.net']), true)
assert.equal(hostMatches('cdn.abyss.to', ['abyss.to', 'hydrax.net']), true)
assert.equal(hostMatches('attackerabyss.to', ['abyss.to', 'hydrax.net']), false)
assert.equal(hostMatches('abyss.to.attacker.com', ['abyss.to']), false)
console.log('  ok  hostMatches precision')

// 3. isProviderHost
assert.equal(isProviderHost('animevietsub.site'), true)
assert.equal(isProviderHost('cdn.animevietsub.bz'), true)
assert.equal(isProviderHost('anime47.best'), true)
assert.equal(isProviderHost('api.anime47.love'), true)
assert.equal(isProviderHost('animevietsub.evil.example'), false)
assert.equal(isProviderHost('anime47.attacker.com'), false)
assert.equal(isProviderHost('localhost'), false)
assert.equal(isProviderHost(''), false)
console.log('  ok  isProviderHost registrable-label matching')

// 4. isStreamHost
assert.equal(isStreamHost('abyss.to'), true)
assert.equal(isStreamHost('play.abyss.to'), true)
assert.equal(isStreamHost('abyssplayer.com'), true)
assert.equal(isStreamHost('player.abyssplayer.com'), true)
assert.equal(isStreamHost('iamcdn.net'), true)
assert.equal(isStreamHost('storage.googleapiscdn.com'), true)
assert.equal(isStreamHost('stream.googleapiscdn.com'), true)
assert.equal(isStreamHost('localhost'), true)
assert.equal(isStreamHost('adnetwork.com'), false)
console.log('  ok  isStreamHost matching')

// 5. isPlaybackHost
assert.equal(isPlaybackHost('animevietsub.site', []), true)
assert.equal(isPlaybackHost('storage.googleapiscdn.com', []), true)
assert.equal(isPlaybackHost('stream.googleapiscdn.com', []), true)
assert.equal(isPlaybackHost('custom-cdn.net', ['custom-cdn.net']), true)
assert.equal(isPlaybackHost('unauthorized.net', ['custom-cdn.net']), false)
console.log('  ok  isPlaybackHost isolation')

// 6. parseStreamPayload
const validPayload = {
  url: 'https://storage.googleapiscdn.com/video/1234.m3u8',
  headers: {
    Referer: 'https://animevietsub.site',
    Origin: 'https://animevietsub.site',
    'User-Agent': 'Mozilla/5.0 TestUA',
    'X-Malicious-Header': 'steal-token'
  },
  sessionStorageState: { access_token: 'session-jwt', user: '{"id":1}', bad: 1 as any },
  localStorageState: {
    access_token: 'valid-jwt-token',
    invalid_number: 12345 as any
  }
}
const encoded = Buffer.from(JSON.stringify(validPayload)).toString('base64')
const parsed = parseStreamPayload(encoded)

assert.equal(parsed.url, validPayload.url)
assert.equal(parsed.headers.Referer, 'https://animevietsub.site')
assert.equal(parsed.headers.Origin, 'https://animevietsub.site')
assert.equal(parsed.headers['User-Agent'], 'Mozilla/5.0 TestUA')
assert.equal((parsed.headers as any)['X-Malicious-Header'], undefined)
assert.equal(parsed.localStorageState.access_token, 'valid-jwt-token')
assert.deepEqual(parsed.sessionStorageState, { access_token: 'session-jwt', user: '{"id":1}' })
assert.equal((parsed.localStorageState as any).invalid_number, undefined)

// Rejected payloads
assert.throws(() => parseStreamPayload('invalid-base64-json@@'), /Stream payload/)
assert.throws(
  () => parseStreamPayload(Buffer.from(JSON.stringify([])).toString('base64')),
  /Stream payload must be a JSON object/
)
assert.throws(
  () => parseStreamPayload(Buffer.from(JSON.stringify({ url: 'ftp://bad' })).toString('base64')),
  /Stream payload is missing an http\(s\) url/
)
console.log('  ok  stream payload validation and sanitization')

// Direct/proxy media stays distinct from the required HDX/DU iframe path.
const proxyQuery = new URLSearchParams({
  url: 'https://storage.googleapiscdn.com/playlist/master.m3u8?signature=a%2Fb',
  referer: 'https://animevietsub.site/phim/synthetic/'
})
const proxyUrl = `nekostream-media://proxy?${proxyQuery}`
assert.deepEqual(parseMediaProxyUrl(proxyUrl), {
  url: 'https://storage.googleapiscdn.com/playlist/master.m3u8?signature=a%2Fb',
  referer: 'https://animevietsub.site/phim/synthetic/'
})
assert.equal(parseStreamPayload(Buffer.from(JSON.stringify({ url: proxyUrl, type: 'hls' })).toString('base64')).url, proxyUrl)
for (const invalid of [
  'nekostream-media://other?url=https://storage.googleapiscdn.com/v.m3u8',
  'nekostream-media://proxy/private?url=https://storage.googleapiscdn.com/v.m3u8',
  'nekostream-media://user:secret@proxy?url=https://storage.googleapiscdn.com/v.m3u8',
  'nekostream-media://proxy?url=file:///etc/passwd',
  'nekostream-media://proxy?url=nekostream-media://proxy',
  'nekostream-media://proxy?url=https://attacker.example/playlist.m3u8',
  'nekostream-media://proxy?url=http://127.0.0.1/private',
  'nekostream-media://proxy?url=https://storage.googleapiscdn.com.attacker.example/v',
  'nekostream-media://proxy?url=https://storage.googleapiscdn.com/v&url=https://attacker.example/v',
  'nekostream-media://proxy?url=https://user:secret@storage.googleapiscdn.com/v',
  'nekostream-media://proxy?url=https://storage.googleapiscdn.com/v&referer=javascript:alert(1)',
  'nekostream-media://proxy?url=https://storage.googleapiscdn.com/v&referer=https://animevietsub.site/%0d%0aX-Injected:1',
]) {
  assert.equal(parseMediaProxyUrl(invalid), null, invalid)
  assert.throws(() => parseStreamPayload(Buffer.from(JSON.stringify({ url: invalid, type: 'hls' })).toString('base64')), /Stream payload/)
}
assert.throws(() => parseStreamPayload(Buffer.from(JSON.stringify({ url: proxyUrl, type: 'iframe' })).toString('base64')), /Iframe stream payload/)
for (const iframeUrl of ['https://abyss.to/synthetic', 'https://storage.googleapiscdn.com/player/synthetic']) {
  assert.equal(parseStreamPayload(Buffer.from(JSON.stringify({ url: iframeUrl, type: 'iframe' })).toString('base64')).url, iframeUrl)
}
for (const target of ['https://pl.vlogphim.net/file/fixture?token=synthetic', 'https://cdn2.nonprofitimgs.asia/segment.png', 'https://animevui.com/subtitles/fixture.vtt']) {
  assert.equal(parseMediaProxyUrl(`nekostream-media://proxy?${new URLSearchParams({url:target})}`)?.url, target)
}
for (const target of ['https://pl.vlogphim.net.attacker.example/file/fixture', 'https://nonprofitimgs.asia.attacker.example/segment.png']) {
  assert.equal(parseMediaProxyUrl(`nekostream-media://proxy?${new URLSearchParams({url:target})}`), null)
}
console.log('  ok  restricted custom media proxy and unchanged iframe URLs')

// 7. isIntrusiveAdHost
assert.equal(isIntrusiveAdHost('sin88.club'), true)
assert.equal(isIntrusiveAdHost('popads.net'), true)
assert.equal(isIntrusiveAdHost('banner-188bet.com'), true)
assert.equal(isIntrusiveAdHost('animevietsub.site'), false)
assert.equal(isIntrusiveAdHost('storage.googleapiscdn.com'), false)
console.log('  ok  ad host identification')

console.log('\nplayer-check: all checks passed\n')


assert.equal(isAnime47ApiUrl('https://animevui.com/api/episodes/123'), true)
for (const url of [
  'https://animevui.com.attacker.example/api/user/me',
  'https://cdn.animevui.com/api/user/me',
  'https://animevui.com:8443/api/user/me',
  'https://attacker.example/?u=https://animevui.com/api/user/me',
  'http://animevui.com/api/user/me',
  'https://animevui.com/advertising',
  'https://user:password@animevui.com/api/user/me',
]) assert.equal(isAnime47ApiUrl(url), false)
console.log('  ok  Anime47 exact API host and path isolation')

// Execute the real preload in a minimal DOM: private namespaces may be restored
// only at a provider origin, including an explicit exact-origin loopback fixture.
const { readFileSync } = await import('node:fs')
const { runInNewContext } = await import('node:vm')
const preloadSource = readFileSync(new URL('../webview-preload.js', import.meta.url), 'utf8')
function replayPreload(url: string, payload: any) {
  const local: Record<string, string> = {}, session: Record<string, string> = {}
  const location = new URL(url)
  const noop = () => {}
  const document = {
    readyState: 'loading', head: { appendChild: noop }, documentElement: { appendChild: noop },
    createElement: () => ({ style: {}, setAttribute: noop }),
    write: noop, addEventListener: noop, querySelectorAll: () => []
  }
  const window = { location, console: { log: noop, warn: noop, error: noop }, history: {}, addEventListener: noop, setInterval: noop }
  runInNewContext(preloadSource, {
    window, document, URL, console: window.console, __streamInfo: payload,
    localStorage: { setItem: (k: string, v: string) => { local[k] = v } },
    sessionStorage: { setItem: (k: string, v: string) => { session[k] = v } },
    setInterval: noop, setTimeout: noop,
  })
  return { local, session }
}
const namespacePayload = {
  provider: 'anime47', url: 'https://anime47.best/xem/fixture',
  headers: { Origin: 'https://anime47.best', Referer: 'https://anime47.best/' },
  localStorageState: { refresh_token: 'synthetic-refresh' },
  sessionStorageState: { access_token: 'synthetic-access', user: '{"id":1}' }
}
assert.deepEqual(replayPreload(namespacePayload.url, namespacePayload), {
  local: { refresh_token: 'synthetic-refresh' }, session: { access_token: 'synthetic-access', user: '{"id":1}' }
})
assert.deepEqual(replayPreload('https://anime47.attacker.example/xem/', namespacePayload), { local: {}, session: {} })
assert.deepEqual(replayPreload('https://abyss.to/embed/', namespacePayload), { local: {}, session: {} })
const loopbackPayload = { ...namespacePayload, url: 'http://127.0.0.1:1234/xem/fixture', headers: { Origin: 'http://127.0.0.1:1234', Referer: 'http://127.0.0.1:1234/' } }
assert.equal(replayPreload(loopbackPayload.url, loopbackPayload).session.access_token, 'synthetic-access')
assert.deepEqual(replayPreload('http://127.0.0.1:5678/xem/fixture', loopbackPayload), { local: {}, session: {} })
assert.equal(replayPreload(namespacePayload.url, { ...namespacePayload, sessionStorageState: {}, localStorageState: { access_token: 'legacy' } }).session.access_token, 'legacy')
console.log('  ok  separate Anime47 namespaces, legacy replay and unrelated-origin isolation')
