import type {
  AnimeDetail,
  AnimeSearchResult,
  DailySchedule,
  Episode,
  HistoryItem,
  ProviderItem,
  StreamInfo,
  VideoServer,
  AuthStatus,
  UserListResponse,
  HistoryResponse,
} from '../types/anime'

export const API_BASE = '/api'

export async function fetchProviders(): Promise<ProviderItem[]> {
  const res = await fetch(`${API_BASE}/providers`)
  if (!res.ok) throw new Error('Không thể tải danh sách provider')
  const json = await res.json()
  return json.providers || []
}

export async function fetchHome(provider = 'animevietsub'): Promise<{
  billboard: AnimeSearchResult | null
  trending: AnimeSearchResult[]
  latest: AnimeSearchResult[]
  upcoming?: AnimeSearchResult[]
  continueWatching: HistoryItem[]
}> {
  const res = await fetch(`${API_BASE}/home?provider=${encodeURIComponent(provider)}`)
  if (!res.ok) throw new Error('Không thể tải dữ liệu trang chủ')
  return res.json()
}

export async function searchAnime(query: string, provider = 'animevietsub'): Promise<AnimeSearchResult[]> {
  const res = await fetch(`${API_BASE}/search?q=${encodeURIComponent(query)}&provider=${encodeURIComponent(provider)}`)
  if (!res.ok) throw new Error('Lỗi tìm kiếm')
  const json = await res.json()
  return json.results || []
}

export async function fetchAnimeDetail(
  id: string,
  provider = 'animevietsub'
): Promise<{ detail: AnimeDetail; episodes: Episode[] }> {
  const res = await fetch(`${API_BASE}/detail?id=${encodeURIComponent(id)}&provider=${encodeURIComponent(provider)}`)
  if (!res.ok) throw new Error('Không thể tải chi tiết anime')
  return res.json()
}

export async function fetchEpisodeServers(
  episodeId: string,
  provider = 'animevietsub'
): Promise<VideoServer[]> {
  const res = await fetch(
    `${API_BASE}/servers?episodeId=${encodeURIComponent(episodeId)}&provider=${encodeURIComponent(provider)}`
  )
  if (!res.ok) throw new Error('Không thể tải danh sách server phát')
  const json = await res.json()
  return json.servers || []
}

export async function fetchStream(
  server: VideoServer,
  provider = 'animevietsub',
  context?: { animeTitle?: string; episodeTitle?: string }
): Promise<StreamInfo | null> {
  const params = new URLSearchParams({
    provider,
    serverUrl: server.embedUrl,
    serverName: server.name,
    serverType: server.type || 'hls',
    serverQuality: server.quality || '1080p',
  })
  if (context?.animeTitle) params.append('animeTitle', context.animeTitle)
  if (context?.episodeTitle) params.append('episodeTitle', context.episodeTitle)
  const res = await fetch(`${API_BASE}/stream?${params.toString()}`)
  if (!res.ok) throw new Error('Không thể lấy luồng phát video')
  const json = await res.json()
  return json.stream || null
}

/**
 * Tell the backend to update Discord Rich Presence. Fire-and-forget:
 * presence is cosmetic and must never surface errors in the UI.
 */
export async function updatePresence(entry: {
  mode: 'browsing' | 'clear'
  details?: string
  provider?: string
  feature?: string
  animeTitle?: string
}): Promise<void> {
  try {
    await fetch(`${API_BASE}/presence`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(entry),
    })
  } catch {
    // ignore
  }
}

export async function saveWatchProgress(entry: {
  animeId: string
  animeTitle: string
  episodeId: string
  episodeTitle: string
  provider: string
}): Promise<void> {
  try {
    await fetch(`${API_BASE}/history`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(entry),
    })
  } catch (err) {
    console.warn('Lỗi lưu lịch sử xem:', err)
  }
}

export async function fetchEnrichment(
  title: string,
  alt?: string
): Promise<{
  cover?: string
  banner?: string
  synopsis?: string
  score?: number
  genres?: string[]
  episodes?: number
  status?: string
  studios?: string[]
  year?: number
} | null> {
  try {
    const params = new URLSearchParams({ title })
    if (alt) params.append('alt', alt)
    const res = await fetch(`${API_BASE}/enrich?${params.toString()}`)
    if (!res.ok) return null
    const json = await res.json()
    return json.data || null
  } catch {
    return null
  }
}

export async function fetchCards(
  section: 'trending' | 'latest' | 'upcoming',
  page = 1,
  provider = 'animevietsub'
): Promise<{ section: string; page: number; results: AnimeSearchResult[] }> {
  const res = await fetch(
    `${API_BASE}/cards?section=${encodeURIComponent(section)}&page=${page}&provider=${encodeURIComponent(provider)}`
  )
  if (!res.ok) throw new Error('Không thể tải danh sách anime')
  return res.json()
}

export async function fetchSchedule(provider = 'animevietsub'): Promise<DailySchedule[]> {
  try {
    const res = await fetch(`${API_BASE}/schedule?provider=${encodeURIComponent(provider)}`)
    if (!res.ok) return []
    const json = await res.json()
    return json.schedule || []
  } catch {
    return []
  }
}

export async function fetchGenreAnime(
  genre: string,
  page = 1,
  provider = 'animevietsub'
): Promise<{ genre: string; page: number; results: AnimeSearchResult[] }> {
  const res = await fetch(
    `${API_BASE}/genre?genre=${encodeURIComponent(genre)}&page=${page}&provider=${encodeURIComponent(provider)}`
  )
  if (!res.ok) throw new Error('Không thể tải danh sách thể loại')
  return res.json()
}

export async function fetchAuthStatus(provider = 'animevietsub'): Promise<AuthStatus> {
  const res = await fetch(`${API_BASE}/auth/status?provider=${encodeURIComponent(provider)}`)
  if (!res.ok) throw new Error('Không thể kiểm tra trạng thái đăng nhập')
  const json = await res.json()
  return json.status
}

export async function loginInteractive(
  provider = 'animevietsub'
): Promise<{ success: boolean; status: AuthStatus }> {
  const res = await fetch(`${API_BASE}/auth/login`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ provider }),
  })
  if (!res.ok) {
    const err = await res.json().catch(() => ({}))
    throw new Error(err.message || 'Đăng nhập không thành công')
  }
  return res.json()
}

export async function saveAuthCookies(data: {
  provider?: string
  cookieString?: string
  userDisplayName?: string
}): Promise<{ success: boolean; status: AuthStatus }> {
  const res = await fetch(`${API_BASE}/auth/cookies`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(data),
  })
  if (!res.ok) {
    const err = await res.json().catch(() => ({}))
    throw new Error(err.message || 'Lưu cookie không thành công')
  }
  return res.json()
}

export async function logoutUser(provider = 'animevietsub'): Promise<void> {
  await fetch(`${API_BASE}/auth/logout`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ provider }),
  })
}

export async function fetchUserFavorites(page = 1, sort = 'default'): Promise<UserListResponse> {
  const res = await fetch(`${API_BASE}/user/favorites?page=${page}&sort=${encodeURIComponent(sort)}`)
  if (!res.ok) throw new Error('Không thể tải tủ phim')
  return res.json()
}

export async function fetchHistory(page = 1): Promise<HistoryResponse> {
  const res = await fetch(`${API_BASE}/history?page=${page}`)
  if (!res.ok) throw new Error('Không thể tải lịch sử')
  return res.json()
}
