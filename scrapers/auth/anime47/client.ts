import { loadAuthSession, saveAuthSession } from '../../../storage'
import { getProviderBaseUrl } from '../../domain-resolver'
import type { UserDataItem } from '../auth-types'

export function buildA47Headers(
  authToken?: string | null,
  cookieHeader?: string | null
): Record<string, string> {
  const base = getProviderBaseUrl('anime47')
  const headers: Record<string, string> = {
    'User-Agent':
      'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36',
    Accept: 'application/json, text/plain, */*',
    'Accept-Language': 'vi-VN,vi;q=0.9,en-US;q=0.8,en;q=0.7',
    Referer: base + '/',
    Origin: base
  }
  if (authToken) headers['Authorization'] = `Bearer ${authToken}`
  if (cookieHeader) headers['Cookie'] = cookieHeader
  return headers
}

export function getA47ApiBase(): string {
  const base = getProviderBaseUrl('anime47')
  return base.replace(/\.[a-z]+$/, '.love') + '/api'
}

export function mapA47Item(item: any): UserDataItem | null {
  if (!item || typeof item !== 'object') return null
  const base = getProviderBaseUrl('anime47')
  const link = String(item.link || item.canonical_url || item.url || '')
  const idMatch = link.match(/\/phim\/([^/]+)\/m(\d+)/i)
  const animeId = idMatch
    ? `${idMatch[1]}-m${idMatch[2]}`
    : String(item.id || item.anime_id || '')
  const title = String(item.title || item.name || '').trim()
  if (!animeId || !title) return null
  const rawPoster = String(item.poster || item.thumbnail || item.image || '')
  const thumbnail = rawPoster
    ? rawPoster.startsWith('/')
      ? `${base}${rawPoster}`
      : rawPoster
    : undefined
  return {
    animeId,
    title,
    thumbnail,
    url: link.startsWith('http') ? link : `${base}${link}`,
    status: String(item.status || item.list_status || '')
  }
}

/**
 * Get Anime47 user ID from stored session or API.
 */
export async function getAnime47UserId(
  headers: Record<string, string>
): Promise<string | number | null> {
  const session = loadAuthSession('anime47')
  if (session?.userId) return session.userId

  // Fetch from profile API
  try {
    const apiBase = getA47ApiBase()
    const res = await fetch(`${apiBase}/user/me`, { headers })
    if (res.ok) {
      const data = (await res.json()) as any
      const userId = data?.id || data?.user_id || data?.data?.id
      if (userId) {
        saveAuthSession('anime47', { ...session!, userId })
        return userId
      }
    }
  } catch {
    /* ignore */
  }
  return null
}

/**
 * Fetch an Anime47 page using Playwright headless with full localStorage restored.
 */
export async function fetchA47Page(url: string): Promise<string | null> {
  const session = loadAuthSession('anime47')
  const token = session?.accessToken ?? null
  const lsSnapshot = session?.localStorageState ?? null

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

    // Block heavy assets for speed
    await context.route('**/*.{png,jpg,jpeg,gif,webp,svg,ico,woff,woff2,ttf,mp4,webm,mp3}', r =>
      r.abort()
    )

    const page = await context.newPage()

    // Step 1: Prime the origin by navigating to homepage first
    await page
      .goto(A47_ORIGIN, { waitUntil: 'domcontentloaded', timeout: 20000 })
      .catch(() => {})

    // Step 2: Restore full localStorage snapshot from login session
    if (lsSnapshot && Object.keys(lsSnapshot).length > 0) {
      await page.evaluate(snapshot => {
        try {
          Object.entries(snapshot).forEach(([k, v]) => {
            try {
              localStorage.setItem(k, v)
            } catch {}
          })
        } catch {}
      }, lsSnapshot)
    } else if (token) {
      await page.evaluate(jwt => {
        ;['access_token', 'token', 'auth_token', 'authToken'].forEach(k => {
          try {
            localStorage.setItem(k, jwt)
          } catch {}
        })
      }, token)
    }

    // Special handling for API endpoints to bypass Cloudflare while sending headers
    if (url.includes('/api/')) {
      await page
        .goto(A47_ORIGIN, { waitUntil: 'domcontentloaded', timeout: 20000 })
        .catch(() => {})
      const apiResponse = await page.evaluate(
        async ({ apiUrl, jwt }) => {
          try {
            const res = await fetch(apiUrl, {
              headers: {
                Authorization: jwt ? `Bearer ${jwt}` : '',
                Accept: 'application/json'
              }
            })
            return await res.text()
          } catch {
            return null
          }
        },
        { apiUrl: url, jwt: token }
      )

      if (apiResponse) return apiResponse
    }

    // Step 3: Navigate to the target URL with restored auth
    await page.goto(url, { waitUntil: 'networkidle', timeout: 30000 }).catch(() => {})
    const finalUrl = page.url()

    if (/\/auth\/login|\/login(?!\/)/i.test(finalUrl)) {
      console.warn(`[A47] Redirected to login — session expired, please re-login`)
      return null
    }

    // Wait for SPA state to fully hydrate
    await page
      .waitForFunction(
        () =>
          !!(window as any).__NEXT_DATA__ ||
          !!(window as any).__NUXT__ ||
          !!(window as any).__INITIAL_STATE__ ||
          document.readyState === 'complete',
        { timeout: 10000, polling: 300 }
      )
      .catch(() => {})

    let html = ''
    for (let i = 0; i < 3; i++) {
      try {
        html = await page.content()
        break
      } catch (e: any) {
        if (e.message?.includes('navigating')) await page.waitForTimeout(1000)
        else throw e
      }
    }
    return html
  } catch (err) {
    console.error(`[A47] Page fetch error:`, err)
    return null
  } finally {
    await browser?.close().catch(() => {})
  }
}

