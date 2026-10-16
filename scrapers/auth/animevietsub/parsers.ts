import * as cheerio from 'cheerio'
import type { UserDataItem } from '../auth-types'
import { getProviderBaseUrl } from '../../domain-resolver'

export function toAbsoluteAvsUrl(raw: string): string {
  if (!raw) return ''
  if (/^https?:\/\//i.test(raw)) return raw
  if (raw.startsWith('//')) return `https:${raw}`
  const base = getProviderBaseUrl('animevietsub')
  if (raw.startsWith('/')) return `${base}${raw}`
  return `${base}/${raw}`
}

/** Extract anime slug ID from a /phim/SLUG/ href */
export function extractAvsAnimeId(href: string): string | null {
  const m = href.match(/\/phim\/([^/?#]+)/)
  if (!m) return null
  return m[1].replace(/\/$/, '') || null
}

export function parseAvsPagination(html: string): { currentPage: number; totalPages: number } {
  let currentPage = 1
  let totalPages = 1
  const curMatch = html.match(/<span[^>]*class="[^"]*current[^"]*"[^>]*>(\d+)/i)
  if (curMatch) currentPage = parseInt(curMatch[1], 10)
  const trangLinks = html.match(/trang-(\d+)\.html/gi) || []
  for (const l of trangLinks) {
    const n = parseInt(l.match(/trang-(\d+)/i)?.[1] || '0', 10)
    if (n > totalPages) totalPages = n
  }
  return { currentPage, totalPages }
}

/**
 * Parse AnimeVietsub anime list from HTML using Cheerio.
 * Handles both standard listing cards (TPostMv) and history cards
 * which include episode number in the "Xem tiếp Tập XX" button.
 */
export function parseAvsAnimeList(html: string): UserDataItem[] {
  const $ = cheerio.load(html)
  const items: UserDataItem[] = []
  const seen = new Set<string>()

  // ── Strategy 1: Standard grid cards (TPostMv) ─────────────────────────────
  $('li.TPostMv, article.TPostMv, .TPost.TPostMv').each((_, el) => {
    const $el = $(el)
    const $link = $el.find('a[href*="/phim/"]').first()
    const href = $link.attr('href') || ''
    if (!href.includes('/phim/')) return

    const animeId = extractAvsAnimeId(href)
    if (!animeId || seen.has(animeId)) return
    seen.add(animeId)

    const url = toAbsoluteAvsUrl(href)
    const title =
      $el.find('h2.Title, h2, h3').first().text().trim() ||
      $link.attr('title') ||
      $el.find('img').first().attr('alt') ||
      animeId.replace(/-a\d+$/, '').replace(/-/g, ' ')
    const thumbnail =
      toAbsoluteAvsUrl(
        $el.find('img').first().attr('data-src') || $el.find('img').first().attr('src') || ''
      ) || undefined

    // Episode badge (e.g. "Tập 01", "Tập Full")
    const badge = $el.find('.mli-eps, .mli-quality, .ribbon, .episode').first().text().trim()
    const epMatch = badge.match(/(\d+)/)
    const episodeNumber = epMatch ? parseInt(epMatch[1], 10) : undefined

    items.push({ animeId, title, thumbnail, url, episodeNumber, status: badge || undefined })
  })

  if (items.length > 0) return items

  // ── Strategy 2: History cards ──────────────────────────────────────────────
  const processedHrefs = new Set<string>()
  $('a[href*="/phim/"]').each((_, el) => {
    const href = $(el).attr('href') || ''
    if (href.includes('/tap-') || href.includes('/xem-phim') || href.includes('#')) return
    if (processedHrefs.has(href)) return
    processedHrefs.add(href)

    const animeId = extractAvsAnimeId(href)
    if (!animeId || seen.has(animeId)) return
    seen.add(animeId)

    const $card = $(el)
      .closest('li, article, .item, div[class*="item"], div[class*="card"]')
      .first()
    const $root = $card.length ? $card : $(el)

    const url = toAbsoluteAvsUrl(href)
    const title =
      $root.find('h2, h3, .Title, .title, .name').first().text().trim() ||
      $(el).attr('title') ||
      $root.find('img').first().attr('alt') ||
      animeId.replace(/-a\d+$/, '').replace(/-/g, ' ')
    const thumbnail =
      toAbsoluteAvsUrl(
        $root.find('img').first().attr('data-src') || $root.find('img').first().attr('src') || ''
      ) || undefined

    const continueText = $root.find('a[href*="/tap-"], button, .btn').text()
    const epMatch = continueText.match(/[Tt]ập\s*(\d+|Full)/)
    let episodeNumber: number | undefined
    if (epMatch && epMatch[1] !== 'Full') {
      episodeNumber = parseInt(epMatch[1], 10)
    }

    const badge = $root.find('.mli-eps, .mli-quality, .ribbon, .episode').first().text().trim()
    const status = badge || (epMatch ? `Tập ${epMatch[1]}` : undefined)

    const continueHref = $root.find('a[href*="/tap-"]').first().attr('href')
    const episodeUrl = continueHref ? toAbsoluteAvsUrl(continueHref) : url

    if (title) {
      items.push({ animeId, title, thumbnail, url: episodeUrl, episodeNumber, status })
    }
  })

  return items
}

