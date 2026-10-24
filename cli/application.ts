import chalk from 'chalk'
import { initDiscord } from '../discord'
import { debugLog } from '../logger'
import { ensureDataDir } from '../storage'
import { getVersion } from '../ui'
import { palette } from './theme'
import { resolveProviderDomains } from './domain-startup'
import { showHomeMenu } from './menus/home-menu'
import { checkUpdate } from './update-check'
import { startWebServer, openBrowser } from './web-server'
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
  ${flag('--web')}                start headless local web server and open in browser
  ${flag('--desktop, --app')}     launch standalone native desktop player app

${heading('EXAMPLES')}
  ${flag('$ nekostream')}                     launch interactive terminal UI
  ${flag('$ nekostream --web')}               launch local web player interface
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
    ensureDataDir()
    // The web UI reports playback through /api/stream, so this process is the
    // one that owns Discord presence for the whole web session.
    initDiscord()
    const instance = await startWebServer()
    console.log(
      `\n${chalk.hex(palette.accent)('✶')} ${chalk.hex(palette.soft)('web — giao diện chạy tại')} ${chalk.hex(palette.primary).bold.underline(instance.url)}`
    )
    console.log(`${chalk.hex(palette.subtle)('nhấn ctrl+c để dừng server.\n')}`)
    openBrowser(instance.url)
    return new Promise(() => {})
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
