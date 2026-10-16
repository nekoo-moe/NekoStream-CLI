import * as cheerio from 'cheerio'
import type { AnimeSearchResult, Episode } from '../../../base'
import { decodeHtml, absolutizeUrl } from '../../../html-utils'

export interface InitialState {
  queryCache?: {
    queries?: Array<{
      state?: {
        data?: any
      }
    }>
  }
}

export function extractInitialState(html: string): InitialState | null {
  const marker = 'window.__INITIAL_STATE__='
  const start = html.indexOf(marker)
  if (start < 0) return null
  let i = start + marker.length
  while (i < html.length && html[i] !== '{') i++
  if (i >= html.length) return null

  let depth = 0
  let inString = false
  let escape = false
  for (let j = i; j < html.length; j++) {
    const ch = html[j]
    if (inString) {
      if (escape) escape = false
      else if (ch === '\\') escape = true
      else if (ch === '"') inString = false
      continue
    }
    if (ch === '"') {
      inString = true
      continue
    }
    if (ch === '{') depth++
    if (ch === '}') {
      depth--
      if (depth === 0) {
        try {
          return JSON.parse(html.slice(i, j + 1)) as InitialState
        } catch {
          return null
        }
      }
    }
  }
  return null
}

export function parseIdFromUrl(url: string): string {
  const cleanUrl = url.replace(/\.html$/, '').replace(/\/$/, '')
  const pathMatch = cleanUrl.match(/\/phim\/([^/]+)/)
  if (pathMatch) return pathMatch[1]
  const watchMatch = cleanUrl.match(/\/xem-phim\/([^/]+)/)
  if (watchMatch) return watchMatch[1]
  const lastSegment = cleanUrl.match(/\/([^/]+)$/)
  return lastSegment ? lastSegment[1] : url
}

