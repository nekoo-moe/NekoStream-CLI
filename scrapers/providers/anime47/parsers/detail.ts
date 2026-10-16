import * as cheerio from 'cheerio'
import type { AnimeDetail } from '../../../base'
import { decodeHtml, absolutizeUrl } from '../../../html-utils'
import {
  type InitialState,
  extractInitialState,
  normalizeAnimeIdFromLink
} from './cards'

export function getDetailData(state: InitialState | null): any | null {
  const queries = state?.queryCache?.queries || []
  for (const query of queries) {
    const data = query.state?.data
    if (data && typeof data === 'object' && data.title && (data.canonical_url || data.link)) {
      return data
    }
  }
  return null
}

export function parseDetailFromHtml(
  html: string,
  fallbackId: string,
  detailUrl: string,
  baseUrl: string
): AnimeDetail {
  const $ = cheerio.load(html)

  // Attempt to extract from JSON-LD schema
  let schemaData: any = {}
  $('script[type="application/ld+json"]').each((_, el) => {
    try {
      const parsed = JSON.parse($(el).html() || '{}')
      if (parsed['@type'] === 'TVSeries' || parsed['@type'] === 'Movie' || parsed.name) {
        schemaData = parsed
      }
    } catch {}
  })

  // Try InitialState fallback just in case
  const stateData = getDetailData(extractInitialState(html)) || {}

  const canonicalId =
    normalizeAnimeIdFromLink(
      String(schemaData.url || stateData.canonical_url || detailUrl),
      baseUrl
    ) || fallbackId

  const title =
    schemaData.name ||
    stateData.title ||
    $('h1, .movie-title, .title').first().text().trim() ||
    fallbackId
  const titles = Array.isArray(stateData.titles)
    ? stateData.titles.map((v: any) => String(v?.title || '')).filter(Boolean)
    : []
  const genres: string[] = []
  const addGenre = (raw?: string) => {
    const genre = decodeHtml(String(raw || '').trim())
    if (genre && genre.length > 1 && !genres.includes(genre)) genres.push(genre)
  }
  if (Array.isArray(schemaData.genre)) schemaData.genre.forEach((g: any) => addGenre(String(g)))
  else if (typeof schemaData.genre === 'string') {
    schemaData.genre.split(/[,/|;]+/).forEach(addGenre)
  }
  if (Array.isArray(stateData.genres)) {
    stateData.genres.forEach((g: any) => addGenre(String(g?.name || g?.title || g || '')))
  }
  $('a[href*="/the-loai/"], a[href*="/genre/"], a[href*="/genres/"]').each((_, el) => {
    addGenre($(el).text().trim() || $(el).attr('title'))
  })

  const rawPoster = String(
    schemaData.image ||
      stateData.poster ||
      stateData.images?.poster ||
      $('img[src*="/poster/"], .movie-l-img img, .thumbnail img').attr('src') ||
      ''
  )
  const rawCover = String(stateData.cover || '')
  const cover = rawCover.includes('via.placeholder.com') ? rawPoster : rawCover || rawPoster

  // Extract description from HTML or Schema
  const description =
    schemaData.description ||
    stateData.description ||
    $('.text-caption, .text-body2, .description, .movie-dd').first().text().trim()

  // Extract year from Schema datePublished or HTML badges
  let year = Number(stateData.year || 0)
  if (!year && schemaData.datePublished) {
    year = new Date(schemaData.datePublished).getFullYear()
  }
  if (!year) {
    $('.q-chip, .q-badge').each((_, el) => {
      const t = $(el).text().trim()
      if (/^20\d{2}$/.test(t)) year = Number(t)
    })
  }

  // Extract episodes count
  let episodeCount = Number(stateData.episodes?.total || schemaData.numberOfEpisodes || 0)
  if (!episodeCount) {
    $('.q-chip, .q-badge').each((_, el) => {
      const t = $(el).text().trim()
      const m = t.match(/(\d+)\s+Episodes?/i)
      if (m) episodeCount = Number(m[1])
    })
  }

  // Extract related anime from HTML
  const relatedAnime: Array<{ id: string; title: string; thumbnail?: string; href?: string }> = []
  try {
    const relatedSelectors = [
      '.anime-collection a[href*="/anime/"]',
      '.season-list a[href*="/anime/"]',
      '.related-anime a[href*="/anime/"]',
      'a[href*="/anime/"][class*="season"]',
      'a[href*="/anime/"][class*="part"]'
    ]

    for (const selector of relatedSelectors) {
      $(selector).each((_, el) => {
        const href = $(el).attr('href')
        const relTitle = $(el).text().trim() || $(el).find('img').attr('alt') || ''
        const thumb = $(el).find('img').attr('src') || $(el).find('img').attr('data-src')

        if (href && relTitle) {
          const relId = normalizeAnimeIdFromLink(href, baseUrl)
          if (relId && relId !== canonicalId) {
            relatedAnime.push({
              id: relId,
              title: decodeHtml(relTitle),
              thumbnail: thumb ? absolutizeUrl(thumb, baseUrl) : undefined,
              href: absolutizeUrl(href, baseUrl)
            })
          }
        }
      })

      if (relatedAnime.length > 0) break
    }
  } catch (relError) {
    console.warn('[Anime47] Related anime extraction failed:', relError)
  }

  return {
    id: canonicalId,
    source: 'anime47',
    title: decodeHtml(title),
    titleAlt: titles.find((v: string) => v && v !== title),
    thumbnail: absolutizeUrl(rawPoster || cover, baseUrl),
    cover: absolutizeUrl(cover || rawPoster, baseUrl),
    description,
    genres,
    status: String(stateData.status || '').trim() || undefined,
    year: year || undefined,
    rating: Number(stateData.score || stateData.rating || 0) || undefined,
    imdbScore: Number(stateData.malScore || 0) || undefined,
    episodeCount: episodeCount || undefined,
    relatedAnime: relatedAnime.length > 0 ? relatedAnime : undefined
  }
}
