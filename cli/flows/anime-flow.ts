import chalk from 'chalk'
import prompts, { type PromptChoice } from '../../prompts-wrapper'
import { getProvider } from '../../providers'
import type { ProviderId } from '../../provider-types'
import { launchPlayer } from '../../player'
import {
  clearScreen,
  drawAnimeCard,
  drawAnimeInfoCard,
  printBanner,
  printEmpty,
  printSuccess,
  setScreenRepaint,
} from '../../ui'
import { saveHistoryEntry } from '../../storage'
import { setBrowsingPresence, setWatchingPresence } from '../../discord'
import { palette } from '../theme'
import type {
  AnimeDetail,
  AnimeSearchResult,
  Episode,
  StreamInfo,
  VideoServer,
} from '../../scrapers/base'
import type { UserDataItem } from '../../scrapers/auth-service'
import {
  NOTICE_DELAY_MS,
  flushStdin,
  reportEmpty,
  reportFailure,
  sleep,
  withSpinner,
} from '../feedback'

const USER_LIST_PAGE_SIZE = 20

function episodeLabel(episode: Episode): string {
  return episode.title || `Episode ${episode.number}`
}

function singleLine(value: string): string {
  return value.replace(/\r?\n|\r/g, ' ').trim()
}

/** Placeholder detail used when a provider cannot serve its detail page. */
function fallbackDetail(
  providerName: ProviderId,
  animeId: string,
  episodes: Episode[]
): AnimeDetail {
  const firstTitle = episodes.length > 0 ? episodes[0].title : undefined
  return {
    id: animeId,
    source: providerName,
    title: firstTitle ? firstTitle.split(' - ')[0] : animeId,
    genres: [],
  }
}

async function selectEpisode(
  anime: AnimeDetail,
  episodes: Episode[]
): Promise<Episode | undefined> {
  setScreenRepaint(() => {
    clearScreen()
    printBanner(`provider: ${anime.source}`, anime.title)
    drawAnimeCard(anime)
  })
  clearScreen()
  printBanner(`provider: ${anime.source}`, anime.title)
  drawAnimeCard(anime)

  flushStdin()

  const choices: PromptChoice<Episode>[] = episodes.map((episode, index) => ({
    title: `${String(index + 1).padStart(2)}. ${singleLine(episodeLabel(episode))}`,
    value: episode,
  }))

  const { episode } = await prompts<'episode', Episode>({
    type: 'grid',
    name: 'episode',
    message: 'chọn tập phim (esc: quay lại)',
    choices,
  })

  return episode
}

async function selectServer(
  providerName: ProviderId,
  servers: VideoServer[]
): Promise<VideoServer | undefined> {
  const { server } = await prompts<'server', VideoServer>({
    type: 'select',
    name: 'server',
    message: 'chọn server phát (esc: quay lại)',
    choices: servers.map((entry, index) => {
      const quality = chalk.hex(palette.subtle)(`[${entry.quality || 'auto'}]`)
      const detail =
        providerName === 'animevietsub'
          ? quality
          : chalk.hex(palette.subtle)(`[${entry.quality || 'auto'}] (${entry.type || 'stream'})`)

      return {
        title: `${index + 1}. ${entry.name}`,
        description: detail,
        value: entry,
      }
    }),
  })

  return server
}

async function playEpisode(
  providerName: ProviderId,
  anime: AnimeDetail,
  episode: Episode,
  streamInfo: StreamInfo
): Promise<void> {
  printSuccess('\nSẵn sàng phát. Đang mở player...')

  saveHistoryEntry({
    provider: providerName,
    animeId: anime.id,
    animeTitle: anime.title,
    episodeId: episode.id,
    episodeTitle: episodeLabel(episode),
  })

  try {
    setWatchingPresence(anime.title, episodeLabel(episode), providerName)
    await launchPlayer(streamInfo)
    setBrowsingPresence('Đang xem thông tin phim', providerName, 'Thông tin Phim', anime.title)
    printSuccess('\nTrình phát đã đóng.')
    await sleep(500)
  } catch (error) {
    // Closing the player window (non-zero exit) lands here too — hand
    // presence back to browsing so it never sticks on "watching".
    setBrowsingPresence('Đang xem thông tin phim', providerName, 'Thông tin Phim', anime.title)
    await reportFailure('lỗi player', error)
  }
}

/**
 * Server selection and playback for one episode. Returns when the user backs
 * out or a playback attempt finishes.
 */
async function runEpisodeSession(
  providerName: ProviderId,
  anime: AnimeDetail,
  episode: Episode
): Promise<void> {
  const provider = getProvider(providerName)

  while (true) {
    setScreenRepaint(() => {
      clearScreen()
      printBanner('chọn server', anime.title)
      drawAnimeInfoCard(anime, episodeLabel(episode))
    })
    clearScreen()
    printBanner('chọn server', anime.title)
    drawAnimeInfoCard(anime, episodeLabel(episode))

    const servers = await withSpinner(
      'đang tải server phát...',
      'không tải được server phát',
      () => provider.getVideoServers(episode.href || episode.id)
    )
    if (servers === undefined) return
    if (servers.length === 0) {
      await reportEmpty('không tìm thấy server phát cho tập này.')
      return
    }

    const server = await selectServer(providerName, servers)
    if (!server) return

    const streamInfo = await withSpinner('đang lấy stream url...', 'không lấy được stream', () =>
      provider.extractStreamUrl(server)
    )
    if (streamInfo === undefined) continue
    if (!streamInfo || !streamInfo.url) {
      await reportEmpty('không lấy được stream url.')
      continue
    }

    await playEpisode(providerName, anime, episode, streamInfo)
    return
  }
}

