import * as cheerio from 'cheerio'
import { BaseScraper, AnimeSearchResult, AnimeDetail, Episode, VideoServer, StreamInfo } from '../base'
import { enrichWithAniList } from '../anilist'
import { externalApi } from '../external-api'
import { getProviderCookieHeader, getProviderToken } from '../../storage'
import { fetchA47Page } from '../auth-service'
import { cleanSearchQuery, rankSearchResults } from '../search-utils'
import { getResolvedBaseUrl } from '../domain-resolver'
import { PROVIDER_DOMAIN_SPECS } from '../domain-registry'
import { decodeHtml, absolutizeUrl, isTimeoutLikeError } from '../html-utils'
import { createTimeoutController } from '../http-client'
import {
  type InitialState,
  extractInitialState,
  extractListsFromState,
  mapStateAnime,
  normalizeAnimeIdFromLink,
  parseAnimeCardsFromHtml,
  parseEpisodeLinksFromHtml
} from './anime47/parsers/cards'
import { getDetailData, parseDetailFromHtml } from './anime47/parsers/detail'
import { parseEpisodesFromApi, parseEpisodesFromHtml } from './anime47/parsers/episodes'
import { getAnime47VideoServers, extractAnime47StreamUrl } from './anime47/streams/extractors'

type Anime47HtmlOptions = {
  timeoutMs?: number
  retries?: number
  useBrowserFallback?: boolean
}

type AnimeCachePayload = {
  id: string
  source?: string
  title: string
  titleAlt?: string
  thumbnail?: string
  cover?: string
  description?: string
  genres?: string[]
  status?: string
  year?: number
  rating?: number
  episodeCount?: number
}

type EpisodeCachePayload = {
  id: string
  number: number
  title?: string
  thumbnail?: string
}

type Anime47CacheHooks = {
  cacheAnime?: (anime: AnimeCachePayload) => void
  cacheEpisodes?: (animeId: string, episodes: EpisodeCachePayload[]) => void
}

let cacheHooks: Anime47CacheHooks = {}

export function configureAnime47CacheHooks(hooks: Anime47CacheHooks): void {
  cacheHooks = {
    ...cacheHooks,
    ...hooks
  }
}


export class Anime47Provider extends BaseScraper {
  name = 'anime47'
  baseUrl = getResolvedBaseUrl('anime47')

  /**
   * Anime47 serves its site and its JSON API from different TLDs. The mapping
   * lives in the domain registry as data (`apiTld`) rather than as a regex
   * rewriting whatever TLD happens to be current.
   */
  private get apiBase() {
    const spec = PROVIDER_DOMAIN_SPECS.anime47
    const apiTld = spec.apiTld ?? spec.tlds[0]
    return `https://${spec.label}.${apiTld}/api`
  }

  private get headers() {
    const base = {
      'User-Agent': 'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36',
      Accept: 'text/html,application/xhtml+xml,application/xml;q=0.9,image/webp,*/*;q=0.8',
      'Accept-Language': 'vi-VN,vi;q=0.9,en-US;q=0.8,en;q=0.7',
      Referer: this.baseUrl + '/'
    } as Record<string, string>
    // Prefer Bearer token (JWT) over Cookie — anime47 uses JWT auth
    const token = getProviderToken('anime47')
    if (token) {
      base['Authorization'] = `Bearer ${token}`
    } else {
      const cookie = getProviderCookieHeader('anime47')
      if (cookie) base['Cookie'] = cookie
    }
    return base
  }

  private get jsonHeaders() {
    const base = {
      ...this.headers,
      Accept: 'application/json, text/plain, */*',
      Origin: this.baseUrl
    }
    return base
  }

  private parseHtml(html: string): cheerio.CheerioAPI {
    return cheerio.load(html)
  }

  private decodeHtml(text: string): string {
    return decodeHtml(text)
  }

  private isTimeoutLikeError(error: unknown): boolean {
    return isTimeoutLikeError(error)
  }

  private createTimeoutController(timeoutMs: number) {
    return createTimeoutController(timeoutMs)
  }

