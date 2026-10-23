import chalk from 'chalk'
import { initDiscord } from '../discord'
import { debugLog } from '../logger'
import { ensureDataDir } from '../storage'
import { getVersion } from '../ui'
import { resolveProviderDomains } from './domain-startup'
import { showHomeMenu } from './menus/home-menu'
import { checkUpdate } from './update-check'
import { startWebServer, openBrowser } from './web-server'
import { launchDesktopApp } from '../player'

function printHelp(version: string): void {
  console.log(`
${chalk.bold.cyan('NekoStream CLI')} ${chalk.hex('#64748b')(`v${version}`)}
A polished CLI for discovering and streaming anime from Vietnamese providers.

${chalk.bold.white('USAGE')}
  $ nekostream [command|flags]

${chalk.bold.white('FLAGS')}
  -v, --version        Show version number and exit
  -h, --help           Show this help message and exit
  --web                Start headless local web server and open in browser
  --desktop, --app     Launch standalone native desktop player app

${chalk.bold.white('EXAMPLES')}
  $ nekostream                     Launch interactive terminal UI
  $ nekostream --web               Launch local web player interface
  $ nekostream --desktop           Launch native desktop application
  $ nekostream --version           Print installed version
`)
}

/**
 * Application entry point: bring up the runtime services, then hand control to
 * the home menu loop, which owns the interactive session until exit.
 *
 * Domain resolution runs after the update check — that one already exits the
 * process when a newer version exists, so there is no point probing first.
 */
export async function runApplication(): Promise<void> {
  if (process.argv.includes('--version') || process.argv.includes('-v')) {
    console.log(`nekostream v${getVersion()}`)
    return
  }

  if (process.argv.includes('--help') || process.argv.includes('-h') || process.argv.includes('help')) {
    printHelp(getVersion())
    return
  }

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
    ensureDataDir()
    const instance = await startWebServer()
    console.log(chalk.cyan(`\n[NekoStream Web] Giao diện Web đang chạy tại: ${chalk.bold.underline(instance.url)}`))
    console.log(chalk.gray('Nhấn Ctrl+C để dừng server.\n'))
    openBrowser(instance.url)
    return new Promise(() => {})
  }

  if (!process.stdin.isTTY) {
    console.error(chalk.yellow('NekoStream CLI requires an interactive TTY terminal to run the interactive UI.'))
    console.error(chalk.gray("Run 'nekostream --help' for available flags and options."))
    process.exitCode = 2
    return
  }

  ensureDataDir()
  await checkUpdate()
  await resolveProviderDomains()
  await initDiscord()
  debugLog('NekoStream CLI started')

  await showHomeMenu()
}
