import chalk from 'chalk'
import { initDiscord } from '../discord'
import { debugLog } from '../logger'
import { ensureDataDir } from '../storage'
import { getVersion } from '../ui'
import { palette } from './theme'
import { resolveProviderDomains } from './domain-startup'
import { showHomeMenu } from './menus/home-menu'
import { checkUpdate } from './update-check'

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

${heading('EXAMPLES')}
  ${flag('$ nekostream')}                     launch interactive terminal UI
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

  const args = process.argv.slice(2)
  if (args.length > 0) {
    console.error(`Unknown argument: ${args[0]}. Run 'nekostream --help' for available options.`)
    process.exitCode = 2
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
