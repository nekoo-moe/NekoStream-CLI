import * as cheerio from 'cheerio'
import type { VideoServer } from '../../../base'

export function formatServerName(nameOrSource?: string, url?: string): string {
  const value = `${nameOrSource || ''} ${url || ''}`.toLowerCase()
  if (value.includes('du') || value.includes('googleapiscdn') || value.includes('storage.')) {
    return 'DU (Dự phòng • Tốc độ trung bình)'
  }
  if (value.includes('hdx') || value.includes('hydrax') || value.includes('abyss') || value.includes('playhydrax')) {
    return 'HDX (Khuyên dùng • Tốc độ cao • Không quảng cáo)'
  }
  return nameOrSource?.trim() || 'Server'
}

export function sortVideoServers(servers: VideoServer[]): VideoServer[] {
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
export function parseServersFromBackupHtml(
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
export function parseServersFromWatchHtml(html: string): VideoServer[] {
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

