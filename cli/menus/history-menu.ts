
import prompts, { type PromptChoice } from '../../prompts-wrapper'
import { clearScreen, printBanner, printEmpty, printSuccess, setScreenRepaint } from '../../ui'
import { clearHistory, loadHistory } from '../../storage'
import { setBrowsingPresence } from '../../discord'
import { CONFIRM_DELAY_MS, NOTICE_DELAY_MS, sleep } from '../feedback'
import { openAnimeMenu } from '../flows/anime-flow'

const ACTION_CLEAR = -2
const ACTION_BACK = -1

async function confirmClearHistory(): Promise<void> {
  const { confirm } = await prompts<'confirm', boolean>({
    type: 'confirm',
    name: 'confirm',
    message: 'bạn có chắc muốn xóa toàn bộ lịch sử?',
  })

  if (!confirm) return

  clearHistory()
  printSuccess('Đã xóa lịch sử.')
  await sleep(CONFIRM_DELAY_MS)
}

/** Local watch history, newest first, selectable to resume playback. */
export async function showHistoryMenu(): Promise<void> {
  setBrowsingPresence('Đang xem Lịch Sử', undefined, 'Lịch sử Toàn cục')

  while (true) {
    setScreenRepaint(() => {
      clearScreen()
      printBanner('tiếp tục xem', 'mở lại bộ phim bạn xem gần đây')
    })
    clearScreen()
    printBanner('tiếp tục xem', 'mở lại bộ phim bạn xem gần đây')

    const history = loadHistory()

    if (history.length === 0) {
      printEmpty('lịch sử xem đang trống.')
      await sleep(NOTICE_DELAY_MS)
      return
    }

    const choices: PromptChoice<number>[] = [{ separator: 'lịch sử local' }]
    history.forEach((item, index) => {
      choices.push({
        title: `${item.animeTitle} · ${item.episodeTitle}`,
        description: `${item.provider} · ${new Date(item.timestamp).toLocaleDateString()}`,
        value: index,
      })
    })

    choices.push({ title: 'xóa toàn bộ lịch sử', description: 'xóa sạch lịch sử local', value: ACTION_CLEAR })
    choices.push({ title: 'quay lại', description: '', value: ACTION_BACK })

    const { selectedIndex } = await prompts<'selectedIndex', number>({
      type: 'select',
      name: 'selectedIndex',
      message: 'chọn tập muốn xem tiếp (esc: quay lại)',
      choices,
    })

    if (selectedIndex === undefined || selectedIndex === ACTION_BACK) return

    if (selectedIndex === ACTION_CLEAR) {
      await confirmClearHistory()
      continue
    }

    const item = history[selectedIndex]
    await openAnimeMenu(item.provider, item.animeId)
  }
}
