# Port map: NekoStream-CLI

3 of 34 units have a Rust port; no original changed since it was recorded.

## Ports

| Unit | Crate | In Rust | Kept in the original | Cases | Last diff | Original |
| --- | --- | --- | --- | ---: | ---: | --- |
| `rust/reference/cli-contract/` | `rust/cli-contract-rs` | `legacy_cli_contract` | - | 250 | 250/250 | unchanged |
| `rust/reference/storage-codec/` | `rust/storage-codec-rs` | `storageCodec` | - | 313 | 313/313 | unchanged |
| `scrapers/search-utils.ts` | `rust/rank-search-results-rs` | `rankSearchResults` | `cleanSearchQuery` | 319 | 319/319 | unchanged |

## Whole app

| Glue | Runs |
| --- | --- |
| `rust/app/src/units/cli_contract.rs` | Rust only |

## Not ported yet

In the order `analyze` suggests.

| Unit | Status | Lines | Exports | Readiness |
| --- | --- | ---: | ---: | ---: |
| `player-proxy.cjs` | ready | 65 | 3 | 92 |
| `ui.ts` | ready | 201 | 16 | 81 |
| `providers.ts` | ready | 54 | 1 | 97 |
| `scrapers/providers/anime47/streams/` | ready | 108 | 2 | 91 |
| `provider-types.ts` | ready | 65 | 4 | 93 |
| `player/policy.ts` | ready | 136 | 7 | 83 |
| `cli/menus/` | ready | 484 | 3 | 78 |
| `cli/flows/` | ready | 404 | 6 | 71 |
| `bin/` | ready | 31 | 0 | 97 |
| `isolate.js` | ready | 155 | 0 | 100 |
| `rust/research/` | ready | 45 | 0 | 99 |
| `index.ts` | ready | 18 | 0 | 100 |
| `player-context.cjs` | ready | 12 | 1 | 99 |
| `logger.ts` | ready | 26 | 6 | 91 |
| `player.ts` | ready | 279 | 1 | 73 |
| `discord.ts` | ready | 179 | 5 | 72 |
| `webview-preload.js` | ready | 445 | 0 | 69 |
| `scrapers/providers/anime47/parsers/` | ready | 466 | 11 | 63 |
| `scrapers/providers/animevietsub/streams/` | ready | 455 | 10 | 73 |
| `storage.ts` | ready | 315 | 17 | 67 |
| `player-main.js` | ready | 503 | 0 | 63 |
| `scripts/` | caution | 528 | 0 | 45 |
| `scrapers/auth/` | ready | 231 | 9 | 59 |
| `scrapers/auth/animevietsub/` | ready | 538 | 10 | 56 |
| `cli/` | ready | 497 | 26 | 51 |
| `scrapers/providers/animevietsub/parsers/` | caution | 629 | 8 | 47 |
| `scrapers/auth/anime47/` | caution | 687 | 11 | 46 |
| `rust/reference/` | caution | 1297 | 1 | 26 |
| `checks/` | caution | 1329 | 0 | 20 |
| `prompts-wrapper.ts` | caution | 1102 | 1 | 19 |
| `scrapers/providers/` | caution | 1605 | 5 | 0 |

Regenerate with `rust-anything map --write`. Commit this file: when the original changes upstream, the next map marks every port whose recording it outdated.
