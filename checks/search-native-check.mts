/** Native adapter contract checks. Run after npm run rust:build. */
import assert from 'node:assert/strict'
import { loadNativeRanking } from '../scrapers/search-native'

// Import the reference implementation with native rebinding explicitly disabled.
const previousMode = process.env.RUST_ANYTHING_MODE
process.env.RUST_ANYTHING_MODE = 'old'
const { rankSearchResults: original } = await import('../scrapers/search-utils')
assert.equal(loadNativeRanking(), undefined)
process.env.RUST_ANYTHING_MODE = 'new'
const wrap = loadNativeRanking()
assert.ok(wrap, 'Build the addon with npm run rust:build before running this check')
const native = wrap(original)

const symbol = Symbol('metadata')
const first = { id: ' SAME ', title: 'One Piece Special', [symbol]: 'kept' }
const winner = { id: 'same', title: 'One Piece', metadata: { rating: 9 } }
const circular = { id: 'third', title: 'One Piece Movie', self: undefined as unknown }
circular.self = circular
const items = [first, winner, circular]
const ranked = native(items, 'one piece', 10)
assert.deepEqual(ranked, original(items, 'one piece', 10))
assert.equal(ranked[0], winner, 'native results must retain item identity')
assert.equal(ranked[1], circular, 'extra circular metadata must stay in JS')
assert.equal(ranked[1].self, circular)
assert.equal(first[symbol], 'kept')
assert.deepEqual(native(items, '', 10), [])
assert.deepEqual(native(items, 'one piece', Number.NaN), [])
assert.deepEqual(native(items, 'one piece', 1.9), [winner])

const titles = ['Có Dấu [Vietsub] - HD', 'Co Dau', 'Đấu La Đại Lục', 'ax x x', '𐐀a', 'ΣΊΣΥΦΟΣ']
const corpus = titles.map((title, index) => ({ id: String(index), title, titleAlt: 'Other' }))
for (const query of ['có dấu', 'co dau', 'dau la', 'x x', '𐐨a', 'σίσυφος', 'other']) {
  assert.deepEqual(native(corpus, query, 20), original(corpus, query, 20), query)
}
// Exercise eviction and oversized cache keys without changing query results.
for (let i = 0; i < 520; i++) {
  const entry = [{ id: String(i), title: `Anime ${i}` }]
  assert.deepEqual(native(entry, `anime ${i}`, 10), entry)
}
const long = [{ id: 'long', title: 'long '.repeat(900) }]
assert.deepEqual(native(long, 'long', 10), original(long, 'long', 10))

// The original handles unsupported JS shapes and lone surrogates exactly as before.
const surrogateIds = [
  { id: '\uD800', title: 'One Piece' },
  { id: '\uD801', title: 'One Piece' },
]
assert.deepEqual(native(surrogateIds, 'one piece', 10), surrogateIds)
assert.deepEqual(native(items, '\uD800', 10), original(items, '\uD800', 10))
assert.throws(() => native(null as any, 'one piece', 10), TypeError)
assert.deepEqual(native(null as any, '', 10), [])
const sparse = new Array(3)
sparse[2] = winner
assert.deepEqual(native(sparse, 'one piece', 10), [winner])

if (previousMode === undefined) delete process.env.RUST_ANYTHING_MODE
else process.env.RUST_ANYTHING_MODE = previousMode
console.log('search-native-check: ok (identity, metadata, Unicode, cache eviction, fallback)')
