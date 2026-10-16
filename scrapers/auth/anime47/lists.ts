import { loadAuthSession, getProviderCookieHeader } from '../../../storage'
import { getProviderBaseUrl } from '../../domain-resolver'
import type {
  Anime47ListStatus,
  UserDataResult,
  UserDataItem,
  NotificationItem
} from '../auth-types'
import { buildA47Headers, getA47ApiBase, mapA47Item, getAnime47UserId } from './client'

/**
 * Fetch user anime list by status from Anime47 REST API.
 */
export async function fetchAnime47List(
  status: Anime47ListStatus,
  page = 1
): Promise<UserDataResult> {
  const session = loadAuthSession('anime47')
  if (!session) {
    return { success: false, authenticated: false, items: [], error: 'Chưa đăng nhập Anime47' }
  }

  const token = session.accessToken || null
  const cookieHeader = getProviderCookieHeader('anime47')
  if (!token && !cookieHeader) {
    return {
      success: false,
      authenticated: false,
      items: [],
      error: 'Chưa đăng nhập Anime47 (không có token hoặc cookie)'
    }
  }

  const headers = buildA47Headers(token, cookieHeader)
  const apiBase = getA47ApiBase()
  try {
    let url: string
    if (status === 'history') {
      url = `${apiBase}/profile/history/all?status=history&page=${page}&lang=vi`
    } else {
      const userId = await getAnime47UserId(headers)
      if (!userId) {
        return {
          success: false,
          authenticated: true,
          items: [],
          error: 'Không lấy được User ID'
        }
      }
      url = `${apiBase}/profile/${userId}/list?status=${status}&page=${page}&lang=vi`
    }

    console.log(`[A47] Fetching: ${url}`)
    const res = await fetch(url, { headers })
    console.log(`[A47] → ${res.status}`)
    if (!res.ok) {
      if (res.status === 401 || res.status === 403) {
        return {
          success: false,
          authenticated: false,
          items: [],
          error: 'Session hết hạn, vui lòng đăng nhập lại'
        }
      }
      return { success: false, authenticated: true, items: [], error: `HTTP ${res.status}` }
    }

    const data = (await res.json()) as any
    const rawItems: any[] = Array.isArray(data)
      ? data
      : Array.isArray(data?.data)
        ? data.data
        : Array.isArray(data?.results)
          ? data.results
          : Array.isArray(data?.items)
            ? data.items
            : []

    const items = rawItems.map(mapA47Item).filter((x): x is UserDataItem => x !== null)
    const totalPages = data?.meta?.last_page || data?.last_page || data?.totalPages || 1
    const currentPage = data?.meta?.current_page || data?.current_page || page

    return { success: true, authenticated: true, items, totalPages, currentPage }
  } catch (error) {
    return { success: false, authenticated: true, items: [], error: String(error) }
  }
}

export async function fetchAllAnime47List(status: Anime47ListStatus): Promise<UserDataResult> {
  const allItems: UserDataItem[] = []
  const first = await fetchAnime47List(status, 1)
  if (!first.success) return first
  allItems.push(...first.items)
  const totalPages = first.totalPages || 1
  for (let p = 2; p <= totalPages; p++) {
    const res = await fetchAnime47List(status, p)
    if (!res.success || res.items.length === 0) break
    for (const item of res.items) {
      if (!allItems.some(x => x.animeId === item.animeId)) allItems.push(item)
    }
    await new Promise(r => setTimeout(r, 200))
  }
  return {
    success: true,
    authenticated: true,
    items: allItems,
    totalPages,
    currentPage: totalPages
  }
}

export async function fetchAnime47Notifications(page = 1): Promise<UserDataResult> {
  const cookieHeader = getProviderCookieHeader('anime47')
  if (!cookieHeader) {
    return { success: false, authenticated: false, items: [], error: 'Chưa đăng nhập Anime47' }
  }

  const apiBase = getA47ApiBase()
  try {
    const res = await fetch(`${apiBase}/notifications?page=${page}&lang=vi`, {
      headers: buildA47Headers(cookieHeader)
    })
    if (!res.ok) {
      return {
        success: false,
        authenticated: res.status !== 401,
        items: [],
        error: `HTTP ${res.status}`
      }
    }

    const data = (await res.json()) as any
    const rawItems: any[] = Array.isArray(data?.data)
      ? data.data
      : Array.isArray(data)
        ? data
        : []
    const notifications: NotificationItem[] = rawItems.map((item: any, idx: number) => ({
      id: String(item.id || idx),
      animeId: item.anime_id ? String(item.anime_id) : undefined,
      title: String(item.title || item.anime_title || ''),
      message: String(item.message || item.body || item.content || ''),
      url: String(item.url || item.link || getProviderBaseUrl('anime47')),
      thumbnail: item.thumbnail || item.image || undefined,
      timeAgo: String(item.time_ago || item.created_at || ''),
      isRead: Boolean(item.is_read || item.read)
    }))

    const totalPages = data?.meta?.last_page || data?.last_page || 1
    return {
      success: true,
      authenticated: true,
      items: [],
      notifications,
      totalPages,
      currentPage: page
    }
  } catch (error) {
    return { success: false, authenticated: true, items: [], error: String(error) }
  }
}

export async function fetchAnime47Profile(): Promise<{
  username?: string
  userId?: string | number
  stats?: Record<string, number>
} | null> {
  const session = loadAuthSession('anime47')
  if (!session) return null
  const token = session.accessToken || null
  const cookieHeader = getProviderCookieHeader('anime47')
  if (!token && !cookieHeader) return null

  const headers = buildA47Headers(token, cookieHeader)
  const apiBase = getA47ApiBase()
  try {
    const userId = await getAnime47UserId(headers)
    if (!userId) return null
    const res = await fetch(`${apiBase}/profile/${userId}`, { headers })
    if (!res.ok) return null
    const data = (await res.json()) as any
    return {
      username: data?.username || data?.name,
      userId: data?.id,
      stats: {
        total: data?.total_anime || 0,
        completed: data?.total_completed || 0,
        watching: data?.total_watching || 0,
        planToWatch: data?.total_plan_to_watch || 0
      }
    }
  } catch {
    return null
  }
}

