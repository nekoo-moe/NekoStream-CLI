import chalk from 'chalk'
import prompts, { type PromptChoice } from '../../prompts-wrapper'
import { getProvider } from '../../providers'
import {
  PROVIDER_IDS,
  isAccountProviderId,
  isHomeListAction,
  type Anime47ListAction,
  type HomeAction,
  type HomeListAction,
  type ProviderId,
} from '../../provider-types'
import {
  clearScreen,
  getVersion,
  printEmpty,
  printGoodbye,
  printLogo,
  printStatusBadge,
  setScreenRepaint,
} from '../../ui'
import { glyphs, palette } from '../theme'
import { loadSettings } from '../../storage'
import { clearDiscordPresence, setBrowsingPresence } from '../../discord'
import { debugTrace } from '../../logger'
import { getAuthStatus, logoutProvider, type ProviderAuthStatus } from '../../scrapers/auth-service'
import { NOTICE_DELAY_MS, CONFIRM_DELAY_MS, sleep, warnIfDeprecatedProvider, withSpinner } from '../feedback'
import { showAnimeList } from '../flows/anime-flow'
import { openProviderList, type ProviderListRequest } from '../flows/provider-lists'
import { loginToProvider } from '../flows/auth-flow'
import { showHistoryMenu } from './history-menu'
import { showSettingsMenu } from './settings-menu'
import { startWebServer, openBrowser, type WebServerInstance } from '../web-server'
import { launchDesktopApp } from '../../player'

let activeWebServer: WebServerInstance | null = null

const HOME_LIST_TITLES: Record<HomeListAction, string> = {
  favorites: 'Hộp phim',
  history_provider: 'Lịch sử',
  watching: 'Đang xem',
  completed: 'Hoàn thành',
  plan_to_watch: 'Dự định xem',
  notifications: 'Thông báo',
}

/** AnimeHay has no account features, so it reports a permanently anonymous status. */
function anonymousStatus(provider: ProviderId): ProviderAuthStatus {
  return {
    provider: provider as ProviderAuthStatus['provider'],
    loggedIn: false,
    cookieCount: 0,
    hasAuthLikeCookie: false,
    userDisplayName: undefined,
  }
}

function resolveAuthStatus(provider: ProviderId): ProviderAuthStatus {
  return isAccountProviderId(provider) ? getAuthStatus(provider) : anonymousStatus(provider)
}

function homeListRequest(action: HomeListAction): ProviderListRequest {
  if (action === 'notifications') return { kind: 'notifications' }
  const listType: Anime47ListAction = action === 'history_provider' ? 'history' : action
  return { kind: 'list', listType }
}

function accountChoices(provider: ProviderId, status: ProviderAuthStatus): PromptChoice<HomeAction>[] {
  if (!isAccountProviderId(provider)) return []

  if (!status.loggedIn) {
    const label = provider === 'anime47' ? 'đăng nhập anime47' : 'đăng nhập animevietsub'
    return [{ title: label, value: 'login', description: 'đăng nhập tài khoản provider' }]
  }

  const listActions: HomeListAction[] =
    provider === 'anime47'
      ? ['favorites', 'history_provider', 'watching', 'completed', 'plan_to_watch', 'notifications']
      : ['favorites', 'history_provider', 'notifications']

  return [
    ...listActions.map((action) => ({
      title:
        action === 'favorites' && provider === 'anime47'
          ? 'hộp phim / yêu thích'
          : HOME_LIST_TITLES[action].toLowerCase(),
      value: action as HomeAction,
    })),
    { title: 'đăng xuất', value: 'logout', description: 'đăng xuất khỏi provider' },
  ]
}

function homeChoices(provider: ProviderId, status: ProviderAuthStatus): PromptChoice<HomeAction>[] {
  const username = status.loggedIn ? status.userDisplayName || 'member' : 'khách'

  return [
    { separator: 'khám phá' },
    { title: 'tìm anime', value: 'search', description: 'tìm kiếm theo tên phim' },
    { title: 'đang thịnh hành', value: 'trending', description: 'danh sách nổi bật từ provider' },
    { title: 'mới cập nhật', value: 'latest', description: 'các tập vừa được cập nhật' },
    { separator: `tài khoản · ${username}` },
    ...accountChoices(provider, status),
    { separator: 'hệ thống' },
    { title: 'mở ứng dụng desktop', value: 'open_desktop', description: 'cửa sổ xem phim native app' },
    { title: 'mở giao diện web', value: 'open_web', description: 'xem phim trên trình duyệt' },
    { title: 'tiếp tục xem', value: 'history', description: 'lịch sử xem phim local' },
    { title: 'cài đặt hệ thống', value: 'settings', description: 'tùy chỉnh hệ thống & domain' },
    { title: 'đổi provider', value: 'change_provider', description: 'chuyển nguồn phim khác' },
    { title: 'thoát', value: 'exit' },
  ]
}

function renderHome(provider: ProviderId, status: ProviderAuthStatus): void {
  // Prompts repaint the whole screen on terminal resize through this hook,
  // so the logo and statusline recenter together with the dialog.
  setScreenRepaint(() => renderHome(provider, status))
  clearScreen()
  printLogo()

  // Statusline: state dot, provider, identity, version — a terminal statusbar,
  // not a row of badges.
  const dot = status.loggedIn ? chalk.hex(palette.green)(glyphs.bullet) : chalk.hex(palette.subtle)(glyphs.empty)
  const providerName = chalk.hex(palette.text).bold(provider)
  const user = status.loggedIn
    ? chalk.hex(palette.soft)(status.userDisplayName || 'member')
    : chalk.hex(palette.muted)('chưa đăng nhập')
  const version = chalk.hex(palette.subtle)(`v${getVersion()}`)
  const sep = chalk.hex(palette.border)('  ·  ')

  printStatusBadge(`${dot} ${providerName}${sep}${user}${sep}${version}`)
  debugTrace('home rendered', { provider, loggedIn: status.loggedIn })
}

