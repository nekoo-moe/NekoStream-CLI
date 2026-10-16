import * as cheerio from 'cheerio'
import type { Episode } from '../../../base'
import { decodeHtml } from '../../../html-utils'
import { parseIdFromUrl } from './cards'

export function parseEpisodes(html: string, animeId: string): Episode[] {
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
