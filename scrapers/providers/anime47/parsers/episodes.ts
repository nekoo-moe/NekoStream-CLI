import * as cheerio from 'cheerio'
import type { Episode } from '../../../base'
import { absolutizeUrl } from '../../../html-utils'
import { extractInitialState, parseEpisodeLinksFromHtml } from './cards'
import { getDetailData } from './detail'

export function parseEpisodesFromApi(
  data: any,
  animeId: string,
  baseUrl: string
): Episode[] {
  const episodes: Episode[] = []

  // Parse teams -> groups -> episodes structure
  if (Array.isArray(data?.teams)) {
    for (const team of data.teams) {
      if (Array.isArray(team.groups)) {
        for (const group of team.groups) {
          if (Array.isArray(group.episodes)) {
            for (const ep of group.episodes) {
              let number = Number(ep.number || ep.episodeNumber || 0)
              const link = String(ep.link || '')
              if (!number || isNaN(number)) {
                number =
                  episodes.length > 0 ? Math.max(...episodes.map(e => e.number)) + 1 : 1
              }
              if (link) {
                const absLink = absolutizeUrl(link, baseUrl)
                episodes.push({
                  id: absLink,
                  animeId,
                  number,
                  title: String(ep.title || `Tập ${number}`),
                  source: 'anime47',
                  href: absLink
                } as Episode & { href?: string })
              }
            }
          }
        }
      }
    }
  } else if (Array.isArray(data?.data) && typeof data.data[0] === 'object') {
    // Fallback for simple data array format
    for (const ep of data.data) {
      let number = Number(ep.name || ep.number || ep.episodeNumber || 0)
      if (!number || isNaN(number)) {
        number = episodes.length > 0 ? Math.max(...episodes.map(e => e.number)) + 1 : 1
      }
      const absLink = absolutizeUrl(`/xem/${animeId}/ep-${number}-${ep.id}`, baseUrl)
      episodes.push({
        id: absLink,
        animeId,
        number,
        title: String(`Tập ${number}`),
        source: 'anime47',
        href: absLink
      })
    }
  }

  return deduplicateAndSortEpisodes(episodes)
}

export function parseEpisodesFromHtml(
  detailHtml: string,
  animeId: string,
  baseUrl: string,
  watchHtml?: string
): Episode[] {
  const detailData = getDetailData(extractInitialState(detailHtml))
  const episodes: Episode[] = []

  if (detailData?.latestEpisodes && typeof detailData.latestEpisodes === 'object') {
    Object.values(detailData.latestEpisodes).forEach((ep: any) => {
      const link = absolutizeUrl(String(ep?.link || ''), baseUrl)
      let number = Number(ep?.episodeNumber || ep?.title || 0)
      if (!link) return
      if (!number || isNaN(number)) {
        number = episodes.length > 0 ? Math.max(...episodes.map(e => e.number)) + 1 : 1
      }
      episodes.push({
        id: link,
        animeId,
        number,
        title: String(ep?.title || `Tập ${number}`),
        source: 'anime47',
        href: link
      } as Episode & { href?: string })
    })
  }

  if (watchHtml) {
    const $w = cheerio.load(watchHtml)
    $w('script[type="application/ld+json"]').each((_, el) => {
      try {
        const data = JSON.parse($w(el).html() || '[]')
        const arr = Array.isArray(data) ? data : [data]
        arr.forEach((item: any) => {
          if (
            item['@type'] === 'TVEpisode' ||
            item['@type'] === 'VideoObject' ||
            (item.episodeNumber && item.url)
          ) {
            const number = Number(item.episodeNumber || item.name || 0)
            if (!number || isNaN(number)) return
            const absLink = absolutizeUrl(item.url || '', baseUrl)
            episodes.push({
              id: absLink,
              animeId,
              number,
              title: `Tập ${number}`,
              source: 'anime47',
              href: absLink
            })
          }
        })
      } catch {}
    })

    if (episodes.length < 8) {
      episodes.push(...parseEpisodeLinksFromHtml(watchHtml, animeId, baseUrl))
    }
  }

  if (episodes.length === 0) {
    episodes.push(...parseEpisodeLinksFromHtml(detailHtml, animeId, baseUrl))
  }

  return deduplicateAndSortEpisodes(episodes)
}

function deduplicateAndSortEpisodes(episodes: Episode[]): Episode[] {
  const dedupByNumber = new Map<number, Episode>()
  for (const ep of episodes) {
    if (!dedupByNumber.has(ep.number)) {
      dedupByNumber.set(ep.number, ep)
    }
  }
  return Array.from(dedupByNumber.values()).sort((a, b) => a.number - b.number)
}