  /**
   * Fetch HTML for a given URL.
   * When JWT is available, uses Playwright headless (fetchA47Page) to inject
   * the token into localStorage before navigation — the only reliable way to
   * authenticate anime47 SPA HTML pages.
   * Falls back to standard fetch (Bearer header) for unauthenticated or API routes.
   */
  private async fetchHtml(url: string, options: Anime47HtmlOptions = {}): Promise<string> {
    const token = getProviderToken('anime47')
    if (token && options.useBrowserFallback !== false) {
      const html = await fetchA47Page(url)
      if (html) return html
      // If Playwright failed (e.g. redirected to login), try standard fetch as last resort
    }
    // Standard fetch fallback (for unauthenticated access or if Playwright fails)
    const timeoutMs = options.timeoutMs ?? 25000
    const retries = options.retries ?? 1
    let lastError: unknown
    for (let attempt = 0; attempt <= retries; attempt++) {
      const timeout = this.createTimeoutController(timeoutMs)
      try {
        const response = await fetch(url, {
          headers: this.headers,
          signal: timeout.signal
        })
        if (!response.ok) throw new Error(`HTTP ${response.status}: ${response.statusText}`)
        return await response.text()
      } catch (error) {
        lastError = error
        if (attempt < retries && this.isTimeoutLikeError(error)) {
          await this.sleep(500 * (attempt + 1))
          continue
        }
      } finally {
        timeout.clear()
      }
    }
    if (lastError instanceof Error) throw lastError
    throw new Error('Lỗi kết nối không xác định')
  }

  private async fetchJson<T>(url: string, options: { timeoutMs?: number; retries?: number } = {}): Promise<T> {
    const timeoutMs = options.timeoutMs ?? 25000
    const retries = options.retries ?? 1
    let lastError: unknown
    for (let attempt = 0; attempt <= retries; attempt++) {
      const timeout = this.createTimeoutController(timeoutMs)
      try {
        const response = await fetch(url, {
          headers: this.jsonHeaders,
          signal: timeout.signal
        })
        if (!response.ok) throw new Error(`HTTP ${response.status}: ${response.statusText}`)
        return await response.json() as T
      } catch (error) {
        lastError = error
        if (attempt < retries && this.isTimeoutLikeError(error)) {
          await this.sleep(500 * (attempt + 1))
          continue
        }
      } finally {
        timeout.clear()
      }
    }
    if (lastError instanceof Error) throw lastError
    throw new Error('Lỗi kết nối JSON không xác định')
  }

  private absolutizeUrl(input: string): string {
    return absolutizeUrl(this.baseUrl, input)
  }

  private extractInitialState(html: string): InitialState | null {
    return extractInitialState(html)
  }

  private normalizeAnimeIdFromLink(link: string): string {
    return normalizeAnimeIdFromLink(link, this.baseUrl)
  }

  private buildDetailUrl(animeId: string): string {
    if (animeId.startsWith('http://') || animeId.startsWith('https://')) return animeId
    if (animeId.includes('/phim/')) return this.absolutizeUrl(animeId)
    const matched = animeId.match(/^(.*)-m(\d+)$/i)
    if (matched?.[1] && matched[2]) {
      return `${this.baseUrl}/phim/${matched[1]}/m${matched[2]}.html`
    }
    return `${this.baseUrl}/phim/${animeId}`
  }

  private extractListsFromState(state: InitialState | null): any[][] {
    return extractListsFromState(state)
  }

  private mapStateAnime(item: any): AnimeSearchResult | null {
    return mapStateAnime(item, this.baseUrl)
  }

  private parseAnimeCardsFromHtml(html: string): AnimeSearchResult[] {
    return parseAnimeCardsFromHtml(html, this.baseUrl)
  }

  private getDetailData(state: InitialState | null): any | null {
    return getDetailData(state)
  }

  private parseEpisodeLinksFromHtml(html: string, animeId: string): Episode[] {
    return parseEpisodeLinksFromHtml(html, animeId, this.baseUrl)
  }

