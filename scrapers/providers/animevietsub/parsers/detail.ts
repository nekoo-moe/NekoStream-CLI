import * as cheerio from 'cheerio'
import type { AnimeDetail } from '../../../base'
import { decodeHtml, absolutizeUrl } from '../../../html-utils'
import { parseIdFromUrl, parseImdbScore } from './cards'

export interface AnimeDetailExtended extends AnimeDetail {
  descriptionVi?: string
  descriptionEn?: string
  imdbScore?: number
  tags?: string[]
  director?: string
  studio?: string
  country?: string
  language?: string
  quality?: string
  views?: number
  followers?: number
  season?: string
  relatedAnime?: Array<{
    id: string
    title: string
    label: string
    href: string
  }>
  characters?: Array<{
    name: string
    image?: string
  }>
}

export function parseDetailFromHtml(
  html: string,
  id: string,
  baseUrl: string
): AnimeDetailExtended | null {
  const $ = cheerio.load(html)

  // Extract title
  const title =
    $('h1.Title, .Title h1, .movie-info h1, h1[itemprop="name"]').first().text().trim() ||
    $('h1').first().text().trim()
  if (!title) return null

  // Extract alternative titles
  const altSelectors = [
    '.SubTitle',
    '.sub-title',
    '.org-title',
    '.original-title',
    '.other-name',
    'span.alt',
    '.names .name-other'
  ]
  const altCandidates: string[] = []
  for (const sel of altSelectors) {
    const text = $(sel).first().text().trim()
    if (text && !altCandidates.includes(text)) altCandidates.push(text)
  }

  // Also check info list for "Tên khác:"
  $('.InfoList li, .Info li, p.Info span').each((_, el) => {
    const text = $(el).text().trim()
    const match = text.match(/Tên khác\s*:\s*(.+)/i)
    if (match?.[1]) {
      const names = match[1].split(/[,;/]+/).map((s) => s.trim())
      for (const name of names) {
        if (name && !altCandidates.includes(name)) altCandidates.push(name)
      }
    }
  })

  // Pick best alt title: prefer English/Romaji over Vietnamese
  const bestAlt =
    altCandidates.find(
      (s) =>
        s.toLowerCase() !== title.toLowerCase() &&
        !/[àáạảãâầấậẩẫăằắặẳẵèéẹẻẽêềếệểễìíịỉĩòóọỏõôồốộổỗơờớợởỡùúụủũưừứựửữỳýỵỷỹđ]/i.test(s)
    ) || altCandidates.find((s) => s.toLowerCase() !== title.toLowerCase())
  const titleAlt = bestAlt ? decodeHtml(bestAlt) : undefined

  // Extract thumbnail from poster image
  let thumbnail =
    $('.Image figure img, .TPost .Image img').first().attr('data-src') ||
    $('.Image figure img, .TPost .Image img').first().attr('src') ||
    ''
  thumbnail = absolutizeUrl(baseUrl, thumbnail)

  // Extract cover/banner from TPostBg or meta
  let cover =
    $('.TPostBg').attr('src') ||
    $('meta[itemprop="image"]').first().attr('content') ||
    thumbnail
  cover = absolutizeUrl(baseUrl, cover)

  const normalizeInfoText = (value: string) => value.replace(/\s+/g, ' ').trim()
  const infoLabelPattern =
    /(Tập mới|Trạng thái|Thể loại|Đạo diễn|Quốc gia|Số người theo dõi|Thời lượng|Ngôn ngữ|Chất lượng|Studio|Season|Lượt Xem)\s*:/gi
  const looksLikeInfoBlock = (value?: string) => {
    if (!value) return false
    return (normalizeInfoText(value).match(infoLabelPattern) || []).length >= 2
  }
  const looksVietnamese = (value?: string) => {
    if (!value) return false
    return (
      /[àáạảãâầấậẩẫăằắặẳẵèéẹẻẽêềếệểễìíịỉĩòóọỏõôồốộổỗơờớợởỡùúụủũưừứựửữỳýỵỷỹđ]/i.test(value) ||
      /\b(người|một|của|và|không|nhưng|phải|đã|để|trong|tình|gia tộc|sát thủ|kết hôn)\b/i.test(value)
    )
  }
  const isSeoSpam = (value?: string) => {
    if (!value) return true
    return /kanefusa|fansub|webdescription|vua hải tặc đảo hải tặc|hoạt hình trung quốc/i.test(value)
  }

  const cleanDescriptionCandidate = (value?: string) => {
    const cleaned = normalizeInfoText(decodeHtml(String(value || '')))
    if (!cleaned || cleaned.length < 15 || looksLikeInfoBlock(cleaned) || isSeoSpam(cleaned)) return ''
    return cleaned
  }
  const extractInfoValue = (text: string, label: RegExp) => {
    const normalized = normalizeInfoText(text)
    const match = normalized.match(label)
    if (!match || match.index === undefined) return ''
    const start = match.index + match[0].length
    const rest = normalized.slice(start)
    const nextLabel = rest.search(infoLabelPattern)
    return (nextLabel >= 0 ? rest.slice(0, nextLabel) : rest).trim()
  }

  // Extract descriptions (VI/EN)
  const descriptionSelectors = [
    '.TPost .Description',
    '.entry-content .Description',
    '.post-content .Description',
    '.MovieDescription',
    '.Description:not(.WebDescription)',
    '.film-content',
    '#film-content',
    '.detail-content',
    '[itemprop="description"]',
    '.desc:not(.WebDescription)',
    '.summary:not(.WebDescription)',
    '.Synopsis',
    '.synopsis',
  ]
  const descriptionCandidates: string[] = []
  for (const selector of descriptionSelectors) {
    $(selector).each((_, el) => {
      if ($(el).hasClass('WebDescription') || $(el).closest('.WebDescription').length > 0) return
      const $el = $(el).clone()
      $el
        .find(
          'script, style, nav, a[href*="/the-loai/"], a[href*="/tag/"], .InfoList, .MovieInfo, .breadcrumb, .WebDescription'
        )
        .remove()
      const candidate = cleanDescriptionCandidate($el.text())
      if (candidate && !descriptionCandidates.includes(candidate)) {
        descriptionCandidates.push(candidate)
      }
    })
  }

  let descriptionVi =
    descriptionCandidates.filter(looksVietnamese).sort((a, b) => b.length - a.length)[0] ||
    descriptionCandidates.sort((a, b) => b.length - a.length)[0] ||
    undefined
  const metaDesc =
    $('meta[name="description"]').attr('content') ||
    $('meta[property="og:description"]').attr('content') ||
    ''
  const cleanMetaDesc = cleanDescriptionCandidate(metaDesc)
  if (
    cleanMetaDesc &&
    (!descriptionVi ||
      (!looksVietnamese(descriptionVi) && looksVietnamese(cleanMetaDesc)) ||
      descriptionVi.endsWith('...') ||
      descriptionVi.endsWith('....'))
  ) {
    if (cleanMetaDesc.includes(' ')) {
      descriptionVi = cleanMetaDesc
    }
  }

  let descriptionEn =
    $('.DescriptionEn, .description-en, .summary-en, [class*="english"]').first().text().trim() ||
    undefined
  if (!descriptionEn) {
    const enMeta = $('meta[property="og:description"]').attr('content') || ''
    descriptionEn = enMeta.includes(' ') && !looksLikeInfoBlock(enMeta) ? enMeta.trim() : undefined
  }
  let description = descriptionVi || descriptionEn

  // Extract rating from JSON-LD schema or star rating
  let rating: number | undefined
  let schemaDescription: string | undefined
  const jsonLdScript = $('script[type="application/ld+json"]').first().html()
  if (jsonLdScript) {
    try {
      const jsonLd = JSON.parse(jsonLdScript)
      if (typeof jsonLd.description === 'string' && !looksLikeInfoBlock(jsonLd.description)) {
        schemaDescription = jsonLd.description.trim()
      }
      if (jsonLd.aggregateRating) {
        rating = parseFloat(jsonLd.aggregateRating.ratingValue)
      }
    } catch {
      // non-fatal schema parse error
    }
  }
  if (
    schemaDescription &&
    (!descriptionVi || (!looksVietnamese(descriptionVi) && looksVietnamese(schemaDescription)))
  ) {
    descriptionVi = schemaDescription
    description = schemaDescription
  }

  // Fallback rating to DOM
  if (!rating) {
    const ratingText = $('#average_score, .post-ratings strong').first().text()
    if (ratingText) {
      rating = parseFloat(ratingText)
    }
  }

  // Extract tags/genres
  const infoRoot = $('.TPost, .MovieInfo, .InfoList, .Description').first()
  const tagCandidates =
    infoRoot.length > 0
      ? infoRoot.find('a[href*="/the-loai/"], a[href*="/tag/"], a[href*="/genres/"], a[href*="/genre/"]')
      : $('a[href*="/the-loai/"], a[href*="/tag/"], a[href*="/genres/"], a[href*="/genre/"]')
  const genres: string[] = []
  const addGenre = (raw?: string) => {
    const genre = decodeHtml(String(raw || '').replace(/^Phim\s+/i, '').trim())
    if (
      genre &&
      genre.length > 1 &&
      !/^(xem|anime|phim|trang chủ|home)$/i.test(genre) &&
      !genres.includes(genre)
    ) {
      genres.push(genre)
    }
  }
  tagCandidates.each((_, el) => {
    const genre = $(el).attr('title') || $(el).text().trim()
    addGenre(genre)
  })
  $('.InfoList li, .Info li, p.Info span, .MovieInfo li, .MovieInfo span').each((_, el) => {
    const text = $(el).text().replace(/\s+/g, ' ').trim()
    const genreText = extractInfoValue(text, /(Thể loại|Thá»ƒ loáº¡i|Genre|Genres)\s*:/i)
    if (genreText) {
      genreText.split(/[,/|;]+/).forEach(addGenre)
    }
  })
  const tags = [...genres]

  // Extract info from InfoList
  let status: string | undefined
  let year: number | undefined
  let director: string | undefined
  let studio: string | undefined
  let country: string | undefined
  let language: string | undefined
  let quality: string | undefined
  let totalEpisodes: number | undefined
  let views: number | undefined
  let followers: number | undefined
  let seasonInfo: string | undefined

  $('.InfoList li, .Info li, p.Info span').each((_, el) => {
    const text = $(el).text().trim()

    const statusValue = extractInfoValue(text, /Trạng thái\s*:/i)
    if (statusValue) {
      status = statusValue.replace(/\/?\s*Cập\s*Nhật.*$/i, '').trim() || statusValue
    }
    const directorValue = extractInfoValue(text, /Đạo diễn\s*:/i)
    if (directorValue) {
      director = directorValue
    }
    const studioValue = extractInfoValue(text, /Studio\s*:/i)
    if (studioValue) {
      studio = $(el).find('a').text().trim() || studioValue
    }
    const countryValue = extractInfoValue(text, /Quốc gia\s*:/i)
    if (countryValue) {
      country = $(el).find('a').text().trim() || countryValue
    }
    const languageValue = extractInfoValue(text, /Ngôn ngữ\s*:/i)
    if (languageValue) {
      language = languageValue
    }
    const qualityValue = extractInfoValue(text, /Chất lượng\s*:/i)
    if (qualityValue) {
      quality = $(el).find('.Qlty').text().trim() || qualityValue
    }
    const durationValue = extractInfoValue(text, /Thời lượng\s*:/i)
    if (durationValue) {
      const epMatch = durationValue.match(/(\d+)\//)
      if (epMatch) totalEpisodes = parseInt(epMatch[1], 10)
    }
    if (text.includes('Lượt Xem') || text.includes('Số người theo dõi:')) {
      const numMatch = text.replace(/,/g, '').match(/(\d+)/)
      if (numMatch) {
        if (text.includes('Lượt Xem')) views = parseInt(numMatch[1], 10)
        if (text.includes('Số người theo dõi:')) followers = parseInt(numMatch[1], 10)
      }
    }
    if (text.includes('Season:')) {
      const rawSeason = $(el).find('a').attr('title') || $(el).find('a').text().trim()
      seasonInfo = rawSeason
        .replace(/List anime /i, '')
        .replace(/\s*Vietsub\s*\|.*/i, '')
        .replace(/\s*Vietsub.*/i, '')
        .trim()
    }
  })

  // Extract year from Date span or info
  const yearText =
    $('p.Info .Date a, span.Date a').first().attr('title') ||
    $('p.Info .Date a, span.Date a').first().text().trim()
  const yearMatch = yearText?.match(/(\d{4})/) || html.match(/(\d{4})/)
  if (yearMatch) year = parseInt(yearMatch[1], 10)

  // Extract views from span
  const viewSpan = $('p.Info .View, span.View').first().text()
  if (viewSpan && !views) {
    const viewMatch = viewSpan.replace(/,/g, '').match(/(\d+)/)
    if (viewMatch) views = parseInt(viewMatch[1], 10)
  }

  // Extract related anime (seasons/movies)
  const relatedAnime: Array<{ id: string; title: string; label: string; href: string }> = []
  const relatedSeen = new Set<string>()
  $(
    '.season_item a, .Season .season_item a, .related-season a[href*="/phim/"], [class*="season"] a[href*="/phim/"]'
  ).each((_, el) => {
    const $el = $(el)
    const href = absolutizeUrl(baseUrl, $el.attr('href') || '')
    const relTitle = $el.attr('title') || ''
    const label = $el.text().trim()
    const relId = parseIdFromUrl(href)
    if (relId && relTitle && !relatedSeen.has(relId)) {
      relatedSeen.add(relId)
      relatedAnime.push({
        id: relId,
        title: decodeHtml(relTitle.replace('Phim ', '')),
        label,
        href
      })
    }
  })

  // Extract characters
  const characters: Array<{ name: string; image?: string }> = []
  $('#MvTb-Cast .ListCast li').each((_, el) => {
    const $el = $(el)
    const name = $el.find('figcaption').text().trim()
    let image = $el.find('img').attr('src') || undefined
    if (image?.includes('cast-image.png')) image = undefined
    if (name) {
      characters.push({ name: decodeHtml(name), image })
    }
  })

  // Count episodes from list
  const episodeCount =
    $('.list-episode a.episode-link, .list-episode li.episode a').length ||
    $('a[href*="/tap-"]').length ||
    undefined

  const imdbText = $('.InfoList, .Info, .MovieInfo').text()
  const imdbScore = parseImdbScore(imdbText)

  return {
    id,
    source: 'animevietsub',
    title: decodeHtml(title),
    titleAlt: titleAlt || undefined,
    thumbnail,
    cover: cover || thumbnail,
    descriptionVi: descriptionVi ? decodeHtml(descriptionVi) : undefined,
    descriptionEn: descriptionEn ? decodeHtml(descriptionEn) : undefined,
    description: description ? decodeHtml(description) : undefined,
    genres,
    tags,
    status,
    year,
    rating,
    imdbScore,
    episodeCount: totalEpisodes || episodeCount,
    director,
    studio,
    country,
    language,
    quality,
    views,
    followers,
    season: seasonInfo,
    relatedAnime: relatedAnime.length > 0 ? relatedAnime : undefined,
    characters: characters.length > 0 ? characters : undefined
  }
}
