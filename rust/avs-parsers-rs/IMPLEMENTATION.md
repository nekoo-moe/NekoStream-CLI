# AnimeVietsub whole-page parsers

The implementation in `src/port.rs` is usable directly from Rust. The N-API crate
is a migration harness, not a runtime dependency of the Rust CLI.

```rust
pub fn parse_value(kind: &str, html: &str, id: &str, base_url: &str, now: f64) -> serde_json::Value;
pub fn stream_value(server: &serde_json::Value, base: &str, ua: &str, from_api: bool) -> serde_json::Value;
pub fn clean_search_query(input: &str) -> String;
pub fn lookup_vietnamese_title(input: &str) -> Option<String>;
```

Kinds: `cards`, `detail`, `episodes`, `schedule`, `servers`, `backup`, `hls`,
`account`, `pagination`, `profile`. `cards` is shared by home, search, and genres.
`id` is an anime id for detail/episodes and episode id/URL for backup. `now` is
caller-supplied epoch milliseconds used for schedule timestamps.

`stream_value` handles direct media and known iframe DTO branches after optional
AJAX resolution. `from_api=true` requires the resolved link in `server.embedUrl`
and optional captured watch-page referer in `server.referer`. Unknown embeds
return null and require the browser adapter. HDX/DU remain iframes. Direct paths
retain `nekostream-media://proxy`; headers and default quality follow reference.
The caller retains session/localStorage and performs network/browser effects.

Missing TypeScript properties remain absent in JSON. Parser array order,
server-quality stability, duplicate episode numbering, and title dictionary
insertion order are retained. The recording bridge `parseAvs` returns canonical
JSON text so object-key order is normalized; values and array order are compared.
See `reference-provenance.json` for source hashes and normalization boundaries.

Dependencies: scraper 0.27, regex 1, serde_json 1 with preserve_order,
unicode-normalization 0.1, url 2. Keep `titles.rs` beside `port.rs` when importing
by path. No network, browser, storage, or Node APIs are used by these Rust functions.

## Verification and performance

`diff-result.json` records 372/372 matched inputs: real committed home/detail/
episodes fixtures, malformed/empty HTML, schedule/server/AJAX/account/profile/HLS
samples, 48 stream-policy inputs, generated inputs and Unicode regex traps.
Focused Rust tests cover duplicate episodes, iframe/default header policy,
custom proxy ordering, and Unicode query normalization. `gate-result.json` is the
Rust Anything definition-of-done result; only its `passed` field confirms a gate.

`bench-result.json` reports 6.09x aggregate speedup across the 372 recorded calls,
including the native boundary (23.50ms reference, 3.86ms Rust average per call).
`parser-benchmark.json` measures each real HTML fixture separately, with five warmup
and 50 measured iterations on each implementation. Both sides receive identical
HTML and return the same canonical JSON. Parallel builds were running on this
machine, so latency distributions are noisy and should be rerun in a quiet session.
These numbers cover offline parsing/DTO work only. They do not measure HTTP,
Cloudflare/browser startup, network throughput, or time to the first video frame.

```sh
node rust/avs-parsers-rs/make-inputs.mjs
rust-anything record rust/avs-parsers-rs --inputs rust/avs-parsers-rs/reference-inputs.jsonl --node-arg=--import=/absolute/project/node_modules/tsx/dist/loader.mjs --resolve-from /absolute/project
rust-anything build rust/avs-parsers-rs
rust-anything diff rust/avs-parsers-rs
rust-anything bench rust/avs-parsers-rs
rust-anything gate rust/avs-parsers-rs
node --import tsx rust/avs-parsers-rs/benchmark.mjs
```

Browser-only extractor effects and provider-level retry/domain behavior require
separate integration tests. The parser corpus cannot establish live playback or
all HTML markup equivalence; refresh inputs from providers as markup changes.
