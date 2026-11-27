/** Offline AVS parsing baseline. No network, sessions or user data. */
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { performance } from 'node:perf_hooks'
import { parseHomeCards } from '../../scrapers/providers/animevietsub/parsers/cards'
import { parseDetailFromHtml } from '../../scrapers/providers/animevietsub/parsers/detail'
import { parseEpisodes } from '../../scrapers/providers/animevietsub/parsers/episodes'

const fixture = (name: string) => readFileSync(
  new URL(`../../checks/fixtures/animevietsub/${name}.html`, import.meta.url), 'utf8'
)
const home = fixture('home-latest')
const detail = fixture('detail')
const episodes = fixture('episodes')
const baseUrl = 'https://animevietsub.example'
const workloads = {
  cards: () => parseHomeCards(home, baseUrl),
  detail: () => parseDetailFromHtml(detail, 'fixture-anime', baseUrl),
  episodes: () => parseEpisodes(episodes, 'fixture-anime'),
}
const results: Record<string, unknown> = {}
for (const [name, run] of Object.entries(workloads)) {
  for (let i = 0; i < 5; i++) run()
  const samples: number[] = []
  let output: unknown
  for (let i = 0; i < 100; i++) {
    const started = performance.now()
    output = run()
    samples.push(performance.now() - started)
  }
  assert.ok(output, `${name} produced no output`)
  if (Array.isArray(output)) assert.ok(output.length > 0, `${name} produced an empty list`)
  samples.sort((a, b) => a - b)
  results[name] = {
    samples: samples.length,
    p50Ms: samples[49],
    p95Ms: samples[94],
    meanMs: samples.reduce((a, b) => a + b, 0) / samples.length,
    outputItems: Array.isArray(output) ? output.length : 1,
  }
}
console.log(JSON.stringify({
  kind: 'offline-parser-only',
  node: process.version,
  platform: `${process.platform}-${process.arch}`,
  results,
}, null, 2))
