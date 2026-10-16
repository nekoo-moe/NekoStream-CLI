import * as cheerio from 'cheerio'
import type { DailySchedule, AnimeSearchResult } from '../../../base'
import { extractCardData } from './cards'

export function parseSchedule(html: string, baseUrl: string): DailySchedule[] {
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
