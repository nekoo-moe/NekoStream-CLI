# AnimeVietsub live Rust smoke

Date: 2026-11-27 (Asia/Ho_Chi_Minh). No user credentials or existing sessions were loaded; tests used a temporary data directory. No signed stream URLs or cookies are recorded here.

## Observed result

Real Rust transport/CDP requests against `https://animevietsub.zone` succeeded:

| Operation | Result | Elapsed |
|---|---|---:|
| Trending home | 33 cards | 1,080 ms |
| Episodes for first home card | 11 episodes | not separately measured |
| Search `one piece` | 24 ranked cards | 840 ms |
| Search result detail and episodes, concurrently | detail present, 1,204 episodes | 2,865 ms |
| Servers for first episode | 1 server (DU) | not separately measured |
| Resolve DU via provider AJAX | `type: iframe` | not separately measured |
| Repeat home within same client | 33 cards | not separately measured |

The entire successful opt-in test took 8.22 seconds. This establishes live scrape/resolve behavior for that run, not live provider availability or end-to-end playback. HDX was not offered for the selected first episode; HDX iframe policy is covered by recorded pure stream cases and the local transport integration contract.

An earlier run had a Chromium navigation timeout on its first homepage, followed by a successful search (24 cards in 5,617 ms). Domain reachability and cold browser startup vary. The later successful run is not evidence that every navigation succeeds or that the live provider is faster than TypeScript.

Direct HTTP probes timed out on `.site`, `.news`, `.bz`, `.tv` and `.love`; `.fan` responded with a redirect to `.zone`, which responded 403 to a bare HTTP client. Rust browser fallback subsequently obtained real content. The registry retains historical candidate order and validates provider identity/content before adopting redirects; the live target was an explicit test override.

## Reproduce

```sh
NEKOSTREAM_TEST_LIVE=1 \
NEKOSTREAM_TEST_LIVE_BASE=https://animevietsub.zone \
NEKOSTREAM_CHROMIUM=/path/to/chrome \
cargo test --locked --manifest-path rust/app/Cargo.toml \
  --test transport_contract live_animevietsub_smoke -- --nocapture
```

This is opt-in because it requires network access and an external Chromium executable. The ordinary offline suite uses a local origin to verify HTTP headers/cookie scoping, parser output, request coalescing, provider AJAX POST bodies, and the iframe result.

## Fresh default-domain run after fallback fix

A fresh temporary data directory, **without `--base-url` or a stored domain cache**, succeeded on 2026-11-27. Rust tried the historical seeds, validated the `.fan` redirect, and selected `https://animevietsub.zone`:

| Operation | Observed result | Elapsed |
|---|---|---:|
| Cold default homepage, including failed seeds/discovery/browser | 33 cards | 14,284 ms |
| First card episodes | 11 episodes | not separately measured |
| Search `one piece` | 24 cards | 820 ms |
| Detail and episodes concurrently | detail present, 1,204 episodes | 2,752 ms |
| Servers and DU resolution | one server, `iframe` | not separately measured |
| Repeated homepage | 33 cards | not separately measured |

Entire run: 21.03 seconds. This corrects the previous explicit-override-only limitation. Native timeouts/network errors now advance to alternate domains; only blocked/challenge responses trigger Chromium. Automatic-domain native reads have a 3-second budget per candidate; the content operation retains its 45-second overall deadline. Manual overrides keep their longer request budget and never silently change provider origin.

Reproduce the default path with the same opt-in test, setting `NEKOSTREAM_TEST_DEFAULT_DOMAIN=1` and omitting `NEKOSTREAM_TEST_LIVE_BASE`. No user credentials were loaded; no signed stream URLs are included in this report.
