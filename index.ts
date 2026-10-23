import chalk from 'chalk'
import { clearDiscordPresence } from './discord'
import { runApplication } from './cli/application'
import { clearScreen, printGoodbye } from './ui'
import { palette } from './cli/theme'

function shutdown(): void {
  clearScreen()
  clearDiscordPresence()
  printGoodbye()
}

process.on('SIGINT', () => {
  shutdown()
  process.exit(0)
})

runApplication().catch((error: unknown) => {
  console.error(chalk.hex(palette.red)('lỗi nghiêm trọng:'), error)
  process.exitCode = 1
})
