import * as cheerio from 'cheerio'
import type { AnimeSearchResult } from '../../../base'
import { decodeHtml, absolutizeUrl } from '../../../html-utils'
import { debugWarn } from '../../../../logger'
import { lookupVietnameseTitle } from '../../../vietnamese-titles'

export function parseIdFromUrl(url: string): string {
  const cleanUrl = url.replace(/\.html$/, '').replace(/\/$/, '')
  const pathMatch = cleanUrl.match(/\/phim\/([^/]+)/)
  if (pathMatch) return pathMatch[1]
  const watchMatch = cleanUrl.match(/\/xem-phim\/([^/]+)/)
  if (watchMatch) return watchMatch[1]
  const lastSegment = cleanUrl.match(/\/([^/]+)$/)
  return lastSegment ? lastSegment[1] : url
}

export function parseImdbScore(text: string): number | undefined {
  const normalized = text.replace(',', '.')
  const imdbMatch = normalized.match(/imdb[^0-9]*(\d+(?:\.\d+)?)/i)
  if (imdbMatch?.[1]) {
    const imdb = parseFloat(imdbMatch[1])
    if (!Number.isNaN(imdb) && imdb >= 0 && imdb <= 10) {
      return imdb
    }
  }

  const scoreMatch = normalized.match(/\b(\d\.\d)\b/)
  if (scoreMatch?.[1]) {
    const score = parseFloat(scoreMatch[1])
    if (!Number.isNaN(score) && score >= 0 && score <= 10) {
      return score
    }
  }

  return undefined
}

/**
 * Multi-strategy card element selector.
 *
 * AnimeVietsub uses several different WordPress theme structures across
 * different page versions. We try each selector in priority order and
 * return the first set with content that includes /phim/ links.
 */
export function selectCardElements($: cheerio.CheerioAPI): cheerio.Cheerio<any> {
  const strategies = [
    // Toroplay / WP anime theme (most common AVS structure)
    '.TPostMv',
    'article.TPostMv',
    '.TPost.TPostMv',
    // Generic list structures
    '.MovieList li',
    '.MovieList article',
    '.movies-list li',
    '.movies-list article',
    'section.movies-list li',
    // Alternate theme structures
    '.film_list-wrap .flw-item',
    '.flw-item',
    // Broad fallbacks
    'li:has(a[href*="/phim/"])',
    'article:has(a[href*="/phim/"])',
    // Last resort: any element directly wrapping a /phim/ anchor
    'li, article, .item, .TPost',
  ]

  for (const sel of strategies) {
    try {
      const matched = $(sel)
      if (matched.length > 0) {
        const hasPhimLink = matched.toArray().some((el) =>
          $(el).find('a[href*="/phim/"]').length > 0
        )
        if (hasPhimLink) {
          return matched
        }
      }
    } catch {
      // Invalid selector for this cheerio version — skip
    }
  }

  debugWarn('[Scraper] selectCardElements: no matching strategy found, returning empty set')
  return $([])
}