async function runSearch(provider: ProviderId): Promise<void> {
  const { keyword } = await prompts<'keyword', string>({
    type: 'text',
    name: 'keyword',
    message: 'nhập tên anime cần tìm (esc: quay lại)',
  })
  if (!keyword) return

  const results = await withSpinner(
    `đang tìm "${keyword}" trên ${provider}...`,
    'tìm kiếm thất bại',
    () => getProvider(provider).search(keyword)
  )
  if (results === undefined) return

  if (results.length === 0) {
    printEmpty('không tìm thấy kết quả phù hợp.')
    await sleep(NOTICE_DELAY_MS)
    return
  }

  setBrowsingPresence(`Đang Tìm kiếm: ${keyword}`, provider, 'Tìm kiếm')
  await showAnimeList(provider, `Kết quả tìm kiếm: ${keyword}`, results)
}

async function runHomeRail(provider: ProviderId, rail: 'trending' | 'latest'): Promise<void> {
  const label = rail === 'trending' ? 'thịnh hành' : 'mới cập nhật'

  const results = await withSpinner(
    `đang tải danh sách ${label}...`,
    `không tải được danh sách ${label}`,
    () => getProvider(provider).getHomeCards(rail)
  )
  if (results === undefined) return

  if (results.length === 0) {
    printEmpty(`provider này chưa có danh sách ${label}.`)
    await sleep(NOTICE_DELAY_MS)
    return
  }

  const title = rail === 'trending' ? 'Đang thịnh hành' : 'Mới cập nhật'
  setBrowsingPresence(
    `Đang Xem ${rail === 'trending' ? 'Xu hướng' : 'Cập nhật gần đây'}`,
    provider,
    title
  )
  await showAnimeList(provider, title, results)
}

async function changeProvider(current: ProviderId): Promise<ProviderId> {
  const { newProvider } = await prompts<'newProvider', ProviderId>({
    type: 'select',
    name: 'newProvider',
    message: 'chọn provider',
    choices: PROVIDER_IDS.map((name) => ({ title: name, value: name })),
  })
  if (newProvider) {
    await warnIfDeprecatedProvider(newProvider)
  }
  return newProvider ?? current
}

function exitApplication(): never {
  clearScreen()
  clearDiscordPresence()
  printGoodbye()
  process.exit(0)
}

/** The main home loop. Runs until the user chooses to exit. */
export async function showHomeMenu(): Promise<void> {
  let currentProvider = loadSettings().defaultProvider

  while (true) {
    setBrowsingPresence('Đang lướt Menu Chính')

    const status = resolveAuthStatus(currentProvider)
    renderHome(currentProvider, status)

    const { action } = await prompts<'action', HomeAction>({
      type: 'select',
      name: 'action',
      message: 'trang chủ',
      choices: homeChoices(currentProvider, status),
    })

    if (!action || action === 'exit') exitApplication()

    if (isHomeListAction(action)) {
      if (isAccountProviderId(currentProvider)) {
        const request = homeListRequest(action)
        await openProviderList(currentProvider, request, HOME_LIST_TITLES[action])
      }
      continue
    }

    switch (action) {
      case 'login':
        if (isAccountProviderId(currentProvider)) await loginToProvider(currentProvider)
        break

      case 'logout':
        if (isAccountProviderId(currentProvider)) logoutProvider(currentProvider)
        console.log(`\n${chalk.hex(palette.yellow)('đã đăng xuất.')}`)
        await sleep(CONFIRM_DELAY_MS)
        break

      case 'search':
        await runSearch(currentProvider)
        break

      case 'trending':
      case 'latest':
        await runHomeRail(currentProvider, action)
        break

      case 'history':
        await showHistoryMenu()
        break

      case 'settings':
        await showSettingsMenu()
        // The default provider may have changed inside the settings menu.
        currentProvider = loadSettings().defaultProvider
        break

      case 'change_provider':
        currentProvider = await changeProvider(currentProvider)
        break

      case 'open_desktop':
        console.log(
          `\n${chalk.hex(palette.accent)(glyphs.star)} ${chalk.hex(palette.soft)('desktop — đang mở ứng dụng native...')}`
        )
        await launchDesktopApp().catch((err) => {
          console.error(`\n${chalk.hex(palette.red)('không thể mở ứng dụng desktop:')}`, err.message)
        })
        break

      case 'open_web':
        if (!activeWebServer) {
          activeWebServer = await startWebServer()
        }
        openBrowser(activeWebServer.url)
        console.log(
          `\n${chalk.hex(palette.accent)(glyphs.star)} ${chalk.hex(palette.soft)('web — giao diện chạy tại')} ${chalk.hex(palette.primary).bold.underline(activeWebServer.url)}`
        )
        console.log(
          `${chalk.hex(palette.subtle)('trình duyệt đã được mở. nhấn enter để quay lại menu chính...\n')}`
        )
        await prompts({ type: 'text', name: 'pressEnter', message: 'nhấn enter để tiếp tục' })
        break
    }
  }
}
