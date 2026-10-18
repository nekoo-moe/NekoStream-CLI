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
import { parseUserProfile } from './parsers'

/**
 * Opens a visible Chromium window for user to login to AnimeVietsub.
 * Detects login success by URL change, then captures and saves cookies.
 */
export async function loginAnimeVietsubInteractive(): Promise<ProviderAuthStatus> {
  const AVS_BASE = getProviderBaseUrl('animevietsub')
  const AVS_LOGIN_URL = `${AVS_BASE}/account/login/`

  console.log(`\n[Auth] Opening browser for AnimeVietsub login...`)
  console.log(`[Auth] URL: ${AVS_LOGIN_URL}`)
  console.log(
    '[Auth] Vui lòng đăng nhập trong cửa sổ trình duyệt. Cửa sổ sẽ tự đóng sau khi đăng nhập thành công.\n'
  )

  const browser = await launchHeadfulBrowser()
  const context = await browser.newContext({
    locale: 'vi-VN',
    timezoneId: 'Asia/Ho_Chi_Minh',
    viewport: { width: 1280, height: 720 }
  })

  // Stealth + ad blocking at context level (before any page is created)
  await context.addInitScript(() => {
    Object.defineProperty(navigator, 'webdriver', { get: () => undefined })
    ;(globalThis as any).chrome = { runtime: {} }
  })
  await applyAdBlocking(context)

  const page = await context.newPage()
  await applyAdBlockingToPage(page)

  try {
    await page.goto(AVS_LOGIN_URL, { waitUntil: 'domcontentloaded', timeout: 30000 })

    // Wait for successful login (redirect away from login page)
    await page.waitForFunction(
      () => !location.href.includes('/login') && !location.href.includes('/dang-nhap'),
      { timeout: 180000, polling: 1000 }
    )

    // Extra settle time for cookies to be written
    await page.waitForTimeout(2000)

    // Capture cookies from all origins the browser visited
    const rawCookies = await context.cookies()
    const cookies = rawCookies.filter(c => c.value && c.name).map(toStoredCookie)

    // Try to navigate to /account/info/?tab=hoso to scrape exact username and profile
    let userDisplayName: string | undefined
    let username: string | undefined
    let userAvatarUrl: string | undefined
    try {
      await page.goto(`${AVS_BASE}/account/info/?tab=hoso`, {
        waitUntil: 'domcontentloaded',
        timeout: 15000
      }).catch(() => {})
      await page.waitForTimeout(1000)

      const profileHtml = await page.content()
      const profile = parseUserProfile(profileHtml, AVS_BASE)
      if (profile.userDisplayName) userDisplayName = profile.userDisplayName
      if (profile.username) username = profile.username
      if (profile.userAvatarUrl) userAvatarUrl = profile.userAvatarUrl
    } catch {
      /* non-fatal */
    }

    // Fallback if navigating to info failed
    if (!userDisplayName) {
      try {
        const identity = await page.evaluate(() => {
          const usernameEl = document.querySelector(
            '.UserInfo, .user-name, .username, [data-username], .LoggedUser, .btn-user, .user-info span, a[href*="thong-tin-tai-khoan"]'
          )
          const avatarEl = document.querySelector(
            '.UserAvatar img, .user-avatar img, .header-user-avatar img'
          )
          let usernameText =
            usernameEl?.textContent?.trim() || usernameEl?.getAttribute('data-username') || null
          if (usernameText && usernameText.includes('Tài khoản')) {
            usernameText = usernameText.replace('Tài khoản', '').trim()
          }
          return {
            username: usernameText,
            avatar: avatarEl?.getAttribute('src') || null
          }
        })
        if (identity.username && identity.username.length < 50) userDisplayName = identity.username
        if (identity.avatar && !userAvatarUrl) {
          userAvatarUrl = identity.avatar.startsWith('/')
            ? `${AVS_BASE}${identity.avatar}`
            : identity.avatar
        }
      } catch {
        /* non-fatal */
      }
    }

    if (!userDisplayName && username) {
      userDisplayName = username.replace(/^@/, '')
    }

    const session: AuthSession = {
      provider: 'animevietsub',
      cookies,
      capturedAt: new Date().toISOString(),
      source: 'interactive-login',
      authConfirmed: true,
      userDisplayName,
      username,
      userAvatarUrl
    }
    saveAuthSession('animevietsub', session)
    console.log(`[Auth] AnimeVietsub: Đăng nhập thành công! (${cookies.length} cookies)`)
    if (userDisplayName) console.log(`[Auth] Display Name: ${userDisplayName}`)
    if (username) console.log(`[Auth] Username: ${username}`)
    return getAuthStatus('animevietsub')
  } finally {
    await page.close().catch(() => {})
    await context.close().catch(() => {})
    await browser.close().catch(() => {})
    await new Promise(r => setTimeout(r, 500))
  }
}