  async getHomeCards(section: 'trending' | 'latest' | 'upcoming' = 'trending', _page = 1): Promise<AnimeSearchResult[]> {
    try {
      const html = await this.fetchHtml(this.baseUrl, { retries: 2 })
      const state = this.extractInitialState(html)
      const lists = this.extractListsFromState(state)
      const seen = new Set<string>()
      const merged: AnimeSearchResult[] = []
      const addCard = (card: AnimeSearchResult | null) => {
        if (!card || !card.id || seen.has(card.id)) return
        seen.add(card.id)
        merged.push(card)
      }

      // Merge all homepage blocks instead of only the first one
      for (const list of lists) {
        for (const item of list) addCard(this.mapStateAnime(item))
      }
      for (const item of this.parseAnimeCardsFromHtml(html)) addCard(item)

      if (section === 'latest') {
        // Status badges only exist on cards sourced from __INITIAL_STATE__. The
        // site no longer ships that blob on the homepage, so every card comes
        // from HTML and carries no status — the filter would empty the section.
        // Fall back to the unfiltered list rather than showing the user nothing.
        const withStatus = merged.filter((item) => /tập|ep|episode|\d+/i.test(String(item.status || '')))
        return (withStatus.length > 0 ? withStatus : merged).slice(0, 72)
      }
      return merged.slice(0, 72)
    } catch (error) {
      console.error('[Anime47] getHomeCards error:', error)
      return []
    }
  }

  async search(query: string): Promise<AnimeSearchResult[]> {
    const q = cleanSearchQuery(query)
    if (!q) return []

    const merged: AnimeSearchResult[] = []
    const addResults = (items: AnimeSearchResult[]) => merged.push(...items)
    const hasRelevant = () => rankSearchResults(merged, q, 48).length >= 12

    // Primary path: real Anime47 API used by site frontend. Keep pages serial
    // to avoid multiplying load on provider while stopping as soon as useful.
    try {
      for (let page = 1; page <= 3; page++) {
        const apiUrl = `${this.apiBase}/search/full/?lang=vi&keyword=${encodeURIComponent(q)}&page=${page}`
        const response = await this.fetchJson<{ results?: any[]; data?: any[]; items?: any[] }>(apiUrl, {
          timeoutMs: 8000,
          retries: 0
        })
        const rows = Array.isArray(response)
          ? response
          : Array.isArray(response?.results)
            ? response.results
            : Array.isArray(response?.data)
              ? response.data
              : Array.isArray(response?.items)
                ? response.items
                : []
        if (rows.length === 0) break
        addResults(rows.map((row) => this.mapStateAnime(row)).filter((item): item is AnimeSearchResult => Boolean(item)))
        if (hasRelevant()) break
      }
    } catch (error) {
      console.warn('[Anime47] search api failed:', error)
    }

    // Secondary fallback: parse page HTML only when API has no relevant hit.
    if (rankSearchResults(merged, q, 48).length === 0) {
      const urls = [
        `${this.baseUrl}/tim-kiem/${encodeURIComponent(q)}`,
        `${this.baseUrl}/filter?keyword=${encodeURIComponent(q)}`
      ]

      for (const url of urls) {
        try {
          const html = await this.fetchHtml(url, {
            timeoutMs: 8000,
            retries: 0,
            useBrowserFallback: false
          })
          const state = this.extractInitialState(html)
          const stateResults = this.extractListsFromState(state)
            .flat()
            .map((item) => this.mapStateAnime(item))
            .filter((v): v is AnimeSearchResult => Boolean(v))
          addResults([...stateResults, ...this.parseAnimeCardsFromHtml(html)])
          if (rankSearchResults(merged, q, 48).length > 0) break
        } catch (error) {
          console.warn('[Anime47] search url failed:', url, error)
        }
      }
    }

    return rankSearchResults(merged, q, 48)
  }

