/** Offline workload for the same ranking path used by provider searches. */
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { performance } from 'node:perf_hooks'
import { parseArgs } from 'node:util'
import * as cheerio from 'cheerio'
import { rankSearchResults } from '../scrapers/search-utils'

const { values } = parseArgs({
  options: {
    iterations: { type: 'string', default: '2000' },
    json: { type: 'boolean', default: false },
    help: { type: 'boolean', default: false },
  },
})

if (values.help) {
  console.log('Usage: node --import tsx scripts/bench-search.mts [--iterations 2000] [--json]')
  console.log('Benchmark offline provider search ranking using committed fixture titles.')
  process.exit(0)
}

const iterations = Number(values.iterations)
if (!Number.isSafeInteger(iterations) || iterations < 1) {
  console.error('Error: --iterations must be a positive integer.')
  process.exit(2)
}

const html = readFileSync(
  new URL('../checks/fixtures/animevietsub/home-latest.html', import.meta.url),
  'utf8'
)
const $ = cheerio.load(html)
const titles = [
  ...new Set(
    $('h2, h3, .Title')
      .toArray()
      .map((el) => $(el).text().trim())
      .filter(Boolean)
  ),
]
assert.ok(titles.length > 0, 'The committed fixture must contain anime titles')
const items = titles.map((title, index) => ({
  id: `fixture-${index}`,
  title,
  titleAlt: title.normalize('NFD').replace(/[\u0300-\u036f]/g, ''),
  source: 'animevietsub',
}))
const queries = ['one piece', 'đấu la', 'conan', '2026', 'dau la', 'naruto', 'thế giới', 'frieren']

let matches = 0
const started = performance.now()
for (let iteration = 0; iteration < iterations; iteration++) {
  for (const query of queries) matches += rankSearchResults(items, query, 20).length
}
const elapsedMs = performance.now() - started
const data = { iterations, queries: queries.length, items: items.length, matches, elapsedMs }
console.log(
  values.json
    ? JSON.stringify(data)
    : `search ranking: ${elapsedMs.toFixed(1)} ms; ${iterations * queries.length} queries over ${items.length} titles; ${matches} matches`
)
