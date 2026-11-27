# Browser lifecycle benchmark

This benchmark compares the original TypeScript `fetchHtmlWithPlaywright` implementation with the native Rust `BrowserPool::fetch` path. It uses the same external Chromium executable and a deterministic localhost HTML page, including the same card content. A data-URL favicon prevents unrelated icon requests. It does not measure live provider bandwidth, HLS media transfer, or video decoding.

Each original request launches and closes a browser as the reference implementation does. Rust retains one browser and closes each page target between requests. The first request is reported separately; the next 30 requests measure repeated use (the original still starts a browser each time). Both sides run serially, original first, with no cache bypass of document requests. The harness checks exact SHA-256 equality of rendered HTML for every paired response, counts document and ancillary requests, and asserts one Rust launch.

The TypeScript reference receives a temporary home directory via its `os.homedir()` dependency, so storage cannot load a user's sessions. Its browser executable is selected explicitly before this isolation; the browser lifecycle and provider implementation remain unchanged. The Rust browser profile and storage directory are also temporary.

Run after compilation and other CPU-heavy tests settle:

```sh
NEKOSTREAM_BENCH_BROWSER=1 \
NEKOSTREAM_BENCH_SAMPLES=31 \
NEKOSTREAM_CHROMIUM=/path/to/the/same/chromium \
cargo test --locked --manifest-path rust/app/Cargo.toml \
  --test transport_contract browser_reference_benchmark -- --nocapture
```

The measurements and summary statistics are stored in `transport-benchmark.json`. The preliminary five-request result from the earlier implementation is superseded by this 31-request run; do not mix its samples into the final comparison. Initial two-request harness validations were run while compilation was active and are not acceptance measurements.

## Measured result: 31 requests per implementation

Run date: 2026-11-27. Linux x86_64, Intel Core i3-6100 (4 logical CPUs), Rust 1.99.1, Node 22.23.4, Google Chrome for Testing 159.0.8154.6 (Playwright Chromium 1255). Rust used the debug test harness; browser execution is external. No other team compilation or player/network smoke ran during measurement.

| Measurement | TypeScript original | Rust CDP | Ratio |
|---|---:|---:|---:|
| Cold first request | 3,090.687 ms | 1,276.774 ms | 2.42× |
| Repeated requests (30), p50 | 2,572.373 ms | 468.808 ms | 5.487× |
| Repeated requests (30), p95 | 3,408.812 ms | 736.929 ms | 4.626× |
| All 31 requests, p50 | 2,575.606 ms | 468.999 ms | 5.492× |
| All 31 requests, total measured operation time | 85,242.378 ms | 17,238.078 ms | 4.945× |
| Browser launches | 31 | 1 | 30 fewer |
| Document HTTP requests | 31 | 31 | equal |
| Ancillary HTTP requests | 0 | 0 | equal |

Every rendered HTML SHA-256 matched the original in the test. The repeated-request p50 fell 81.775%; p95 also improved. Percentiles use nearest rank for p95 and the ordinary median for p50. The full test, including harness overhead, took 104.10 seconds.

This supports the browser-reuse and readiness changes on the controlled workload. It does not establish a 5.487× improvement against the live AnimeVietsub network, authenticated pages, or video playback. See `live-avs-smoke.md` for actual provider scrape/resolve observations without a simultaneous TypeScript comparator. Provider requests still use the separate 350 ms/host scheduler; this browser-only benchmark bypasses that orchestration on both sides to isolate lifecycle/readiness cost.
