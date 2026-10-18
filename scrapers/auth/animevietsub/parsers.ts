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

export function parseAvsPagination(html: string): {
  currentPage: number
  totalPages: number
  headerTitle?: string
  totalCount?: number
} {
  let currentPage = 1
  let totalPages = 1
  const curMatch = html.match(/<span[^>]*class="[^"]*current[^"]*"[^>]*>(\d+)/i)
  if (curMatch) currentPage = parseInt(curMatch[1], 10)
  const trangLinks = html.match(/trang-(\d+)\.html/gi) || []
  for (const l of trangLinks) {
    const n = parseInt(l.match(/trang-(\d+)/i)?.[1] || '0', 10)
    if (n > totalPages) totalPages = n
  }

  const $ = cheerio.load(html)
  const headingText =
    $('.cat-heading, .heading, h1, h2.heading, .heading-line').first().text().trim() || undefined
  let totalCount: number | undefined
  if (headingText) {
    const countMatch = headingText.match(/(?:lưu|xem|đã lưu|đã xem)\s*(\d+)/i) || headingText.match(/(\d+)\s*anime/i)
    if (countMatch) {
      totalCount = parseInt(countMatch[1], 10)
    }
  }

  return { currentPage, totalPages, headerTitle: headingText, totalCount }
}

/**
 * Parse AnimeVietsub anime list from HTML using Cheerio.
 * Handles both favorites/tủ phim cards and history cards with rich metadata:
 * - year, savedTime ("Lưu 2 tuần trước"), updatedTime ("Mới update 1 giờ trước")
 * - watchedTime ("đã xem 7 phút trước"), resumeUrl ("Xem tiếp Tập XX")
 */
export function parseAvsAnimeList(html: string): UserDataItem[] {
  const $ = cheerio.load(html)
  const items: UserDataItem[] = []
  const seen = new Set<string>()

  // Matches all card container variants across AnimeVietsub layouts
  $('article.TPost, li.TPost, .TPost.TPostMv, .TPost, li.TPostMv, article.TPostMv, .item, div.post').each((_, el) => {
    const $el = $(el)
    const $link = $el.find('a[href*="/phim/"]').first()
    const href = $link.attr('href') || ''
    if (!href.includes('/phim/')) return

    const animeId = extractAvsAnimeId(href)
    if (!animeId || seen.has(animeId)) return
    seen.add(animeId)

    const url = toAbsoluteAvsUrl(href)
    const title =
      $el.find('h2.Title, h2, h3, .Title').first().text().trim() ||
      $link.attr('title') ||
      $el.find('img').first().attr('alt') ||
      animeId.replace(/-a\d+$/, '').replace(/-/g, ' ')

    const thumbnail =
      toAbsoluteAvsUrl(
        $el.find('img').first().attr('data-src') || $el.find('img').first().attr('src') || ''
      ) || undefined

    // Episode badge (e.g. "TẬP 03", "HOÀN TẤT")
    const badge = $el.find('.mli-eps, .mli-quality, .ribbon, .episode').first().text().trim()
    const epMatch = badge.match(/(\d+)/)
    let episodeNumber = epMatch ? parseInt(epMatch[1], 10) : undefined

    // Year (e.g. "2026")
    const yearEl = $el.find('span.Year').not('.MovieFav').not('.MovieUpdate-recent').not('.AAIco-history').first()
    const yearText = yearEl.text().trim()
    const year = /^\d{4}$/.test(yearText) ? yearText : undefined

    // Saved time (e.g. "2 tuần trước" -> "Lưu 2 tuần trước")
    const favEl = $el.find('span.MovieFav, span.AAIco-bookmark, [class*="MovieFav"]').first()
    let savedTime: string | undefined
    if (favEl.length) {
      const raw = favEl.text().trim()
      if (raw) {
        savedTime = raw.toLowerCase().startsWith('lưu') ? raw : `Lưu ${raw}`
      }
    }

    // Updated time (e.g. "Mới update 1 giờ trước")
    const updateEl = $el.find('span.MovieUpdate-recent, span.AAIco-update, [class*="MovieUpdate"]').first()
    const updatedTime = updateEl.text().trim() || undefined

    // Watched time in History (e.g. "đã xem 7 phút trước")
    const historyEl = $el.find('span.AAIco-history, [class*="history"]').first()
    const watchedTime = historyEl.text().trim() || undefined

    // Resume button in History (e.g. "Xem tiếp Tập 01")
    const resumeEl = $el.find('a.hc-resume, a[href*="/tap-"], a[href*=".html"]:has(i.fa-play)').first()
    let resumeUrl: string | undefined
    let episodeTitle: string | undefined
    if (resumeEl.length) {
      const resumeHref = resumeEl.attr('href')
      if (resumeHref) resumeUrl = toAbsoluteAvsUrl(resumeHref)
      const resumeText = resumeEl.text().trim()
      const m = resumeText.match(/[Tt]ập\s*(\d+|Full)/i)
      if (m) {
        episodeTitle = `Tập ${m[1]}`
        if (m[1] !== 'Full') episodeNumber = parseInt(m[1], 10)
      }
    }

    // Delete item data-id (e.g. "6078")
    const dataId = $el.find('.movie-close-button').attr('data-id') || undefined

    items.push({
      animeId,
      title,
      thumbnail,
      url,
      episodeNumber,
      episodeTitle,
      status: badge || undefined,
      year,
      savedTime,
      updatedTime,
      watchedTime,
      resumeUrl,
      dataId
    })
  })

  return items
}

