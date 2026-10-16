import type { ProviderAuthStatus } from '../auth-types'
import {
  launchHeadfulBrowser,
  applyAdBlocking,
  applyAdBlockingToPage,
  toStoredCookie
} from '../browser-login'
import { getAuthStatus } from '../auth-session-service'
import { getProviderBaseUrl } from '../../domain-resolver'
import { saveAuthSession, type AuthSession } from '../../../storage'

/**
 * Opens a visible Chromium window for user to login to Anime47.
 * Captures cookies + userId + JWT token from network responses or localStorage after login.
 */
export async function loginAnime47Interactive(): Promise<ProviderAuthStatus> {
  const A47_BASE = getProviderBaseUrl('anime47')

  console.log(`\n[Auth] Mở trình duyệt để đăng nhập Anime47...`)
  console.log(
    '[Auth] Vui lòng đăng nhập trong cửa sổ trình duyệt. Cửa sổ sẽ tự đóng sau khi đăng nhập thành công.\n'
  )

  const browser = await launchHeadfulBrowser()
  const context = await browser.newContext({
    locale: 'vi-VN',
    timezoneId: 'Asia/Ho_Chi_Minh',
    viewport: { width: 1280, height: 720 }
  })
  // Stealth + ad blocking at context level
  await context.addInitScript(() => {
    Object.defineProperty(navigator, 'webdriver', { get: () => undefined })
  })
  await applyAdBlocking(context)

  const page = await context.newPage()
  await applyAdBlockingToPage(page)

  try {
    // Intercept auth API responses to capture JWT token before the page loads
    let capturedToken: string | null = null

    page.on('response', async response => {
      const url = response.url().toLowerCase()
      if (
        url.includes('/api/auth') ||
        url.includes('/api/login') ||
        url.includes('/login') ||
        url.includes('/token')
      ) {
        try {
          if (response.headers()['content-type']?.includes('application/json')) {
            const body = await response.json().catch(() => null)
            if (body) {
              const token =
                body.token ||
                body.access_token ||
                body.accessToken ||
                body.data?.token ||
                body.data?.access_token ||
                body.data?.accessToken ||
                body.result?.token ||
                body.result?.access_token
              if (token && String(token).length > 20) {
                capturedToken = String(token)
                console.log(`[Auth] JWT captured from network response: ${url}`)
              }
            }
          }
        } catch {}
      }
    })

    await page.goto(`${A47_BASE}/auth/login`, {
      waitUntil: 'domcontentloaded',
      timeout: 30000
    })

    // Wait for user to login — anime47 redirects away from login
    await page.waitForFunction(
      () => !location.href.includes('/auth/login') && !location.href.includes('/login'),
      { timeout: 180000, polling: 1000 }
    )

    // Give time for any async auth responses to complete
    await page.waitForTimeout(3000)

    // If network didn't capture token, try localStorage scan
    if (!capturedToken) {
      capturedToken = await page
        .evaluate(() => {
          for (const store of [localStorage, sessionStorage]) {
            for (let i = 0; i < store.length; i++) {
              const key = store.key(i)!
              const val = store.getItem(key) || ''
              if (val.startsWith('ey') && val.length > 40) return val
              if (val.startsWith('{') || val.startsWith('[')) {
                try {
                  const parsed = JSON.parse(val)
                  const t =
                    parsed?.token ||
                    parsed?.access_token ||
                    parsed?.accessToken ||
                    parsed?.data?.token ||
                    parsed?.data?.access_token
                  if (t && String(t).length > 20) return String(t)
                } catch {}
              }
            }
          }
          const win = window as any
          return win.__token || win.__accessToken || win.__auth?.token || null
        })
        .catch(() => null)

      if (capturedToken) {
        console.log(`[Auth] JWT captured from localStorage scan`)
      } else {
        console.log(`[Auth] No JWT token found. Will try cookie-based auth.`)
      }
    }

    const rawCookies = await context.cookies()
    const cookies = rawCookies.filter(c => c.value && c.name).map(toStoredCookie)
    console.log(
      `[Auth] Captured ${cookies.length} cookies, token: ${capturedToken ? 'YES' : 'NO'}`
    )

    let userDisplayName: string | undefined
    let userAvatarUrl: string | undefined
    let userId: string | number | undefined
    let lsState: Record<string, string> = {}

    try {
      const data = await page.evaluate(() => {
        let currentUserId: any = null
        let username: string | null = null
        let avatar: string | null = null

        try {
          const userJson = sessionStorage.getItem('user') || localStorage.getItem('user')
          if (userJson) {
            const u = JSON.parse(userJson)
            currentUserId = u?.id || u?.user_id || null
            username = u?.username || u?.name || u?.display_name || null
            avatar = u?.avatar || u?.avatar_url || null
          }
        } catch {}

        if (!username) {
          const nameEl = document.querySelector(
            '.header-user-name, .user-name, [class*="username"]'
          )
          username = nameEl?.textContent?.trim() || null
        }
        if (!avatar) {
          const avatarEl = document.querySelector(
            '.header-user-avatar img, .user-avatar img'
          )
          avatar = avatarEl?.getAttribute('src') || null
        }

        try {
          const state = (window as any).__INITIAL_STATE__
          if (state?.queryCache?.queries) {
            for (const q of state.queryCache.queries) {
              const d = q.state?.data
              if (d?.id && (d?.username || d?.name)) {
                currentUserId = currentUserId || d.id
                username = username || d.username || d.name
                avatar = avatar || d.avatar
                break
              }
            }
          }
        } catch {}

        let accessToken: string | null = null
        const tokenKeys = ['access_token', 'token', 'auth_token', 'authToken', 'jwt', 'bearer']
        for (const key of tokenKeys) {
          const val = localStorage.getItem(key) || sessionStorage.getItem(key)
          if (val && val.length > 20) {
            accessToken = val
            break
          }
        }
        if (!accessToken) {
          try {
            const userJson = localStorage.getItem('user') || sessionStorage.getItem('user')
            if (userJson) {
              const parsed = JSON.parse(userJson)
              accessToken =
                parsed?.token || parsed?.access_token || parsed?.accessToken || null
            }
          } catch {}
        }

        const localStorageState: Record<string, string> = {}
        for (const store of [localStorage, sessionStorage]) {
          for (let i = 0; i < store.length; i++) {
            const key = store.key(i)!
            const val = store.getItem(key)
            if (val !== null) localStorageState[key] = val
          }
        }

        return { userId: currentUserId, username, avatar, accessToken, localStorageState }
      })

      if (data.username && data.username.length < 50) userDisplayName = data.username
      if (data.avatar) {
        userAvatarUrl = data.avatar.startsWith('/')
          ? `${A47_BASE}${data.avatar}`
          : data.avatar
      }
      if (data.userId) userId = data.userId
      if (!capturedToken && (data as any).accessToken) {
        capturedToken = (data as any).accessToken
      }
      lsState = (data as any).localStorageState || {}
    } catch {}

    const session: AuthSession = {
      provider: 'anime47',
      cookies,
      capturedAt: new Date().toISOString(),
      source: 'interactive-login',
      authConfirmed: true,
      userDisplayName,
      userAvatarUrl: userAvatarUrl
        ? userAvatarUrl.startsWith('/')
          ? `${A47_BASE}${userAvatarUrl}`
          : userAvatarUrl
        : undefined,
      userId,
      accessToken: capturedToken ?? undefined,
      localStorageState: Object.keys(lsState).length > 0 ? lsState : undefined
    }
    saveAuthSession('anime47', session)

    if (capturedToken) {
      console.log(`[Auth] Anime47: Đăng nhập thành công với JWT token!`)
    } else {
      console.log(`[Auth] Anime47: Đăng nhập thành công (${cookies.length} cookies, không có JWT)`)
    }
    if (userDisplayName) console.log(`[Auth] Logged in as: ${userDisplayName}`)
    if (userId) console.log(`[Auth] User ID: ${userId}`)
    return getAuthStatus('anime47')
  } finally {
    await page.close().catch(() => {})
    await context.close().catch(() => {})
    await browser.close().catch(() => {})
    await new Promise(r => setTimeout(r, 500))
  }
}

