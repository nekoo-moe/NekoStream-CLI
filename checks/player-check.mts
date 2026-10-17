import assert from 'node:assert/strict'
import {
  hostnameOf,
  hostMatches,
  isProviderHost,
  isStreamHost,
  isPlaybackHost,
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

// 7. isIntrusiveAdHost
assert.equal(isIntrusiveAdHost('sin88.club'), true)
assert.equal(isIntrusiveAdHost('popads.net'), true)
assert.equal(isIntrusiveAdHost('banner-188bet.com'), true)
assert.equal(isIntrusiveAdHost('animevietsub.site'), false)
assert.equal(isIntrusiveAdHost('storage.googleapiscdn.com'), false)
console.log('  ok  ad host identification')

console.log('\nplayer-check: all checks passed\n')

