# Native media transport checkpoint

2026-11-28, Linux x64. These results cover media transformations and Rust HTTP
transport; they do not prove CEF integration or live provider playback.

- Rust Anything `gate`: PASS, `diff` 283/283 cases. Original proxy snapshot is
  byte-identical to `player/player-proxy.cjs`, SHA-256
  `3b3ad982ed3e80f15b38c7f91f631d54546749a5cff52ea7744d76ac5e14d170`.
- `cargo test --lib player::media -- --nocapture`: 5/5 pass.
- `cargo test --lib player::playlist`: 2/2 pass (also exercised by unit gate).
- `cargo clippy --lib -- -D warnings`: pass.
- `git diff --check`: pass.

Transport fixtures prove incremental response delivery before the upstream tail,
body cancellation, full watch-page Referer, Range/If-Range/206, no accidental
Authorization forwarding, rejection before contacting a disallowed redirect/host,
shared origin-scoped cookie jar, HLS key/segment rewriting after relative redirects,
bounded manifest collection, HEAD/204/205/304 and strict FE host/PNG/TS scope.
Ordinary images, other hosts, Range and HEAD never receive FE normalization.

The same `src/player/playlist.rs` source is compiled by production and the NAPI
comparison harness. NAPI/Node are not production dependencies. A recorded wrapper
benchmark is documented in REPORT.md; it is not a playback or scrape benchmark.

`MediaProxy` is cloneable and reuses one reqwest client. `execute` returns status,
headers and an incremental `MediaResponse::next_chunk` interface. Only manifests
(2 MiB default) and FE normalization candidates (64 MiB default) are collected.
Ordinary MP4/segments stream without full-body buffering. The CEF adapter must
preserve pull backpressure, bounded queueing, cancellation and thread affinity.
