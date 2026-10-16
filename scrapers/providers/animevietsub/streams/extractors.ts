import type { StreamInfo, VideoServer } from '../../../base'
import { getCrawler } from '../../../crawler'
import { extractVideoFromJS, fetchM3U8 } from '../../../interceptor'
import { isAdUrl } from '../../../adblock-policy'

export interface ExtractorContext {
  baseUrl: string
  buildRequestHeaders: (extraHeaders?: Record<string, string>) => Record<string, string>
  userProfile?: { ua: string }
}

export function toMediaProxyUrl(sourceUrl: string, referer: string): string {
  const query = new URLSearchParams({
    url: sourceUrl,
    referer
  })
  return `nekostream-media://proxy?${query.toString()}`
}

/**
 * Extract video from Abyss/Hydrax server (abyss.to / abysshost / playhydrax)
 */
export function extractFromAbyssServer(
  embedUrl: string,
  server: VideoServer & { referer?: string },
  defaultBaseUrl: string
): StreamInfo {
  try {
    const refererVal = server.referer || embedUrl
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
 * Extract video from DU server (storage.googleapiscdn.com)
 */
export async function extractFromDUServer(
  embedUrl: string,
  server: VideoServer,
  baseUrl: string
): Promise<StreamInfo | null> {
  const crawler = await getCrawler()
  const page = await crawler.newPage()

  try {
    const interceptedUrls: string[] = []

    page.on('response', async (response: import('playwright').Response) => {
      const url = response.url()
      const contentType = response.headers()['content-type'] || ''

      if (
        url.includes('.m3u8') ||
        url.includes('.mp4') ||
        url.includes('/playlist/') ||
        url.includes('/hls/') ||
        url.includes('/video/') ||
        contentType.includes('mpegurl') ||
        contentType.includes('video/')
      ) {
        interceptedUrls.push(url)
      }
    })

    await page.goto(embedUrl, {
      waitUntil: 'domcontentloaded',
      timeout: 30000
    })

    await page.waitForTimeout(3000)

    const jsUrls = await extractVideoFromJS(page)
    interceptedUrls.push(...jsUrls)

    try {
      await page.click('video, .play-button, [class*="play"]').catch(() => {})
      await page.waitForTimeout(2000)
    } catch {}

    const cleanUrls = interceptedUrls.filter(url => !isAdUrl(url))
    const m3u8Url = cleanUrls.find(url => url.includes('.m3u8'))
    const playlistUrl = cleanUrls.find(url => url.includes('/playlist/'))
    const mp4Url = cleanUrls.find(url => url.includes('.mp4'))
    const streamUrl = m3u8Url || playlistUrl || mp4Url

    if (streamUrl) {
      if (streamUrl.includes('/playlist/')) {
        return {
          url: embedUrl,
          type: 'iframe',
          quality: server.quality || 'FHD',
          headers: {
            'Referer': baseUrl,
            'Origin': baseUrl
          }
        }
      }
      if (streamUrl.includes('/chunks/')) {
        return {
          url: embedUrl,
          type: 'iframe',
          quality: server.quality || 'FHD',
          headers: {
            'Referer': baseUrl,
            'Origin': baseUrl
          }
        }
      }

      if (streamUrl.includes('.m3u8')) {
        const finalM3u8 = toMediaProxyUrl(streamUrl, embedUrl)
        const playlist = await fetchM3U8(streamUrl, { Referer: embedUrl })
        if (playlist && playlist.qualities.length > 0) {
          return {
            url: finalM3u8,
            type: 'hls',
            quality: playlist.qualities[0].quality,
            headers: {
              'Referer': embedUrl,
              'Origin': new URL(embedUrl).origin
            }
          }
        }
      }

      return {
        url:
          streamUrl.includes('storage.googleapis') || streamUrl.includes('/chunks/')
            ? toMediaProxyUrl(streamUrl, embedUrl)
            : streamUrl,
        type: streamUrl.includes('.m3u8') ? 'hls' : 'mp4',
        quality: server.quality || 'FHD',
        headers: {
          'Referer': embedUrl,
          'Origin': new URL(embedUrl).origin
        }
      }
    }

    return {
      url: embedUrl,
      type: 'iframe',
      quality: server.quality || 'HD',
      headers: {
        'Referer': baseUrl,
        'Origin': baseUrl
      }
    }
  } finally {
    await page.close()
  }
}

/**
 * Generic Playwright-based extraction
 */
export async function extractWithPlaywright(
  embedUrl: string,
  server: VideoServer
): Promise<StreamInfo | null> {
  const crawler = await getCrawler()
  const page = await crawler.newPage()

  try {
    const interceptedUrls: string[] = []

    page.on('response', async (response: import('playwright').Response) => {
      const url = response.url()
      if (url.includes('.m3u8') || url.includes('.mp4') || url.includes('/hls/')) {
        interceptedUrls.push(url)
      }
    })

    await page.goto(embedUrl, {
      waitUntil: 'domcontentloaded',
      timeout: 30000
    })

    await page.waitForTimeout(3000)

    const jsUrls = await extractVideoFromJS(page)
    interceptedUrls.push(...jsUrls)

    try {
      await page.click('.play-button, [class*="play"], button:has-text("Play")').catch(() => {})
      await page.waitForTimeout(2000)
    } catch {}

    const cleanUrls = interceptedUrls.filter(url => !isAdUrl(url))
    const m3u8Url = cleanUrls.find(url => url.includes('.m3u8'))
    const mp4Url = cleanUrls.find(url => url.includes('.mp4'))
    const streamUrl = m3u8Url || mp4Url

    if (streamUrl) {
      if (streamUrl.includes('.m3u8')) {
        const finalM3u8 = toMediaProxyUrl(streamUrl, embedUrl)
        const playlist = await fetchM3U8(streamUrl, { Referer: embedUrl })
        if (playlist && playlist.qualities.length > 0) {
          return {
            url: finalM3u8,
            type: 'hls',
            quality: playlist.qualities[0].quality,
            headers: {
              'Referer': embedUrl,
              'Origin': new URL(embedUrl).origin
            }
          }
        }
      }

      return {
        url:
          streamUrl.includes('storage.googleapis') || streamUrl.includes('/chunks/')
            ? toMediaProxyUrl(streamUrl, embedUrl)
            : streamUrl,
        type: streamUrl.includes('.m3u8') ? 'hls' : 'mp4',
        quality: server.quality || 'HD',
        headers: {
          'Referer': embedUrl,
          'Origin': new URL(embedUrl).origin
        }
      }
    }

    return null
  } finally {
    await page.close()
  }
}

/**
 * Extract video using API type (data-hash)
 */
export async function extractFromAPIServer(
  hash: string,
  server: VideoServer,
  context: ExtractorContext
): Promise<StreamInfo | null> {
  try {
    let bodyParams = ''
    let refererUrl = context.baseUrl + '/'
    if (hash.includes('link=') && hash.includes('play=')) {
      bodyParams = hash + '&backuplinks=1'
      const parsed = new URLSearchParams(hash)
      if (parsed.has('referer')) {
        refererUrl = parsed.get('referer') || refererUrl
      }
    } else {
      bodyParams = `link=${encodeURIComponent(hash)}&play=${encodeURIComponent(server.type || 'api')}&id=0&backuplinks=1`
    }

    const response = await fetch(`${context.baseUrl}/ajax/player`, {
      method: 'POST',
      headers: context.buildRequestHeaders({
        'Content-Type': 'application/x-www-form-urlencoded',
        'X-Requested-With': 'XMLHttpRequest',
        'Referer': context.baseUrl + '/'
      }),
      body: bodyParams
    })

    if (response.ok) {
      const data = (await response.json()) as Record<string, string>
      if (data.link) {
        let link = data.link
        if (link.startsWith('//')) link = `https:${link}`

        if (link.includes('abyss') || link.includes('playhydrax') || link.includes('hydrax')) {
          const dummyServer = { ...server, embedUrl: link, referer: refererUrl }
          return extractFromAbyssServer(link, dummyServer, context.baseUrl)
        }

        if (link.includes('storage.googleapiscdn.com') || link.includes('storage.googleapis.com')) {
          const dummyServer = { ...server, embedUrl: link }
          return await extractFromDUServer(link, dummyServer, context.baseUrl)
        }

        return {
          url: link,
          type: link.includes('.m3u8') ? 'hls' : 'mp4',
          quality: server.quality || 'HD',
          headers: {
            'Referer': context.baseUrl,
            'Origin': context.baseUrl
          }
        }
      }
    }
  } catch (e) {
    console.error('API extraction failed:', e)
  }

  // Fallback to Playwright
  return extractWithPlaywright(hash, server)
}

/**
 * Main coordinator for AnimeVietsub stream extraction
 */
export async function extractAnimeVietsubStream(
  server: VideoServer,
  context: ExtractorContext
): Promise<StreamInfo | null> {
  let res: StreamInfo | null
  try {
    let embedUrl = server.embedUrl

    // If it's already a stream URL, return directly
    if (embedUrl.includes('.m3u8') || embedUrl.includes('.mp4') || embedUrl.includes('/playlist/')) {
      if (embedUrl.startsWith('//')) embedUrl = `https:${embedUrl}`
      const normalized = embedUrl.toLowerCase()
      const shouldProxy =
        normalized.includes('storage.googleapiscdn.com') ||
        normalized.includes('storage.googleapis.com') ||
        normalized.includes('/chunks/') ||
        normalized.includes('/playlist/')
      const finalUrl = shouldProxy ? toMediaProxyUrl(embedUrl, context.baseUrl) : embedUrl
      const inferredType: 'hls' | 'mp4' =
        embedUrl.includes('.m3u8') || embedUrl.includes('/playlist/') ? 'hls' : 'mp4'

      res = {
        url: finalUrl,
        type: inferredType,
        quality: server.quality || 'HD',
        headers: {
          'Referer': context.baseUrl,
          'Origin': context.baseUrl
        }
      }
    } else if (!embedUrl.startsWith('http') && !embedUrl.startsWith('//')) {
      // If it is an unresolved hash, use the AJAX API to resolve it first
      res = await extractFromAPIServer(embedUrl, server, context)
    } else {
      // Fix URL format
      if (!embedUrl.startsWith('http')) {
        embedUrl = embedUrl.startsWith('//') ? `https:${embedUrl}` : `https://${embedUrl}`
      }

      if (embedUrl.includes('storage.googleapiscdn.com') || server.type === 'iframe') {
        res = await extractFromDUServer(embedUrl, server, context.baseUrl)
      } else if (
        embedUrl.includes('abyss') ||
        embedUrl.includes('playhydrax') ||
        server.name.includes('HDX') ||
        server.name.includes('Hydrax')
      ) {
        res = extractFromAbyssServer(embedUrl, server, context.baseUrl)
      } else if (server.type === 'api') {
        res = await extractFromAPIServer(embedUrl, server, context)
      } else {
        res = await extractWithPlaywright(embedUrl, server)
      }
    }
  } catch (error) {
    console.error('AnimeVietsub extractStreamUrl error:', error)
    let fallbackUrl = server.embedUrl
    if (fallbackUrl.startsWith('//')) fallbackUrl = `https:${fallbackUrl}`
    if (!fallbackUrl.startsWith('http')) fallbackUrl = `https://${fallbackUrl}`
    res = {
      url: fallbackUrl,
      type: server.type === 'iframe' ? 'iframe' : 'hls',
      quality: server.quality || 'HD',
      headers: {
        'Referer': context.baseUrl,
        'Origin': context.baseUrl
      }
    }
  }

  if (res) {
    if (!res.headers) res.headers = {}
    if (context.userProfile?.ua) {
      res.headers['User-Agent'] = context.userProfile.ua
    }
  }

  return res
}

