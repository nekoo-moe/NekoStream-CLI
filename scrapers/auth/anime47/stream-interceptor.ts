import { loadAuthSession } from '../../../storage'
import { getProviderBaseUrl } from '../../domain-resolver'

/**
 * Use Playwright to intercept the actual M3U8/MP4 stream URL from an Anime47 watch page.
 */
export async function interceptA47StreamUrl(watchPageUrl: string): Promise<{
  url: string
  type: 'hls' | 'mp4' | 'dash'
  referer: string
} | null> {
  const session = loadAuthSession('anime47')
  const lsSnapshot = session?.localStorageState ?? null
  const token = session?.accessToken ?? null

  if (!token && !lsSnapshot) return null

  const A47_ORIGIN = getProviderBaseUrl('anime47') || 'https://anime47.best'
  const { chromium } = await import('playwright')
  let browser: import('playwright').Browser | null = null

  try {
    browser = await chromium.launch({
      headless: true,
      args: ['--no-sandbox', '--disable-dev-shm-usage']
    })
    const context = await browser.newContext({
      locale: 'vi-VN',
      userAgent:
        'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36'
    })

    // Block images/fonts but NOT video/media (we need to intercept those requests)
    await context.route('**/*.{png,jpg,jpeg,gif,webp,svg,ico,woff,woff2,ttf}', r => r.abort())

    let capturedStreamUrl: string | null = null
    let capturedType: 'hls' | 'mp4' | 'dash' = 'hls'

    // Intercept ALL requests — look for M3U8/MP4/playlist patterns
    context.on('request', request => {
      if (capturedStreamUrl) return
      const url = request.url()
      const lower = url.toLowerCase()
      if (lower.includes('.m3u8')) {
        capturedStreamUrl = url
        capturedType = 'hls'
      } else if (
        lower.includes('/playlist/') ||
        lower.includes('/hls/') ||
        lower.includes('/stream/')
      ) {
        capturedStreamUrl = url
        capturedType = 'hls'
      } else if (
        lower.includes('.mp4') &&
        !lower.includes('thumbnail') &&
        !lower.includes('poster')
      ) {
        capturedStreamUrl = url
        capturedType = 'mp4'
      } else if (lower.includes('.mpd')) {
        capturedStreamUrl = url
        capturedType = 'dash'
      }
    })

    const page = await context.newPage()

    // Prime origin and restore localStorage
    await page
      .goto(A47_ORIGIN, { waitUntil: 'domcontentloaded', timeout: 15000 })
      .catch(() => {})
    if (lsSnapshot && Object.keys(lsSnapshot).length > 0) {
      await page.evaluate(snap => {
        Object.entries(snap).forEach(([k, v]) => {
          try {
            localStorage.setItem(k, v)
          } catch {}
        })
      }, lsSnapshot)
    } else if (token) {
      await page.evaluate(jwt => {
        ;['access_token', 'token', 'auth_token'].forEach(k => {
          try {
            localStorage.setItem(k, jwt)
          } catch {}
        })
      }, token)
    }

    await page.goto(watchPageUrl, { waitUntil: 'networkidle', timeout: 30000 })

    // Wait up to 12s for JWPlayer to initialize and make its first stream request
    const deadline = Date.now() + 12000
    while (!capturedStreamUrl && Date.now() < deadline) {
      await page.waitForTimeout(500)

      // Fallback: try to extract URL from JWPlayer API
      if (!capturedStreamUrl) {
        capturedStreamUrl = await page
          .evaluate(() => {
            try {
              const jw = (window as any).jwplayer?.()
              if (!jw) return null
              const item = jw.getPlaylistItem?.()
              const file = item?.file || item?.sources?.[0]?.file
              if (file && file.startsWith('http')) return file
            } catch {}
            // Also check video element
            const video = document.querySelector('video')
            if (video?.src && video.src.startsWith('http') && !video.src.includes('blob:')) {
              return video.src
            }
            if (video?.currentSrc && video.currentSrc.startsWith('http')) return video.currentSrc
            return null
          })
          .catch(() => null)

        if (capturedStreamUrl) {
          const lower = capturedStreamUrl.toLowerCase()
          capturedType = lower.includes('.mp4')
            ? 'mp4'
            : lower.includes('.mpd')
              ? 'dash'
              : 'hls'
        }
      }
    }

    if (capturedStreamUrl) {
      return { url: capturedStreamUrl, type: capturedType, referer: A47_ORIGIN }
    }

    console.warn(`[A47] Could not intercept stream URL from ${watchPageUrl}`)
    return null
  } catch (err) {
    console.error(`[A47] Stream interception error:`, err)
    return null
  } finally {
    await browser?.close().catch(() => {})
  }
}

