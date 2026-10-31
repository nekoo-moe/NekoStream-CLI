import chalk from 'chalk'
import { initDiscord } from '../discord'
import { debugLog } from '../logger'
import { ensureDataDir } from '../storage'
import { getVersion } from '../ui'
import { palette } from './theme'
import { resolveProviderDomains } from './domain-startup'
import { showHomeMenu } from './menus/home-menu'
import { checkUpdate } from './update-check'
import { launchDesktopApp } from '../player'

function printHelp(version: string): void {
  const heading = (text: string) => chalk.hex(palette.muted).bold(text)
  const flag = (name: string) => chalk.hex(palette.soft)(name)

  console.log(`
${chalk.hex(palette.text).bold('nekostream')} ${chalk.hex(palette.subtle)(`v${version}`)}
${chalk.hex(palette.muted)('stream anime from vietnamese providers, right in your terminal.')}

${heading('USAGE')}
  ${flag('$ nekostream [command|flags]')}

${heading('FLAGS')}
  ${flag('-v, --version')}        show version number and exit
  ${flag('-h, --help')}           show this help message and exit
  ${flag('--desktop, --app')}     launch native desktop player application (recommended)
  ${flag('--web')}                launch desktop application (web redirected to desktop)

${heading('EXAMPLES')}
  ${flag('$ nekostream')}                     launch interactive terminal UI
  ${flag('$ nekostream --desktop')}           launch native desktop application
  ${flag('$ nekostream --version')}           print installed version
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
    console.log(`\n${chalk.hex(palette.accent)('✶')} ${chalk.hex(palette.soft)('desktop — đang khởi chạy ứng dụng native...')}`)
    await launchDesktopApp()
    return
  }

  if (process.argv.includes('--web') || process.argv.includes('web')) {
    console.log(`\n${chalk.hex(palette.accent)('✶')} ${chalk.hex(palette.soft)('NekoStream đã chuyển nền tảng sang Full Desktop app (tránh chặn iframe/CORS từ video providers).')}`)
    console.log(`${chalk.hex(palette.muted)('  Đang tự động chuyển hướng khởi chạy NekoStream Desktop...')}\n`)
    await launchDesktopApp()
    return
  }

  if (!process.stdin.isTTY) {
    console.error(
      chalk.hex(palette.yellow)(
        'nekostream requires an interactive TTY terminal to run the interactive UI.'
      )
    )
    console.error(chalk.hex(palette.subtle)("run 'nekostream --help' for available flags and options."))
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