export function normalizeAnimeIdFromLink(link: string, baseUrl: string): string {
  const normalized = absolutizeUrl(baseUrl, link)
  const match = normalized.match(/\/phim\/([^/]+)\/m(\d+)\.html/i)
  if (match?.[1] && match[2]) return `${match[1]}-m${match[2]}`
  const fallback = normalized.match(/\/phim\/([^/?#]+)/i)?.[1]
  return fallback?.replace(/\.html$/i, '') || parseIdFromUrl(normalized)
}

export function extractListsFromState(state: InitialState | null): any[][] {
  const lists: any[][] = []
  const queries = state?.queryCache?.queries || []
  for (const query of queries) {
    const data = query.state?.data
    if (Array.isArray(data) && data.length > 0) {
      lists.push(data)
      continue
    }
    const first = data?.data
    if (Array.isArray(first) && first.length > 0) {
      lists.push(first)
    }
  }
  return lists
}

export function mapStateAnime(item: any, baseUrl: string): AnimeSearchResult | null {
  if (!item || typeof item !== 'object') return null
  const link = String(item.link || item.canonical_url || item.url || '')
  const id = normalizeAnimeIdFromLink(link, baseUrl)
  const title = String(item.title || item.name || '').trim()
  if (!id || !title) return null

  const rawPoster = String(item.poster || item.thumbnail || item.image || item.images?.poster || '')
  const rawCover = String(item.cover || '')
  const cover = rawCover.includes('via.placeholder.com') ? rawPoster : rawCover || rawPoster
  const titles = Array.isArray(item.titles)
    ? item.titles.map((v: any) => String(v?.title || '')).filter(Boolean)
    : []

  return {
    id,
    source: 'anime47',
    title: decodeHtml(title),
    titleAlt: titles.find((t: string) => t && t !== title),
    thumbnail: absolutizeUrl(baseUrl, rawPoster || cover),
    cover: absolutizeUrl(baseUrl, cover || rawPoster),
    status: String(item.status || item.badgeRating || '').trim() || undefined,
    rating: Number(item.score || item.rating || 0) || undefined,
    year: Number(item.year || 0) || undefined,
    totalEpisodes: Number(item.episodes?.total || item.current_episode?.number || 0) || undefined
  }
}

export function parseAnimeCardsFromHtml(html: string, baseUrl: string): AnimeSearchResult[] {
  const $ = cheerio.load(html)
  const list: AnimeSearchResult[] = []
  const seen = new Set<string>()

  $('a[href*="/phim/"]').each((_, el) => {
    const $a = $(el)
    const href = $a.attr('href') || ''
    if (!/\/phim\/.+\/m\d+\.html/i.test(href)) return
    const id = normalizeAnimeIdFromLink(href, baseUrl)
    if (!id || seen.has(id)) return

    const $root = $a.closest('article, li, .item, .card, .swiper-slide, div')
    const $img = $a.find('img').first().length ? $a.find('img').first() : $root.find('img').first()

    // Clean up text by cloning and removing noisy Quasar elements (icons, badges, ranks)
    const $cleanA = $a.clone()
    $cleanA.find('i, .q-icon, .q-badge, .status, .episode, img, .text-caption').remove()
    let cleanText = $cleanA.text().replace(/\s+/g, ' ').trim()
    // Remove leading digits (often used for ranking in trending lists like "01One Piece")
    cleanText = cleanText.replace(/^\d{1,2}(?=[A-Z])/i, '')

    const title =
      $a.find('.anime-title').first().text().trim() ||
      $a.attr('title')?.trim() ||
      $root.find('h1, h2, h3, .title, .name, .text-subtitle1, .text-subtitle2').first().text().trim() ||
      $img.attr('alt')?.trim() ||
      cleanText

    if (!title || title.length < 2) return

    seen.add(id)
    list.push({
      id,
      source: 'anime47',
      title: decodeHtml(title),
      thumbnail: absolutizeUrl(baseUrl, $img.attr('data-src') || $img.attr('src') || ''),
      cover: absolutizeUrl(baseUrl, $img.attr('data-src') || $img.attr('src') || ''),
      status: $root.find('.status, .badge, .episode, .ep').first().text().trim() || undefined
    })
  })

  return list
}

export function parseEpisodeLinksFromHtml(
  html: string,
  animeId: string,
  baseUrl: string
): Episode[] {
  const $ = cheerio.load(html)
  const episodes: Episode[] = []

  const selectors = [
    'a[href*="/xem/"][href*="/ep-"]',
    'a[href*="/xem/"][href*="/tap-"]',
    '.episodes-list a',
    '.server-episodes a',
    'a.q-btn[href*="/xem/"]'
  ].join(', ')

  $(selectors).each((_, el) => {
    const rawText = $(el).text().trim()
    if (/xem ngay/i.test(rawText) || /play_arrow/i.test(rawText) || rawText === '') return

    const href = absolutizeUrl(baseUrl, $(el).attr('href') || '')
    let number = Number(href.match(/\/(?:ep|tap)-(\d+)/i)?.[1] || rawText.match(/(\d+)/)?.[1] || 0)
    if (!number || isNaN(number)) {
      number = episodes.length > 0 ? Math.max(...episodes.map((e) => e.number)) + 1 : 1
    }

    episodes.push({
      id: href,
      animeId,
      number,
      title: rawText || `Tập ${number}`,
      source: 'anime47',
      href
    } as Episode & { href?: string })
  })

  // If still no episodes, try to find them by looking at ALL links that might be episodes
  if (episodes.length === 0) {
    $('a').each((_, el) => {
      const href = $(el).attr('href') || ''
      if (href.includes('/xem/') && (href.match(/\/(?:ep|tap)-\d+/i) || href.match(/-\d+$/))) {
        const rawText = $(el).text().trim()
        if (/xem ngay/i.test(rawText) || /play_arrow/i.test(rawText) || rawText === '') return

        let number = Number(href.match(/\/(?:ep|tap)-(\d+)/i)?.[1] || rawText.match(/(\d+)/)?.[1] || 0)
        if (!number || isNaN(number)) {
          number = episodes.length > 0 ? Math.max(...episodes.map((e) => e.number)) + 1 : 1
        }
        const absLink = absolutizeUrl(baseUrl, href)
        episodes.push({
          id: absLink,
          animeId,
          number,
          title: rawText || `Tập ${number}`,
          source: 'anime47',
          href: absLink
        } as Episode & { href?: string })
      }
    })
  }

  return episodes
}