/** Detail view for one anime: browse episodes, pick a server, and play. */
export async function openAnimeMenu(providerName: ProviderId, animeId: string): Promise<void> {
  setBrowsingPresence('Đang tải thông tin phim', providerName, 'Tải dữ liệu')
  const provider = getProvider(providerName)

  const data = await withSpinner(
    'đang tải thông tin phim và danh sách tập...',
    'không tải được danh sách tập',
    async () => {
      const episodesPromise = provider.getEpisodes(animeId)


      const detailPromise = provider.getAnimeDetail
        ? provider.getAnimeDetail(animeId).catch(() => null)
        : Promise.resolve(null)
      return Promise.all([episodesPromise, detailPromise])
    }
  )
  if (!data) return
  const [episodes, anime] = data

  if (episodes.length === 0) {
    printEmpty('không tìm thấy tập phim nào.')
    await sleep(NOTICE_DELAY_MS)
    return
  }

  const detail = anime ?? fallbackDetail(providerName, animeId, episodes)

  while (true) {
    setBrowsingPresence(
      'Đang xem thông tin phim',
      providerName,
      'Thông tin Phim',
      detail.title
    )

    const episode = await selectEpisode(detail, episodes)
    if (!episode) return

    await runEpisodeSession(providerName, detail, episode)
  }
}

/** Searchable list of anime cards from search results or home rails. */
export async function showAnimeList(
  providerName: ProviderId,
  title: string,
  list: AnimeSearchResult[]
): Promise<void> {
  setBrowsingPresence(`Danh sách: ${title}`, providerName, title)

  while (true) {
    setScreenRepaint(() => {
      clearScreen()
      printBanner(`provider: ${providerName}`, title)
    })
    clearScreen()
    printBanner(`provider: ${providerName}`, title)

    flushStdin()

    const { animeId } = await prompts<'animeId', string>({
      type: 'search',
      name: 'animeId',
      message: 'chọn anime (esc: quay lại)',
      pageSize: 15,
      choices: list.map((anime, index) => {
        const meta = singleLine(anime.status || anime.year?.toString() || '')
        return {
          title: `${String(index + 1).padStart(2)}. ${singleLine(anime.title)}`,
          description: meta,


          value: anime.id,
        }
      }),
    })

    if (!animeId) return

    await openAnimeMenu(providerName, animeId)
  }
}

/** Paginated list of a signed-in user's saved anime, selectable for playback. */
export async function showUserDataList(
  title: string,
  items: UserDataItem[],
  providerName: ProviderId
): Promise<void> {
  setBrowsingPresence(`Đang xem ${title}`, providerName, title)

  if (items.length === 0) {
    printEmpty('danh sách đang trống.')
    await sleep(1500)
    return
  }

  let offset = 0

  while (true) {
    setScreenRepaint(() => {
      clearScreen()
      printBanner(title, `${items.length} anime`)
    })
    clearScreen()
    printBanner(title, `${items.length} anime`)

    const page = items.slice(offset, offset + USER_LIST_PAGE_SIZE)
    const choices: PromptChoice<string>[] = page.map((item, index) => {
      const episode = item.episodeNumber ? chalk.hex(palette.subtle)(` [tập ${item.episodeNumber}]`) : ''
      const status = item.status ? chalk.hex(palette.cyan)(` (${item.status})`) : ''
      return {
        title: `${String(offset + index + 1).padStart(3)}. ${item.title}${episode}${status}`,
        value: item.animeId,
      }
    })

    const remaining = items.length - offset - USER_LIST_PAGE_SIZE
    if (remaining > 0) {
      choices.push({ title: chalk.hex(palette.yellow)(`▼ xem thêm (${remaining} còn lại)`), value: '__next__' })
    }
    if (offset > 0) {
      choices.push({ title: chalk.hex(palette.yellow)('▲ trang trước'), value: '__prev__' })
    }
    choices.push({ title: chalk.hex(palette.subtle)('← quay lại'), value: '__back__' })

    const { animeId } = await prompts<'animeId', string>({
      type: 'search',
      name: 'animeId',
      message: 'chọn anime để xem (esc: quay lại)',
      pageSize: USER_LIST_PAGE_SIZE,
      choices,
    })

    if (!animeId || animeId === '__back__') return
    if (animeId === '__next__') {
      offset = Math.min(offset + USER_LIST_PAGE_SIZE, items.length - 1)
      continue
    }
    if (animeId === '__prev__') {
      offset = Math.max(0, offset - USER_LIST_PAGE_SIZE)
      continue
    }

    await openAnimeMenu(providerName, animeId)
  }
}
