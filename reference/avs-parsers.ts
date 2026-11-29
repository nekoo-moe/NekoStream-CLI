// Frozen pure TypeScript characterization boundary. Source implementations copied without semantic edits.
import * as cheerio from 'cheerio'
import type { AnimeSearchResult, AnimeDetail, Episode, DailySchedule, VideoServer, StreamInfo } from '../../scrapers/base'
import type { UserDataItem } from '../../scrapers/auth/auth-types'
const debugWarn = (..._args: unknown[]) => {}
let activeBaseUrl = 'https://animevietsub.news'
// Reference from scrapers/html-utils.ts
/**
 * Pure HTML and URL utilities for scrapers.
 */

/**
 * HTML entity decoder supporting standard named entities and numeric (dec/hex) entities.
 */
function decodeHtml(html: string): string {
  if (!html) return ''
  return html
    .replace(/&amp;/g, '&')
    .replace(/&lt;/g, '<')
    .replace(/&gt;/g, '>')
    .replace(/&quot;/g, '"')
    .replace(/&#039;/g, "'")
    .replace(/&#x27;/g, "'")
    .replace(/&#x2F;/g, '/')
    .replace(/&#47;/g, '/')
    .replace(/&nbsp;/g, ' ')
    .replace(/&#(\d+);/g, (_, dec) => {
      const code = Number(dec)
      return !Number.isNaN(code) ? String.fromCharCode(code) : ''
    })
    .replace(/&#x([0-9a-fA-F]+);/g, (_, hex) => {
      const code = parseInt(hex, 16)
      return !Number.isNaN(code) ? String.fromCharCode(code) : ''
    })
    .trim()
}

/**
 * Resolves relative URLs to fully qualified absolute URLs against a given base URL.
 */
function absolutizeUrl(baseUrl: string, input: string): string {
  const value = String(input || '').trim()
  if (!value) return ''
  if (value.startsWith('http://') || value.startsWith('https://')) return value
  if (value.startsWith('//')) return `https:${value}`

  const base = baseUrl.replace(/\/+$/, '')
  if (value.startsWith('/')) return `${base}${value}`
  return `${base}/${value.replace(/^\/+/, '')}`
}

/**
 * Checks whether an error represents a request timeout or abortion.
 */
function isTimeoutLikeError(error: unknown): boolean {
  if (!(error instanceof Error)) return false
  const msg = error.message.toLowerCase()
  return error.name === 'AbortError' || msg.includes('timeout') || msg.includes('aborted')
}


// Reference from scrapers/vietnamese-titles.ts
/**
 * Mapping of popular Vietnamese anime titles to their canonical
 * Japanese (Romaji) and English titles for AniList metadata enrichment.
 */

function toUnaccented(str: string): string {
  return str
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
    .replace(/đ/g, 'd')
    .replace(/Đ/g, 'D')
    .toLowerCase()
    .replace(/[-_]+/g, ' ')
    .replace(/[^a-z0-9\s]/g, '')
    .replace(/\s+/g, ' ')
    .trim()
}

const VIETNAMESE_TITLE_MAP: Record<string, string> = {
  // Classic & Long-running
  'tham tu lung danh conan': 'Detective Conan, Meitantei Conan',
  'dao hai tac': 'One Piece',
  'vua hai tac': 'One Piece',
  'bay vien ngoc rong': 'Dragon Ball',
  'ngoc rong': 'Dragon Ball',
  'tho san ti hon': 'Hunter x Hunter',
  'hoi phap su': 'Fairy Tail',
  'cuon so tu than': 'Death Note',
  'su gia shinigami': 'Bleach',
  'cao thu bong ro': 'Slam Dunk',
  'vua bong chuyen': 'Haikyuu!!',
  'tuyen thu vo hinh': 'Kuroko no Basket',

  // Modern Shonen Hits
  'thanh guom diet quy': 'Kimetsu no Yaiba, Demon Slayer',
  'chu thuat hoi chien': 'Jujutsu Kaisen',
  'dai chien titan': 'Shingeki no Kyojin, Attack on Titan',
  'hoc vien sieu anh hung': 'Boku no Hero Academia, My Hero Academia',
  'quy cua': 'Chainsaw Man',
  'nguoi cua may': 'Chainsaw Man',
  'gia dinh diep vien': 'Spy x Family',
  'thang cap mot minh': 'Solo Leveling',
  'toi thang cap mot minh': 'Solo Leveling',
  'quai thu so 8': 'Kaiju No. 8',
  'nga quy tokyo': 'Tokyo Ghoul',

  // Isekai & Fantasy
  'chuyen sinh thanh slime': 'Tensei shitara Slime Datta Ken',
  'toi chuyen sinh thanh slime': 'Tensei shitara Slime Datta Ken',
  've chuyen sinh thanh slime': 'Tensei shitara Slime Datta Ken',
  'that nghiep chuyen sinh': 'Mushoku Tensei: Isekai Ittara Honki Dasu',
  'bat dau lai o the gioi khac': 'Re:Zero kara Hajimeru Isekai Seikatsu',
  'chua te bong toi': 'Kage no Jitsuryokusha ni Naritakute',
  'dao kiem than vuc': 'Sword Art Online',
  'that hinh dai toi': 'Nanatsu no Taizai, The Seven Deadly Sins',
  'lac vao the gioi game': 'Overlord',
  'khong co game thi khong co cuoc song': 'No Game No Life',
  'su troi day cua khien hiep si': 'Tate no Yuusha no Nariagari',
  'khien hiep si': 'Tate no Yuusha no Nariagari',

  // Drama, Romance, Slice of Life
  'dam cuoi dom dom': 'Hotaru no Yomeiri',
  'duoc su tu su': 'Kusuriya no Hitorigoto, The Apothecary Diaries',
  'phap su tien tang': 'Sousou no Frieren',
  'frieren phap su tien tang': 'Sousou no Frieren',
  'cuoc chien to tinh': 'Kaguya-sama wa Kokurasetai',
  'dua con cua than tuong': 'Oshi no Ko',
  'lop hoc am sat': 'Ansatsu Kyoushitsu, Assassination Classroom',
  'cuoc goi cua bong dem': 'Yofukashi no Uta, Call of the Night',

  // Donghua & Cultivation
  'dau la dai luc': 'Douluo Dalu, Soul Land',
  'the gioi hoan my': 'Wanmei Shijie, Perfect World',
  'tien nghich': 'Xian Ni, Renegade Immortal',
  'pham nhan tu tien': 'Fanren Xiu Xian Chuan',
  'toan chuc cao thu': 'Quan Zhi Gao Shou, The Kings Avatar',
}

/**
 * Given a title or slug, check if it matches a known Vietnamese anime title.
 * Returns the canonical Japanese/English title string if matched.
 */
function lookupVietnameseTitle(rawTitle: string): string | undefined {
  if (!rawTitle) return undefined
  const clean = toUnaccented(rawTitle)
  if (!clean) return undefined

  // 1. Direct match
  if (VIETNAMESE_TITLE_MAP[clean]) {
    return VIETNAMESE_TITLE_MAP[clean]
  }

  // 2. Substring match (e.g. "Phim Thám Tử Lừng Danh Conan Tập 1" -> "tham tu lung danh conan")
  for (const [key, canonical] of Object.entries(VIETNAMESE_TITLE_MAP)) {
    if (clean.includes(key)) {
      return canonical
    }
  }

  return undefined
}


// Reference from scrapers/providers/animevietsub/parsers/cards.ts

function parseIdFromUrl(url: string): string {
  const cleanUrl = url.replace(/\.html$/, '').replace(/\/$/, '')
  const pathMatch = cleanUrl.match(/\/phim\/([^/]+)/)
  if (pathMatch) return pathMatch[1]
  const watchMatch = cleanUrl.match(/\/xem-phim\/([^/]+)/)
  if (watchMatch) return watchMatch[1]
  const lastSegment = cleanUrl.match(/\/([^/]+)$/)
  return lastSegment ? lastSegment[1] : url
}

function parseImdbScore(text: string): number | undefined {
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
function selectCardElements($: cheerio.CheerioAPI): cheerio.Cheerio<any> {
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

function extractCardData(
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

function parseHomeCards(html: string, baseUrl: string): AnimeSearchResult[] {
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

// Reference from scrapers/providers/animevietsub/parsers/detail.ts

interface AnimeDetailExtended extends AnimeDetail {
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

function parseDetailFromHtml(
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

// Reference from scrapers/providers/animevietsub/parsers/episodes.ts

function parseEpisodes(html: string, animeId: string): Episode[] {
  const $ = cheerio.load(html)
  const episodes: Episode[] = []
  const seenNumbers = new Set<number>()

  $('.list-episode li.episode a, .list-episode a.episode-link, a[data-id][href*="/tap-"]').each((_, el) => {
    const $el = $(el)
    const href = $el.attr('href') || ''
    const episodeId = $el.attr('data-id') || ''
    const dataHash = $el.attr('data-hash') || ''
    const text = $el.text().trim()
    const title = $el.attr('title') || ''

    const numMatch =
      text.match(/^(\d+)$/) ||
      title.match(/Tập\s*(\d+)/i) ||
      href.match(/tap-(\d+)/i) ||
      href.match(/-(\d+)$/)

    let number = numMatch ? parseInt(numMatch[1], 10) : 0
    if (!number || isNaN(number)) {
      number = seenNumbers.size > 0 ? Math.max(...Array.from(seenNumbers)) + 1 : 1
    }

    while (seenNumbers.has(number)) {
      number++
    }
    seenNumbers.add(number)

    const epId = episodeId || parseIdFromUrl(href) || `${animeId}-ep-${number}`

    episodes.push({
      id: epId,
      animeId,
      number,
      title: title ? decodeHtml(title) : `Tập ${number.toString().padStart(3, '0')}`,
      source: 'animevietsub',
      dataHash,
      href
    } as Episode & { dataHash?: string; href?: string })
  })

  episodes.sort((a, b) => a.number - b.number)
  return episodes
}

// Reference from scrapers/providers/animevietsub/parsers/schedule.ts

function parseSchedule(html: string, baseUrl: string): DailySchedule[] {
  const $ = cheerio.load(html)
  const schedules: DailySchedule[] = []
  const fetchedAt = Date.now()

  $('section.Homeschedule').each((_, sectionEl) => {
    const $section = $(sectionEl)
    const rawDay =
      $section.find('.Top h1 b').text().trim() || $section.find('.Top h1').text().trim()
    if (!rawDay) return

    const dayName = rawDay.replace(/,/g, '').trim()
    const animes: AnimeSearchResult[] = []

    // Only select direct li children to avoid duplicating li + article inside li
    $section.find('ul.MovieList > li').each((_, el) => {
      const $el = $(el)
      const card = extractCardData($el, $, baseUrl)
      if (!card) return

      const $imgDiv = $el.find('.Image')
      const $timeSpan = $imgDiv.find('.mli-timeschedule').first()
      const airingDelay = $timeSpan.text().trim()
      const airingInSeconds = parseInt($timeSpan.attr('data-timer_second') || '', 10)
      const airingTime = $imgDiv.find('span.b').first().text().trim()

      if (airingTime) card.airingTime = airingTime
      if (airingDelay) card.airingDelay = airingDelay
      if (!isNaN(airingInSeconds)) card.airingInSeconds = airingInSeconds

      animes.push(card)
    })

    if (animes.length > 0) {
      schedules.push({ day: dayName, animes, fetchedAt })
    }
  })

  // Re-sort so it starts from Monday
  const dayOrder: Record<string, number> = {
    'Thứ Hai': 1,
    'Thứ 2': 1,
    'Thứ Ba': 2,
    'Thứ 3': 2,
    'Thứ Tư': 3,
    'Thứ 4': 3,
    'Thứ Năm': 4,
    'Thứ 5': 4,
    'Thứ Sáu': 5,
    'Thứ 6': 5,
    'Thứ Bảy': 6,
    'Thứ 7': 6,
    'Chủ Nhật': 7
  }

  schedules.sort((a, b) => {
    const dA = dayOrder[a.day] || 99
    const dB = dayOrder[b.day] || 99
    return dA - dB
  })

  return schedules
}

// Reference from scrapers/providers/animevietsub/streams/server-parser.ts

function formatServerName(nameOrSource?: string, url?: string): string {
  const value = `${nameOrSource || ''} ${url || ''}`.toLowerCase()
  if (value.includes('du') || value.includes('googleapiscdn') || value.includes('storage.')) {
    return 'DU (Dự phòng • Tốc độ trung bình)'
  }
  if (value.includes('hdx') || value.includes('hydrax') || value.includes('abyss') || value.includes('playhydrax')) {
    return 'HDX (Khuyên dùng • Tốc độ cao • Không quảng cáo)'
  }
  return nameOrSource?.trim() || 'Server'
}

function sortVideoServers(servers: VideoServer[]): VideoServer[] {
  return [...servers].sort((a, b) => {
    const score = (s: VideoServer) => {
      const n = (s.name || '').toUpperCase()
      if (n.includes('HDX') || n.includes('HYDRAX') || n.includes('ABYSS')) return 100
      if (n.includes('VIP')) return 80
      if (n.includes('FB')) return 70
      if (n.includes('GOOGLE')) return 60
      if (n.includes('DU')) return 10
      return 50
    }
    return score(b) - score(a)
  })
}

/**
 * Parse servers returned by the AJAX POST backup endpoint
 */
function parseServersFromBackupHtml(
  html: string,
  episodeId: string,
  baseUrl: string
): VideoServer[] {
  const $ = cheerio.load(html)
  const servers: VideoServer[] = []
  let watchPageUrl = ''
  if (episodeId.startsWith('http')) {
    watchPageUrl = episodeId
  } else if (episodeId.includes('/')) {
    watchPageUrl = `${baseUrl}${episodeId.startsWith('/') ? '' : '/'}${episodeId}`
  } else {
    const slug = episodeId.includes('tap-') ? episodeId : `tap-01-${episodeId}`
    watchPageUrl = `${baseUrl}/xem-phim/${slug}.html`
  }

  $('a').each((_, el) => {
    const $el = $(el)
    const name = $el.text().trim()
    const dataPlay = $el.attr('data-play') || 'iframe'
    const dataHref = $el.attr('data-href') || ''
    const dataId = $el.attr('data-id') || ''

    const serverName = formatServerName(name, dataHref)

    if (dataHref) {
      const params = new URLSearchParams({
        link: dataHref,
        play: dataPlay,
        id: dataId,
        referer: watchPageUrl
      })
      servers.push({
        name: serverName,
        embedUrl: params.toString(),
        quality: 'FHD',
        type: dataPlay,
        source: 'animevietsub'
      })
    }
  })

  return sortVideoServers(servers)
}

/**
 * Parse video servers from the watch page HTML
 */
function parseServersFromWatchHtml(html: string): VideoServer[] {
  const $ = cheerio.load(html)
  const servers: VideoServer[] = []

  // Extract player data from inline script (this contains DU server video)
  const playerDataMatch = html.match(/window\.PLAYER_DATA\s*=\s*(\{[\s\S]*?\});/)
  if (playerDataMatch) {
    try {
      const playerData = JSON.parse(playerDataMatch[1])

      if (playerData.link) {
        const isDUServer =
          playerData.link.includes('googleapiscdn') || playerData.link.includes('storage.')
        const quality = 'FHD'

        servers.push({
          name: formatServerName(isDUServer ? 'du' : undefined, playerData.link),
          embedUrl: playerData.link,
          quality,
          type: playerData.playTech, // 'iframe', 'api', 'embed'
          source: 'animevietsub'
        })
      }
    } catch (e) {
      console.error('Failed to parse PLAYER_DATA:', e)
    }
  }

  // Parse all episode links to find different servers
  $('.list-episode a.episode-link, .list-episode li.episode a').each((_, el) => {
    const $el = $(el)
    const dataSource = $el.attr('data-source')
    const dataHash = $el.attr('data-hash')
    const dataPlay = $el.attr('data-play')
    const isActive = $el.hasClass('active')

    if (!isActive || !dataHash) return

    let serverName = formatServerName(dataSource)
    if (serverName === 'Server') {
      if (dataSource === 'fb') serverName = 'FB Server'
      else if (dataSource === 'gg') serverName = 'Google'
      else if (dataSource) serverName = dataSource.toUpperCase()
    }

    if (!servers.some(s => s.name.includes(serverName))) {
      servers.push({
        name: serverName,
        embedUrl: dataHash,
        quality: 'FHD',
        type: dataPlay || 'api',
        source: 'animevietsub'
      })
    }
  })

  // Find server groups from list-server section
  $('.list-server .server-title, .list-server h3.server-title').each((_, el) => {
    const serverName = $(el).text().trim()
    const $parent = $(el).closest('.backup-server, .server-group')
    const $activeEp = $parent.find('.episode-link.active, .episode-link').first()
    const dataHash = $activeEp.attr('data-hash')
    const dataPlay = $activeEp.attr('data-play')
    const dataSource = $activeEp.attr('data-source')

    const normalizedServerName = formatServerName(serverName || dataSource)
    if (dataHash && !servers.some(s => s.name === normalizedServerName)) {
      servers.push({
        name: normalizedServerName,
        embedUrl: dataHash,
        quality: 'FHD',
        type: dataPlay || 'api',
        source: 'animevietsub'
      })
    }
  })

  // Find backup link servers
  $('#links-backup a, .backup-link a').each((_, el) => {
    const $el = $(el)
    let src = $el.attr('href') || ''
    const name = $el.text().trim()

    if (src.startsWith('//')) src = `https:${src}`

    if (src && src.startsWith('http') && !servers.some(s => s.embedUrl === src)) {
      servers.push({
        name: formatServerName(name, src),
        embedUrl: src,
        quality: 'FHD',
        source: 'animevietsub'
      })
    }
  })

  // Find iframes as fallback
  if (servers.length === 0) {
    $('iframe[src]').each((_, el) => {
      let src = $(el).attr('src') || ''
      if (src.startsWith('//')) src = `https:${src}`

      if (src && src.startsWith('http')) {
        let name = formatServerName(undefined, src)
        if (name === 'Server') {
          if (src.includes('fb') || src.includes('facebook')) name = 'FB'
          else if (src.includes('stream')) name = 'Stream'
          else if (src.includes('drive.google')) name = 'Google Drive'
        }

        servers.push({
          name,
          embedUrl: src,
          quality: 'FHD',
          type: 'iframe',
          source: 'animevietsub'
        })
      }
    })
  }

  // Find video source in scripts
  if (servers.length === 0) {
    const scriptMatch = html.match(/(?:file|source|url|src)["']?\s*[:=]\s*["']([^"']+\.m3u8[^"']*)/i)
    if (scriptMatch) {
      servers.push({
        name: 'Direct HLS',
        embedUrl: scriptMatch[1],
        quality: 'FHD',
        type: 'hls',
        source: 'animevietsub'
      })
    }
  }

  return sortVideoServers(servers)
}


// Reference from scrapers/interceptor.ts
// Video stream interceptor and parser
// Captures HLS/DASH/MP4 streams from video players


interface VideoQuality {
  quality: string
  bandwidth?: number
  resolution?: string
  url: string
}

interface ParsedPlaylist {
  type: 'master' | 'media'
  qualities: VideoQuality[]
  defaultUrl?: string
}

/**
 * Parse M3U8 master playlist to extract quality options
 */
function parseM3U8(content: string, baseUrl: string): ParsedPlaylist {
  const lines = content.split('\n').map(l => l.trim()).filter(l => l)
  const qualities: VideoQuality[] = []
  
  let isMaster = false
  
  for (let i = 0; i < lines.length; i++) {
    const line = lines[i]
    
    // Check if master playlist
    if (line.includes('#EXT-X-STREAM-INF')) {
      isMaster = true
      
      // Parse attributes
      const bandwidthMatch = line.match(/BANDWIDTH=(\d+)/)
      const resolutionMatch = line.match(/RESOLUTION=(\d+x\d+)/)
      
      const bandwidth = bandwidthMatch ? parseInt(bandwidthMatch[1]) : undefined
      const resolution = resolutionMatch ? resolutionMatch[1] : undefined
      
      // Get quality from resolution or bandwidth
      let quality = 'unknown'
      if (resolution) {
        const height = parseInt(resolution.split('x')[1])
        quality = `${height}p`
      } else if (bandwidth) {
        if (bandwidth > 4000000) quality = '1080p'
        else if (bandwidth > 2000000) quality = '720p'
        else if (bandwidth > 1000000) quality = '480p'
        else quality = '360p'
      }
      
      // Next line should be the URL
      const urlLine = lines[i + 1]
      if (urlLine && !urlLine.startsWith('#')) {
        const url = urlLine.startsWith('http') 
          ? urlLine 
          : new URL(urlLine, baseUrl).href
        
        qualities.push({
          quality,
          bandwidth,
          resolution,
          url
        })
        i++ // Skip URL line
      }
    }
  }
  
  // Sort by quality (highest first)
  qualities.sort((a, b) => {
    const getHeight = (q: string) => parseInt(q.replace('p', '')) || 0
    return getHeight(b.quality) - getHeight(a.quality)
  })
  
  return {
    type: isMaster ? 'master' : 'media',
    qualities,
    defaultUrl: qualities[0]?.url
  }
}


// Reference from scrapers/auth/animevietsub/parsers.ts

function toAbsoluteAvsUrl(raw: string): string {
  if (!raw) return ''
  if (/^https?:\/\//i.test(raw)) return raw
  if (raw.startsWith('//')) return `https:${raw}`
  const base = activeBaseUrl
  if (raw.startsWith('/')) return `${base}${raw}`
  return `${base}/${raw}`
}

/** Extract anime slug ID from a /phim/SLUG/ href */
function extractAvsAnimeId(href: string): string | null {
  const m = href.match(/\/phim\/([^/?#]+)/)
  if (!m) return null
  return m[1].replace(/\/$/, '') || null
}

function parseAvsPagination(html: string): {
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
function parseAvsAnimeList(html: string): UserDataItem[] {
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

interface AnimeVietsubProfile {
  userDisplayName?: string
  username?: string
  userAvatarUrl?: string
  joinedDate?: string
  userId?: string
}

/**
 * Parses user profile information from AnimeVietsub /account/info/?tab=hoso
 */
function parseUserProfile(html: string, baseUrl = 'https://animevietsub.news'): AnimeVietsubProfile {
  const $ = cheerio.load(html)
  let userDisplayName: string | undefined
  let username: string | undefined
  let userAvatarUrl: string | undefined
  let joinedDate: string | undefined
  let userId: string | undefined

  // 1. Username (e.g. "@hwuysuywa")
  // Primary: AnimeVietsub dedicated .upe-handle / #upe-current-username
  const handleEl = $('.upe-handle, #upe-current-username').first()
  if (handleEl.length) {
    const text = handleEl.text().trim()
    if (text) username = text.startsWith('@') ? text : `@${text}`
  }

  // Fallback scan for element starting with @
  if (!username) {
    $('.upe-meta *, .profile-header *').each((_, el) => {
      const text = $(el).text().trim()
      if (!username && text.startsWith('@') && text.length >= 2 && text.length <= 35 && !text.includes(' ') && !text.includes('\n')) {
        username = text
      }
    })
  }

  // Fallback username from "Xem trang công khai" link
  if (!username) {
    $('a').each((_, el) => {
      const text = $(el).text().trim()
      const href = $(el).attr('href') || ''
      if (text.includes('Xem trang công khai') || href.includes('/u/') || href.includes('/member/')) {
        const match = href.match(/(?:u|member|user|profile)\/([a-zA-Z0-9._-]+)/i)
        if (match && !username) {
          username = `@${match[1]}`
        }
      }
    })
  }

  // 2. Display Name (e.g. "Heiznerd Nguyễn")
  // Primary: AnimeVietsub dedicated .upe-name heading
  const upeName = $('h1.upe-name, .upe-name, .upe-meta h1').first()
  if (upeName.length) {
    const text = upeName.text().trim()
    if (text && text.length < 50 && !text.includes('Anime') && !text.includes('Trang chủ')) {
      userDisplayName = text
    }
  }

  // Secondary: Input field in form (Tên hiển thị: input#upe-fullname, input[name="fullname"])
  if (!userDisplayName) {
    const fullnameInput = $('#upe-fullname, input[name="fullname"], input[name="display_name"]').first()
    if (fullnameInput.length) {
      const val = String(fullnameInput.val() || '').trim()
      if (val && val.length < 50) userDisplayName = val
    }
  }

  // Tertiary: Heading inside .upe-meta
  if (!userDisplayName) {
    const metaHeading = $('.upe-meta').find('h1, h2, h3').first()
    if (metaHeading.length) {
      const val = metaHeading.text().trim()
      if (val && val.length < 50 && val !== username) userDisplayName = val
    }
  }

  // Fallback from generic header user info
  if (!userDisplayName) {
    const userEl = $('.user-name, .username, .UserInfo, [data-username], .LoggedUser, .btn-user, .user-info span').first()
    let text = userEl.text().trim() || userEl.attr('data-username')
    if (text) {
      if (text.includes('Tài khoản')) text = text.replace('Tài khoản', '').trim()
      if (text.length < 50) userDisplayName = text
    }
  }

  // If display name is still missing but username exists, use username without @
  if (!userDisplayName && username) {
    userDisplayName = username.replace(/^@/, '')
  }

  // 3. User Avatar
  // Primary: AnimeVietsub dedicated #upe-avatar-img, .upe-avatar, #upe-avatar-preview
  const avatarEl = $('#upe-avatar-img, .upe-avatar, #upe-avatar-preview, .user-avatar img').first()
  let avatarSrc = avatarEl.attr('src') || avatarEl.attr('data-src')

  if (!avatarSrc) {
    $('img').each((_, el) => {
      const src = $(el).attr('src') || ''
      if (!avatarSrc && (src.includes('/data/avatar/') || src.includes('avatar') || src.includes('googleusercontent.com'))) {
        avatarSrc = src
      }
    })
  }

  if (avatarSrc) {
    userAvatarUrl = avatarSrc.startsWith('/') ? `${baseUrl}${avatarSrc}` : avatarSrc
    const idMatch = avatarSrc.match(/user-(\d+)/)
    if (idMatch) userId = idMatch[1]
  }

  // 4. Joined date (e.g. "Tham gia 10/2024")
  const joinedEl = $('.upe-joined').first()
  if (joinedEl.length) {
    joinedDate = joinedEl.text().trim()
  } else {
    $('span, p, small, div').each((_, el) => {
      const text = $(el).text().trim()
      if (!joinedDate && text.includes('Tham gia ') && text.length < 40) {
        joinedDate = text
      }
    })
  }

  // 5. User ID (if present in form or data-user-id)
  if (!userId) {
    const idInput = $('input[name="user_id"], input[name="id"], [data-user-id]').first()
    const idVal = idInput.val() || idInput.attr('data-user-id')
    if (idVal) userId = String(idVal).trim()
  }

  return {
    userDisplayName,
    username,
    userAvatarUrl,
    joinedDate,
    userId
  }
}



function toMediaProxyUrl(sourceUrl: string, referer: string): string {
  const query = new URLSearchParams({
    url: sourceUrl,
    referer
  })
  return `nekostream-media://proxy?${query.toString()}`
}

/**
 * Extract video from Abyss/Hydrax server (abyss.to / abysshost / playhydrax)
 */
function extractFromAbyssServer(
  embedUrl: string,
  server: VideoServer & { referer?: string },
  defaultBaseUrl: string
): StreamInfo {
  try {
    const refererVal = server.referer || (defaultBaseUrl.endsWith('/') ? defaultBaseUrl : `${defaultBaseUrl}/`)
    return {
      url: embedUrl,
      type: 'iframe',
      quality: server.quality || 'FHD',
      headers: {
        'Referer': refererVal,
        'Origin': new URL(refererVal).origin
      }
    }
  } catch {
    return {
      url: embedUrl,
      type: 'iframe',
      quality: server.quality || 'HD',
      headers: {
        'Referer': defaultBaseUrl,
        'Origin': defaultBaseUrl
      }
    }
  }
}

/**
 * Extract video from DU server (stream.googleapiscdn.com / storage.googleapiscdn.com)
 */
function extractFromDUServer(
  embedUrl: string,
  server: VideoServer & { referer?: string },
  defaultBaseUrl: string
): StreamInfo {
  try {
    const refererVal = server.referer || defaultBaseUrl
    let origin = defaultBaseUrl
    try {
      origin = new URL(refererVal).origin
    } catch {}

    return {
      url: embedUrl,
      type: 'iframe',
      quality: server.quality || 'FHD',
      headers: {
        'Referer': refererVal,
        'Origin': origin
      }
    }
  } catch {
    return {
      url: embedUrl,
      type: 'iframe',
      quality: server.quality || 'HD',
      headers: {
        'Referer': defaultBaseUrl,
        'Origin': defaultBaseUrl
      }
    }
  }
}



export function parseAvs(kind: string, html: string, id: string, baseUrl: string, now: number): string {
  activeBaseUrl = baseUrl
  let value: unknown = null
  switch (kind) {
    case 'cards': value = parseHomeCards(html, baseUrl); break
    case 'detail': value = parseDetailFromHtml(html, id, baseUrl); break
    case 'episodes': value = parseEpisodes(html, id); break
    case 'schedule': value = parseSchedule(html, baseUrl).map(day => ({ ...day, fetchedAt: now })); break
    case 'servers': value = parseServersFromWatchHtml(html); break
    case 'backup': value = parseServersFromBackupHtml(html, id, baseUrl); break
    case 'account': value = parseAvsAnimeList(html); break
    case 'pagination': value = parseAvsPagination(html); break
    case 'profile': value = parseUserProfile(html, baseUrl); break
    case 'stream': value = streamPolicy(JSON.parse(html), baseUrl, id); break
    case 'hls': value = parseM3U8(html, baseUrl); break
  }
  return JSON.stringify(canonical(value))
}

function canonical(value: unknown): unknown {
  if (Array.isArray(value)) return value.map(canonical)
  if (value && typeof value === 'object') return Object.fromEntries(Object.entries(value).sort(([a],[b]) => a.localeCompare(b, 'en')).map(([key,v]) => [key,canonical(v)]))
  return value
}

// Pure branch of the coordinator, after an optional AJAX link resolution.
function streamPolicy(server: any, baseUrl: string, ua: string): unknown {
  const fromApi = Boolean(server.fromApi)
  let link = server.embedUrl || ''
  let value: any = null
  if (!fromApi && (link.includes('.m3u8') || link.includes('.mp4') || link.includes('/playlist/'))) {
    if (link.startsWith('//')) link = `https:${link}`
    const lower = link.toLowerCase()
    value = { url: lower.includes('storage.googleapiscdn.com') || lower.includes('storage.googleapis.com') || lower.includes('/chunks/') || lower.includes('/playlist/') ? toMediaProxyUrl(link, baseUrl) : link,
      type: link.includes('.m3u8') || link.includes('/playlist/') ? 'hls' : 'mp4', quality: server.quality || 'HD', headers: {Referer:baseUrl,Origin:baseUrl} }
  } else {
    if (link.startsWith('//')) link = `https:${link}`
    const adjusted = {...server, referer:server.referer || (fromApi ? baseUrl + '/' : undefined)}
    if (link.includes('abyss') || link.includes('playhydrax') || link.includes('hydrax') || (!fromApi && ((server.name || '').includes('HDX') || (server.name || '').includes('Hydrax')))) value = extractFromAbyssServer(link,adjusted,baseUrl)
    else if (link.includes('googleapiscdn.com') || link.includes('googleapis.com') || link.includes('storage.') || (!fromApi && ((server.name || '').includes('DU') || server.type === 'iframe'))) value = extractFromDUServer(link,adjusted,baseUrl)
    else if (fromApi) value = {url:link,type:link.includes('.m3u8')?'hls':'mp4',quality:server.quality||'HD',headers:{Referer:baseUrl,Origin:baseUrl}}
  }
  if (value && ua) value.headers['User-Agent'] = ua
  return value
}
