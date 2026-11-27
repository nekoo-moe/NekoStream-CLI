import { copyFileSync, mkdirSync, mkdtempSync, renameSync, rmSync } from 'node:fs'
import { join } from 'node:path'

const name = process.platform === 'win32' ? 'nekostream.exe' : 'nekostream'
const directory = join('native', `${process.platform}-${process.arch}`)
mkdirSync(directory, { recursive: true })
// Replacing an executable in place fails with ETXTBSY while a CLI is open.
// Stage next to the destination and rename so a running Unix process keeps its
// old inode and subsequent launches get the complete new executable.
const temporary = mkdtempSync(join(directory, '.stage-'))
try {
  const staged = join(temporary, name)
  copyFileSync(join('rust', 'app', 'target', 'release', name), staged)
  renameSync(staged, join(directory, name))
} finally {
  rmSync(temporary, { recursive: true, force: true })
}
console.log(`Staged native CLI: ${join(directory, name)}`)
