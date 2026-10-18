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

export interface AnimeVietsubProfile {
  userDisplayName?: string
  username?: string
  userAvatarUrl?: string
  joinedDate?: string
  userId?: string
}

/**
 * Parses user profile information from AnimeVietsub /account/info/?tab=hoso
 */
export function parseUserProfile(html: string, baseUrl = 'https://animevietsub.sale'): AnimeVietsubProfile {
  const $ = cheerio.load(html)
  let userDisplayName: string | undefined
  let username: string | undefined
  let userAvatarUrl: string | undefined
  let joinedDate: string | undefined
  let userId: string | undefined

  // 1. Username with @ (e.g. "@hwuyzuywa")
  $('span, p, small, div, a, h3, h4, h2, b').each((_, el) => {
    const text = $(el).text().trim()
    if (!username && text.startsWith('@') && text.length >= 2 && text.length <= 35 && !text.includes(' ') && !text.includes('\n')) {
      username = text
    }
  })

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
  // Form input field (Tên hiển thị)
  const nameInput = $('input[name="display_name"], input[name="name"], input[name*="ten"], input#display_name, input#name').first()
  if (nameInput.length) {
    const val = String(nameInput.val() || '').trim()
    if (val && val.length < 50) userDisplayName = val
  }

  // Heading near username in banner card
  if (!userDisplayName && username) {
    $(':contains("' + username + '")').each((_, el) => {
      if (userDisplayName) return
      const parent = $(el).parent()
      const heading = parent.find('h1, h2, h3, h4, strong, .name, .display-name, .user-name').first()
      if (heading.length) {
        const val = heading.text().trim()
        if (val && val !== username && val.length < 50 && !val.includes('Trang chủ')) {
          userDisplayName = val
        }
      }
    })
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
  const avatarEl = $(
    '.user-avatar img, .UserAvatar img, .profile-header img, img[alt*="avatar"], img[alt*="Ảnh đại diện"], .header-user-avatar img, img.avatar'
  ).first()
  let avatarSrc = avatarEl.attr('src') || avatarEl.attr('data-src')

  if (!avatarSrc) {
    $('img').each((_, el) => {
      const src = $(el).attr('src') || ''
      if (!avatarSrc && (src.includes('googleusercontent.com') || src.includes('avatar') || src.includes('/uploads/user'))) {
        avatarSrc = src
      }
    })
  }

  if (avatarSrc) {
    userAvatarUrl = avatarSrc.startsWith('/') ? `${baseUrl}${avatarSrc}` : avatarSrc
  }

  // 4. Joined date (e.g. "Tham gia 10/2024")
  $('span, p, small, div').each((_, el) => {
    const text = $(el).text().trim()
    if (!joinedDate && text.includes('Tham gia ') && text.length < 40) {
      joinedDate = text
    }
  })

  // 5. User ID (if present in form or data-user-id)
  const idInput = $('input[name="user_id"], input[name="id"], [data-user-id]').first()
  const idVal = idInput.val() || idInput.attr('data-user-id')
  if (idVal) userId = String(idVal).trim()

  return {
    userDisplayName,
    username,
    userAvatarUrl,
    joinedDate,
    userId
  }
}