export function extractCardData(
  $root: cheerio.Cheerio<any>,
  $: cheerio.CheerioAPI,
  baseUrl: string
): AnimeSearchResult | null {
  const $link = $root.find('a[href*="/phim/"]').first()
  const href = $link.attr('href') || ''
  if (!href.includes('/phim/') || href.includes('/xem-phim') || href.includes('/tap-')) return null

  const id = parseIdFromUrl(href)
  if (!id) return null

  const $img = $root.find('img').first()
  const headingTitle = $root.find('h2, h3, .Title, .name a').first().text().trim()
  const imageTitle = ($img.attr('title') || $img.attr('alt') || '').trim()
  const linkTitle = ($link.attr('title') || '').trim()
  const title = headingTitle || imageTitle || linkTitle || ''
  if (!title) return null

  const subtitleFromCard = $root
    .find('.SubTitle, .sub-title, .original-title, small, span.alt')
    .first()
    .text()
    .trim()
  const slugWithoutSuffix = id.replace(/-a\d+$/, '')
  const titleFromSlug = slugWithoutSuffix
    .split('-')
    .map((word) => word.charAt(0).toUpperCase() + word.slice(1))
    .join(' ')

  const isVietnamese = (s: string) =>
    /[àáạảãâầấậẩẫăằắặẳẵèéẹẻẽêềếệểễìíịỉĩòóọỏõôồốộổỗơờớợởỡùúụủũưừứựửữỳýỵỷỹđ]/i.test(s)
  const mappedTitle = lookupVietnameseTitle(title) || lookupVietnameseTitle(titleFromSlug)
  const titleAlt =
    subtitleFromCard && subtitleFromCard.toLowerCase() !== title.toLowerCase()
      ? isVietnamese(subtitleFromCard)
        ? (mappedTitle || undefined)
        : subtitleFromCard
      : mappedTitle || (titleFromSlug.toLowerCase() !== title.toLowerCase() ? titleFromSlug : undefined)

  const thumbnail = absolutizeUrl(baseUrl, $img.attr('data-src') || $img.attr('src') || '')
  let cover = absolutizeUrl(
    baseUrl,
    $root.find('[style*="background-image"]').first().attr('data-src') ||
      $root.find('[style*="background-image"]').first().attr('src') ||
      ''
  )
  if (!cover) {
    const styleText = $root.find('[style*="background-image"]').first().attr('style') || ''
    const styleMatch = styleText.match(/url\((['"]?)(.*?)\1\)/i)
    cover = absolutizeUrl(baseUrl, styleMatch?.[2] || '')
  }

  const rawStatus =
    $root.find('.mli-eps, .mli-quality, .quality, .Qlty, .ribbon, .episode').first().text().trim() ||
    ''
  const compactStatus = rawStatus
    .replace(/[_\s]+/g, ' ')
    .replace(/[^\p{L}\p{N}\s]/gu, '')
    .trim()
  let status: string | undefined
  if (compactStatus.length > 0 && compactStatus.length <= 16) {
    status = compactStatus
  } else {
    const fallbackMatch = $root.text().match(/(HOÀN[_\s]*TẤT|TẬP[_\s]*\d+|FULL)/i)
    if (fallbackMatch?.[1]) {
      status = fallbackMatch[1].replace(/[_\s]+/g, ' ').trim()
    }
  }

  const ratingText = $root
    .find('.anime-avg-user-rating, .Vote, [class*="rating"], [class*="imdb"]')
    .first()
    .text()
    .trim()
  const ratingMatch = ratingText.match(/(\d+\.?\d*)/)
  const rating = ratingMatch ? parseFloat(ratingMatch[1]) : undefined
  const imdbScore = parseImdbScore(ratingText)

  const tags: string[] = []
  $root.find('a[href*="/the-loai/"], .genres a, .genre a, .TAX a').each((_, tagEl) => {
    const tag = $(tagEl).text().trim()
    if (tag && tag.length <= 32 && !tags.includes(tag)) tags.push(decodeHtml(tag))
  })

  const yearMatch = $root.text().match(/(19|20)\d{2}/)
  const year = yearMatch ? parseInt(yearMatch[0], 10) : undefined

  const epText = $root.find('.mli-eps, .episode-count, [class*="episode"]').first().text()
  const epMatch = epText.match(/(\d+)/)
  const totalEpisodes = epMatch ? parseInt(epMatch[1], 10) : undefined

  return {
    id,
    source: 'animevietsub',
    title: decodeHtml(title),
    titleAlt: titleAlt ? decodeHtml(titleAlt) : undefined,
    thumbnail,
    cover: cover || thumbnail,
    rating,
    imdbScore,
    status,
    year,
    totalEpisodes,
    tags: tags.length > 0 ? tags : undefined
  }
}

export function parseHomeCards(html: string, baseUrl: string): AnimeSearchResult[] {
  const $ = cheerio.load(html)
  const results: AnimeSearchResult[] = []
  const seenIds = new Set<string>()

  selectCardElements($).each((_, el) => {
    const card = extractCardData($(el), $, baseUrl)
    if (!card || seenIds.has(card.id)) return
    seenIds.add(card.id)
    results.push(card)
  })

  return results
}
