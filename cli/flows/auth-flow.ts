import chalk from 'chalk'
import type { AccountProviderId } from '../../provider-types'
import {
  loginAnime47Interactive,
  loginAnimeVietsubInteractive,
} from '../../scrapers/auth-service'
import { printSuccess } from '../../ui'
import { NOTICE_DELAY_MS, formatError, sleep } from '../feedback'
import { palette } from '../theme'

/**
 * Run the interactive browser login for a provider and report the outcome.
 * Returns whether the session was established.
 */
export async function loginToProvider(provider: AccountProviderId): Promise<boolean> {
  try {
    const status =
      provider === 'animevietsub'
        ? await loginAnimeVietsubInteractive()
        : await loginAnime47Interactive()

    printSuccess('đăng nhập thành công!')
    if (status.userDisplayName) {
      console.log(chalk.hex(palette.cyan)(`   xin chào, ${status.userDisplayName}!`))
    }
    await sleep(NOTICE_DELAY_MS)
    return true
  } catch (error) {
    // A cancelled login surfaces as a Playwright timeout, which deserves a
    // clearer message than the raw error text.
    if (error instanceof Error && error.name === 'TimeoutError') {
      console.log(chalk.hex(palette.red)('\nđăng nhập thất bại/đã hủy: hết thời gian chờ (timeout).'))
    } else {
      console.log(chalk.hex(palette.red)(`\nđăng nhập thất bại: ${formatError(error)}`))
    }
    await sleep(NOTICE_DELAY_MS)
    return false
  }
}
