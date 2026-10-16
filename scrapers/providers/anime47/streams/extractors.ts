import type { StreamInfo, VideoServer } from '../../../base'
import { absolutizeUrl } from '../../../html-utils'
import { loadAuthSession } from '../../../../storage'
import { fetchM3U8 } from '../../../interceptor'
import { interceptA47StreamUrl } from '../../../auth-service'

export function getAnime47VideoServers(episodeId: string, baseUrl: string): VideoServer[] {
  let relativePath = episodeId
  if (/^\d+$/.test(episodeId)) {
    relativePath = `/xem/ep-${episodeId}`
  }
  const episodeUrl = relativePath.startsWith('http')
    ? relativePath
    : absolutizeUrl(relativePath, baseUrl)

  return [
    {
      name: 'Watch Page (Iframe)',
      embedUrl: episodeUrl,
      quality: 'HD',
      type: 'iframe',
      source: 'anime47'
    }
  ]
}

export async function extractAnime47StreamUrl(
  server: VideoServer,
  baseUrl: string
): Promise<StreamInfo | null> {
  try {
    const url = absolutizeUrl(server.embedUrl || '', baseUrl)
    const lower = url.toLowerCase()

    if (server.type === 'iframe') {
      const session = loadAuthSession('anime47')
      let localStorageState = session?.localStorageState
      if (!localStorageState && session?.accessToken) {
        const anySession = session as any
        localStorageState = {
          access_token: session.accessToken,
          user:
            typeof anySession.user === 'object'
              ? JSON.stringify(anySession.user)
              : String(anySession.user || ''),
          token_expires_at: String(Date.now() + 3600 * 1000)
        }
      }
      return {
        url,
        type: 'iframe',
        quality: server.quality || 'HD',
        headers: { Referer: baseUrl, Origin: baseUrl },
        provider: 'anime47',
        localStorageState
      }
    }

    const looksLikeAnime47FileManifest = lower.includes('/file/')
    if (lower.includes('.m3u8') || (server.type === 'hls' && looksLikeAnime47FileManifest)) {
      if (looksLikeAnime47FileManifest) {
        const watchPageUrl = server.embedUrl || url
        const intercepted = await interceptA47StreamUrl(watchPageUrl)
        if (intercepted) {
          return {
            url: intercepted.url,
            type: intercepted.type,
            quality: server.quality || 'HD',
            headers: { Referer: intercepted.referer, Origin: intercepted.referer },
            provider: 'anime47'
          }
        }
      }

      // Fallback to direct fetch
      const playlist = await fetchM3U8(url, { Referer: baseUrl })
      return {
        url: playlist?.defaultUrl || url,
        type: 'hls',
        quality: server.quality || 'HD',
        headers: { Referer: baseUrl, Origin: baseUrl },
        qualities: playlist?.qualities,
        provider: 'anime47'
      }
    }

    if (lower.includes('.mp4')) {
      return {
        url,
        type: 'mp4',
        quality: server.quality || 'HD',
        headers: { Referer: baseUrl, Origin: baseUrl },
        provider: 'anime47'
      }
    }

    if (lower.includes('.mpd')) {
      return {
        url,
        type: 'dash',
        quality: server.quality || 'HD',
        headers: { Referer: baseUrl, Origin: baseUrl },
        provider: 'anime47'
      }
    }

    return {
      url,
      type: 'iframe',
      quality: server.quality || 'HD',
      headers: { Referer: baseUrl, Origin: baseUrl },
      provider: 'anime47'
    }
  } catch (error) {
    console.error('[Anime47] extractStreamUrl error:', error)
    return null
  }
}