  async getAnimeDetail(id: string): Promise<AnimeDetail | null> {
    try {
      const detailUrl = this.buildDetailUrl(id)
      const html = await this.fetchHtml(detailUrl, { retries: 2 })
      const detail = parseDetailFromHtml(html, id, detailUrl, this.baseUrl)

      try {
        const anilistMeta = await externalApi.getEnhancedMetadata(detail.title, detail.titleAlt)
        if (anilistMeta?.cover) detail.cover = anilistMeta.cover
        if (anilistMeta?.banner) detail.banner = anilistMeta.banner
        if ((!detail.description || String(detail.description).endsWith('...') || String(detail.description).length < 80) && anilistMeta?.synopsis) {
          detail.description = anilistMeta.synopsis
        }
        if (detail.genres.length === 0 && anilistMeta?.genres?.length) {
          detail.genres.push(...anilistMeta.genres)
        }
        if (!detail.episodeCount && anilistMeta?.episodes) detail.episodeCount = anilistMeta.episodes
      } catch { /* non-fatal */ }

      // ── AniList image enrichment ──────────────────────────────────────────
      try {
        const anilist = await enrichWithAniList(detail.title)
        if (anilist.cover) detail.cover = anilist.cover
        if (anilist.banner) detail.banner = anilist.banner
      } catch { /* non-fatal */ }

      try { cacheHooks.cacheAnime?.(detail) } catch {}
      return detail
    } catch (error) {
      console.error('[Anime47] getAnimeDetail error:', error)
      return null
    }
  }

  async getEpisodes(animeId: string): Promise<Episode[]> {
    try {
      // Extract numeric ID: "chou-kaguya-hime-m10298" → "10298" (API needs plain number)
      const mMatch = animeId.match(/-m(\d+)$/i) || animeId.match(/^m?(\d+)$/i)
      const numericId = mMatch ? mMatch[1] : animeId
      const apiUrl = `${this.apiBase}/anime/${numericId}/episodes?lang=vi`
      let data: any = null
      try {
        const response = await fetch(apiUrl, { 
          headers: this.jsonHeaders,
          signal: AbortSignal.timeout(10000)
        })
        if (response.ok || response.status === 401 || response.status === 403) {
          data = await response.json()
        }
      } catch (e) {}

      if (!data) {
        console.log('[Anime47] Native API fetch failed/blocked, falling back to Playwright...')
        try {
          const pwHtml = await this.fetchHtml(apiUrl, { retries: 0 })
          const jsonMatch = pwHtml.match(/\{[\s\S]*\}/)
          if (jsonMatch) data = JSON.parse(jsonMatch[0])
        } catch (e) {}
      }

      if (data) {
        if (data.success === false && (data.code === 'PRIVATE_MODE' || /đăng nhập/i.test(data.message))) {
          throw new Error(`Anime47 session expired or Private Mode enabled. Please re-login to Anime47 in Settings! (${data.message})`)
        }
        const episodes = parseEpisodesFromApi(data, animeId, this.baseUrl)
        if (episodes.length > 0) {
          try {
            cacheHooks.cacheEpisodes?.(animeId, episodes.map((episode) => ({
              id: episode.id,
              number: episode.number,
              title: episode.title,
              thumbnail: episode.thumbnail
            })))
          } catch {}
          return episodes
        }
        console.warn('[Anime47] Episodes API yielded no results')
      }

      // Fallback: HTML parsing
      const detailUrl = this.buildDetailUrl(animeId)
      const html = await this.fetchHtml(detailUrl, { retries: 2 })
      const detailData = getDetailData(extractInitialState(html))
      let watchUrl = detailData?.watchUrl
      if (!watchUrl) {
        const $ = this.parseHtml(html)
        watchUrl = $('a[href*="/xem/"][href*="/ep-"]').first().attr('href')
      }

      let watchHtml: string | undefined
      if (watchUrl) {
        try {
          watchHtml = await this.fetchHtml(this.absolutizeUrl(String(watchUrl)), { retries: 1 })
        } catch {}
      }

      const episodes = parseEpisodesFromHtml(html, animeId, this.baseUrl, watchHtml)
      if (episodes.length > 0) {
        try {
          cacheHooks.cacheEpisodes?.(animeId, episodes.map((episode) => ({
            id: episode.id,
            number: episode.number,
            title: episode.title,
            thumbnail: episode.thumbnail
          })))
        } catch {}
      }
      return episodes
    } catch (error) {
      console.error('[Anime47] getEpisodes error:', error)
      return []
    }
  }

  async getVideoServers(episodeId: string): Promise<VideoServer[]> {
    return getAnime47VideoServers(episodeId, this.baseUrl)
  }

  async extractStreamUrl(server: VideoServer): Promise<StreamInfo | null> {
    return extractAnime47StreamUrl(server, this.baseUrl)
  }
}
