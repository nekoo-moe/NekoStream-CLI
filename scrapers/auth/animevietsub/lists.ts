import { loadAuthSession, type StoredCookie } from '../../../storage'
import { getProviderBaseUrl, getAlternateBaseUrls } from '../../domain-resolver'
import type { UserDataResult, UserDataItem } from '../auth-types'
import { parseAvsAnimeList, parseAvsPagination } from './parsers'

/**
 * Fetch an AnimeVietsub page using Playwright headless with injected cookies.
 * Required because animevietsub returns 403 to plain Node.js fetch().
 */
export async function fetchAvsPage(
  url: string,
  cookies: StoredCookie[]
): Promise<{ html: string; finalUrl: string } | null> {
  const { chromium } = await import('playwright')
  let browser: import('playwright').Browser | null = null
  try {
    browser = await chromium.launch({ headless: true, args: ['--no-sandbox'] })
    const context = await browser.newContext({
      locale: 'vi-VN',
      userAgent:
        'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36'
    })

    // Inject all saved cookies
    const pwCookies = cookies
      .filter(c => c.name && c.value)
      .map(c => ({
        name: c.name,
        value: c.value,
        domain: c.domain || '.animevietsub.site',
        path: c.path || '/',
        secure: c.secure,
        httpOnly: c.httpOnly,
        sameSite: (c.sameSite || 'Lax') as 'Strict' | 'Lax' | 'None',
        expires: c.expirationDate ?? -1
      }))

    await context.addCookies(pwCookies)

    const page = await context.newPage()
    // Block images/media to speed up (we only need HTML)
    await context.route('**/*.{png,jpg,jpeg,gif,webp,svg,ico,woff,woff2,ttf,mp4,webm,mp3}', r =>
      r.abort()
    )

    await page.goto(url, { waitUntil: 'domcontentloaded', timeout: 30000 })
    const finalUrl = page.url()

    if (/dang-nhap|\/login/i.test(finalUrl)) {
      console.warn('[AVS] Redirected to login — cookie invalid/expired. Please re-login.')
      return null
    }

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
    return { html, finalUrl }
  } catch (err) {
    console.error(`[AVS] Page fetch error for ${url}:`, err)
    return null
  } finally {
    await browser?.close().catch(() => {})
  }
}

export async function fetchAnimeVietsubList(
  listType: 'favorites' | 'history' | 'following',
  page = 1,
  sort = 'default'
): Promise<UserDataResult> {
  const session = loadAuthSession('animevietsub')
  if (!session) {
    return {
      success: false,
      authenticated: false,
      items: [],
      error: 'Chưa đăng nhập AnimeVietsub'
    }
  }

  const base = getProviderBaseUrl('animevietsub')
  const bases = [base, ...getAlternateBaseUrls('animevietsub')]

  const pathMap: Record<string, string[]> = {
    favorites: ['/tu-phim/'],
    history: ['/lich-su/'],
    following: ['/theo-doi/']
  }
  const paths = pathMap[listType] || []
  const sortQuery = listType === 'favorites' && sort === 'added' ? '?sort=added' : ''

  for (const b of bases) {
    for (const listPath of paths) {
      const url =
        page > 1
          ? `${b}${listPath.replace(/\/$/, '')}/trang-${page}.html${sortQuery}`
          : `${b}${listPath}${sortQuery}`
      const result = await fetchAvsPage(url, session.cookies)
      if (!result) continue
      const items = parseAvsAnimeList(result.html)
      const pagination = parseAvsPagination(result.html)
      if (items.length > 0 || page === 1) {
        return {
          success: true,
          authenticated: true,
          items,
          totalPages: pagination.totalPages,
          currentPage: pagination.currentPage,
          headerTitle: pagination.headerTitle,
          totalCount: pagination.totalCount
        }
      }
    }
  }
  return {
    success: false,
    authenticated: true,
    items: [],
    error: `Không tìm thấy trang ${listType}`
  }
}

export async function fetchAllAnimeVietsubList(
  listType: 'favorites' | 'history' | 'following'
): Promise<UserDataResult> {
  const allItems: UserDataItem[] = []
  const first = await fetchAnimeVietsubList(listType, 1)
  if (!first.success) return first
  allItems.push(...first.items)
  const totalPages = first.totalPages || 1
  for (let p = 2; p <= totalPages; p++) {
    const res = await fetchAnimeVietsubList(listType, p)
    if (!res.success || res.items.length === 0) break
    for (const item of res.items) {
      if (!allItems.some(x => x.animeId === item.animeId)) allItems.push(item)
    }
    await new Promise(r => setTimeout(r, 300))
  }
  return {
    success: true,
    authenticated: true,
    items: allItems,
    totalPages,
    currentPage: totalPages
  }
}

export async function fetchAnimeVietsubNotifications(page = 1): Promise<UserDataResult> {
  const session = loadAuthSession('animevietsub')
  if (!session) {
    return {
      success: false,
      authenticated: false,
      items: [],
      error: 'Chưa đăng nhập AnimeVietsub'
    }
  }

  const base = getProviderBaseUrl('animevietsub')
  const bases = [base, ...getAlternateBaseUrls('animevietsub')]

  for (const b of bases) {
    const url =
      page > 1
        ? `${b}/account/info/?tab=thongbao&page=${page}`
        : `${b}/account/info/?tab=thongbao`
    const result = await fetchAvsPage(url, session.cookies)
    if (!result) continue
    const items = parseAvsAnimeList(result.html)
    const pagination = parseAvsPagination(result.html)
    return {
      success: true,
      authenticated: true,
      items,
      totalPages: pagination.totalPages,
      currentPage: pagination.currentPage
    }
  }
  return {
    success: false,
    authenticated: true,
    items: [],
    notifications: [],
    error: 'Không tìm thấy trang thông báo'
  }
}

