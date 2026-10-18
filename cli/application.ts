import chalk from 'chalk'
import { initDiscord } from '../discord'
import { debugLog } from '../logger'
import { ensureDataDir } from '../storage'
import { resolveProviderDomains } from './domain-startup'
import { showHomeMenu } from './menus/home-menu'
import { checkUpdate } from './update-check'
import { startWebServer, openBrowser } from './web-server'
import { launchDesktopApp } from '../player'

/**
 * Application entry point: bring up the runtime services, then hand control to
 * the home menu loop, which owns the interactive session until exit.
 *
 * Domain resolution runs after the update check — that one already exits the
 * process when a newer version exists, so there is no point probing first.
 */
export async function runApplication(): Promise<void> {
  ensureDataDir()
  await checkUpdate()
  await resolveProviderDomains()
  await initDiscord()
  debugLog('NekoStream CLI started')

  if (
    process.argv.includes('--desktop') ||
    process.argv.includes('desktop') ||
    process.argv.includes('--app') ||
    process.argv.includes('app')
  ) {
    console.log(chalk.magenta('\n[NekoStream Desktop] Đang khởi chạy ứng dụng Desktop...'))
    await launchDesktopApp()
    return
  }

  if (process.argv.includes('--web') || process.argv.includes('web')) {
    const instance = await startWebServer()
    console.log(chalk.cyan(`\n[NekoStream Web] Giao diện Web đang chạy tại: ${chalk.bold.underline(instance.url)}`))
    console.log(chalk.gray('Nhấn Ctrl+C để dừng server.\n'))
    openBrowser(instance.url)
    return new Promise(() => {})
  }

  await showHomeMenu()
}

