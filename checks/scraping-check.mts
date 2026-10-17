import assert from 'node:assert/strict'
import {
  ProviderUnavailableError,
  SiteDownError,
  AuthenticationRequiredError,
  RateLimitedError,
  BlockedRequestError,
  StreamNotFoundError,
  StorageError
} from '../scrapers/errors'
import { decodeHtml, absolutizeUrl, isTimeoutLikeError } from '../scrapers/html-utils'
import { isIntrusiveAdHost, isAdUrl } from '../scrapers/adblock-policy'
import {
  createTimeoutController,
  sharedBlockedHosts,
  jitteredWait
} from '../scrapers/http-client'

async function run(): Promise<void> {
  // ── Error taxonomy ───────────────────────────────────────────────────────────
  {
    const err = new ProviderUnavailableError('AnimeVietsub')
    assert.equal(err.name, 'ProviderUnavailableError')
    assert.ok(err instanceof ProviderUnavailableError)
    assert.ok(err instanceof SiteDownError)
    assert.ok(err instanceof Error)

    const legacyErr = new SiteDownError('Anime47')
    assert.ok(legacyErr instanceof SiteDownError)
    assert.ok(legacyErr instanceof ProviderUnavailableError)

    const authErr = new AuthenticationRequiredError('Anime47')
    assert.ok(authErr instanceof AuthenticationRequiredError)
    assert.ok(authErr.message.includes('đăng nhập'))

    const rateErr = new RateLimitedError('AniList', 60)
    assert.ok(rateErr instanceof RateLimitedError)
    assert.equal(rateErr.retryAfterSeconds, 60)

    const blockedErr = new BlockedRequestError('https://example.com/api', 403, 'Cloudflare')
    assert.ok(blockedErr instanceof BlockedRequestError)
    assert.equal(blockedErr.statusCode, 403)

    const streamErr = new StreamNotFoundError('DU', 'HLS stream offline')
    assert.ok(streamErr instanceof StreamNotFoundError)
    assert.equal(streamErr.serverName, 'DU')

    const storageErr = new StorageError('/path/to/store', 'write', new Error('disk full'))
    assert.ok(storageErr instanceof StorageError)
    assert.ok(storageErr.message.includes('disk full'))
  }
  console.log('  ok  error taxonomy and Symbol.hasInstance')

  // ── HTML & URL utilities ──────────────────────────────────────────────────────
  {
    assert.equal(decodeHtml(''), '')
    assert.equal(
      decodeHtml('&quot;Hello &amp; welcome &#039;Neko&#039; &lt;3&gt;&quot;'),
      '"Hello & welcome \'Neko\' <3>"'
    )
    assert.equal(decodeHtml('&#x2F;test&#47;path&nbsp;here'), '/test/path here')
    assert.equal(decodeHtml('&#65;&#66;&#67; &#x44;&#x45;&#x46;'), 'ABC DEF')

    // Absolutize URL
    const base = 'https://animevietsub.tv'
    assert.equal(absolutizeUrl(base, ''), '')
    assert.equal(absolutizeUrl(base, 'https://cdn.example.com/video.mp4'), 'https://cdn.example.com/video.mp4')
    assert.equal(absolutizeUrl(base, '//cdn.example.com/video.mp4'), 'https://cdn.example.com/video.mp4')
    assert.equal(absolutizeUrl(base, '/phim/one-piece-a123'), 'https://animevietsub.tv/phim/one-piece-a123')
    assert.equal(absolutizeUrl(base + '/', 'phim/naruto'), 'https://animevietsub.tv/phim/naruto')

    // Timeout-like error
    assert.ok(isTimeoutLikeError(new Error('The operation was aborted due to timeout')))
    const abortErr = new Error('AbortError')
    abortErr.name = 'AbortError'
    assert.ok(isTimeoutLikeError(abortErr))
    assert.equal(isTimeoutLikeError(new Error('Generic failure')), false)
    assert.equal(isTimeoutLikeError('not an error'), false)
  }
  console.log('  ok  html decoding and url absolutization')

  // ── Ad-block policy ──────────────────────────────────────────────────────────
  {
    assert.ok(isIntrusiveAdHost('sub.kubet88.com'))
    assert.ok(isIntrusiveAdHost('play.in88.site'))
    assert.ok(isIntrusiveAdHost('ads.popads.net'))
    assert.ok(isIntrusiveAdHost('analytics.histats.com'))

    // Strict hostname checks - must NOT false positive on legitimate words
    assert.equal(isIntrusiveAdHost('betterstream.com'), false)
    assert.equal(isIntrusiveAdHost('alphabet.org'), false)
    assert.equal(isIntrusiveAdHost('beta.animevietsub.tv'), false)

    assert.ok(isAdUrl('https://example.com/banner/win88-bonus.jpg'))
    assert.ok(isAdUrl('https://cdn.site/apihrx/1s_blank.mp4'))
    assert.equal(isAdUrl('https://animevietsub.tv/phim/attack-on-titan'), false)
  }
  console.log('  ok  adblock policies and precision host checks')

  // ── HTTP infrastructure ──────────────────────────────────────────────────────
  {
    assert.ok(sharedBlockedHosts.has('animevietsub.bz'))

    const { signal, clear } = createTimeoutController(5000)
    assert.equal(signal.aborted, false)
    clear()

    const start = Date.now()
    await jitteredWait(0, 10, 20)
    const elapsed = Date.now() - start
    assert.ok(elapsed >= 10, `Expected backoff >= 10ms, got ${elapsed}ms`)
  }
  console.log('  ok  http throttle, timeout controller, and backoff')

  // ── Version comparator ────────────────────────────────────────────────────────
  {
    const { isNewerVersion } = await import('../cli/update-check.ts')
    assert.equal(isNewerVersion('2026.4.3', '2026.4.2'), true)
    assert.equal(isNewerVersion('2026.4.2', '2026.4.3'), false)
    assert.equal(isNewerVersion('2026.4.3', '2026.4.3'), false)
    assert.equal(isNewerVersion('2026.5.0', '2026.4.3'), true)
    assert.equal(isNewerVersion('2027.1.0', '2026.4.3'), true)
    assert.equal(isNewerVersion('2026.4.3', '2027.1.0'), false)
  }
  console.log('  ok  version comparison and upgrade gating')

  console.log('\nscraping-check: all checks passed\n')
}

run().catch((err) => {
  console.error('\nscraping-check: FAILED\n', err)
  process.exit(1)
})

