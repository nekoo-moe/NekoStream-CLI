## `rank-search-results-rs` in Rust

![rank-search-results-rs report card](card.svg)

| | |
| --- | --- |
| Unit | `scrapers/search-utils.ts` (TypeScript/JavaScript) |
| Recorded cases matched | 319 / 319 |
| Speedup, call included | 1.2x (geometric mean) |
| Fallback to the original | 0.0% (0 of 319 cases) |
| Switched on | on |

| Function | Cases | Original per call | Rust per call | Speedup |
| --- | ---: | ---: | ---: | ---: |
| `rankSearchResults` | 319 | 26.3 µs | 22.4 µs | 1.2x |

Measured with `rust-anything report` on Intel(R) Core(TM) i3-6100 CPU @ 3.70GHz, 4 cores, Linux: `diff` replays every recorded case, `bench` times them on both sides as callers call them. Reproduce: `rust-anything diff` and `rust-anything bench` in the crate folder.
