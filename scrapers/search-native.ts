/** Optional native ranking; preserve the public API and original result objects. */
import path from 'node:path'
import type { SearchableResult } from './search-utils'

type Rank = <T extends SearchableResult>(items: T[], query: string, limit: number) => T[]
type IndexedResult = SearchableResult & { __rustAnythingIndex: number }
type NativeModule = {
  rankSearchResults: (items: IndexedResult[], query: string, limit: number) => IndexedResult[]
}

// Rust strings cannot carry lone surrogates. Such inputs retain the JS path.
const LONE_SURROGATE = /[\uD800-\uDBFF](?![\uDC00-\uDFFF])|(?<![\uD800-\uDBFF])[\uDC00-\uDFFF]/
const supportedString = (value: unknown): value is string =>
  typeof value === 'string' && !LONE_SURROGATE.test(value)

export function loadNativeRanking(): ((original: Rank) => Rank) | undefined {
  if (
    process.env.RUST_ANYTHING_MODE === 'old' ||
    process.env.RUST_ANYTHING_UNIT_RANK_SEARCH_RESULTS === 'original'
  )
    return

  let native: NativeModule | undefined
  let loadError: unknown
  // Source runs under tsx; compiled files live one directory deeper in dist/.
  for (const directory of ['../rust', '../../rust']) {
    try {
      native = require(
        path.join(__dirname, directory, 'rank-search-results-rs/index.cjs')
      ) as NativeModule
      break
    } catch (error) {
      loadError = error
    }
  }
  if (!native) {
    if (process.env.RUST_ANYTHING_MODE === 'new') throw loadError
    return
  }
  const nativeRank = native.rankSearchResults
  return (original) =>
    function rank<T extends SearchableResult>(items: T[], query: string, limit: number): T[] {
      if (!Array.isArray(items) || !supportedString(query) || typeof limit !== 'number') {
        return original(items, query, limit)
      }
      const indexed: IndexedResult[] = []
      for (let index = 0; index < items.length; index++) {
        const item = items[index]
        if (
          !item ||
          !supportedString(item.id) ||
          !supportedString(item.title) ||
          (item.titleAlt !== undefined && !supportedString(item.titleAlt))
        ) {
          return original(items, query, limit)
        }
        indexed.push({
          id: item.id,
          title: item.title,
          titleAlt: item.titleAlt,
          __rustAnythingIndex: index,
        })
      }
      // Send only ranking fields. Metadata, prototypes, symbols and references stay in JS.
      const selected = nativeRank(indexed, query, limit)
      const result: T[] = []
      for (const item of selected) result.push(items[item.__rustAnythingIndex])
      return result
    }
}
