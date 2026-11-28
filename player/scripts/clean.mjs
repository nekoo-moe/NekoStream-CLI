import { rmSync } from 'node:fs'

for (const directory of ['dist', 'player-runtime']) {
  rmSync(directory, { recursive: true, force: true })
}
