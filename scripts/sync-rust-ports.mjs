// Keep the standalone app/lift input byte-identical to gated Rust unit sources.
import { copyFileSync, mkdirSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
const sources = {
  'js.rs': 'rank-search-results-rs/src/js.rs',
  'ranking.rs': 'rank-search-results-rs/src/port.rs',
  'parsers.rs': 'avs-parsers-rs/src/port.rs',
  'anime47_parsers.rs': 'parsers-rs/src/port.rs',
  'titles.rs': 'avs-parsers-rs/src/titles.rs',
  'storage_codec.rs': 'storage-codec-rs/src/port.rs',
}
const destination = 'rust/app/src/compat'
mkdirSync(destination, { recursive: true })
for (const [name, source] of Object.entries(sources)) {
  const from = join('rust', source)
  const to = join(destination, name)
  if (process.argv.includes('--check')) {
    if (!readFileSync(from).equals(readFileSync(to))) throw Error(`Gated Rust source changed: run node scripts/sync-rust-ports.mjs (${source})`)
  } else copyFileSync(from, to)
}
console.log('Standalone Rust source snapshots match gated units')
