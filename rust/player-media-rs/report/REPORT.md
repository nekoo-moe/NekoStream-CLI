## `player-media-rs` in Rust

![player-media-rs report card](card.svg)

| | |
| --- | --- |
| Unit | `rust/reference/player-media/` (TypeScript/JavaScript) |
| Recorded cases matched | 283 / 283 |
| Speedup, call included | 2.4x (geometric mean) |
| Fallback to the original | 0.0% (0 of 283 cases) |
| Switched on | off |

| Function | Cases | Original per call | Rust per call | Speedup |
| --- | ---: | ---: | ---: | ---: |
| `mediaTransform` | 283 | 37.9 µs | 16.0 µs | 2.4x |

Measured with `rust-anything report` on Intel(R) Core(TM) i3-6100 CPU @ 3.70GHz, 4 cores, Linux: `diff` replays every recorded case, `bench` times them on both sides as callers call them. Reproduce: `rust-anything diff` and `rust-anything bench` in the crate folder.
