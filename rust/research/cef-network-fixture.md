# Native CEF network fixture

2026-11-28. Linux x86_64, `cef` 154.5.0+154.0.34 and the matching codec-enabled
CEF 154.0.34 bundle. The native fixture runs under Xvfb with **`--no-sandbox`**
(`Settings.no_sandbox = 1`), and web security remains enabled. This is a developer
fixture, not a production sandbox recommendation or live-provider acceptance.

The executable is Rust and includes the production
`src/player/cef/network.rs` adapter. Python supplies deterministic HTTP pages,
starts the native executable, records boolean assertions, and checks clean exit.
It does not supply an Electron or Node runtime. The standalone Cargo manifest
keeps this developer harness outside the production CLI targets.

Reproduce from the repository root with a matching, flattened CEF bundle:

```sh
export CEF_PATH="$(pwd)/.cache/cef/cef_binary_154.0.34+g14c5a08+chromium-154.0.8037.98_linux64_minimal"
python3 rust/research/fixtures/cef-network/fixture.py --report rust/research/cef-network-fixture.json
LD_LIBRARY_PATH="$CEF_PATH" CARGO_TARGET_DIR="$(pwd)/target" cargo test --offline --manifest-path rust/research/fixtures/cef-network/Cargo.toml network::tests
```

Dependencies are already cached for `--offline`; Cargo, Python 3, `xvfb-run`, and
an unused loopback port 39391 are required. The script creates an isolated profile
and removes it afterward. On timeout it terminates its own process group. No real
session credentials or signed URLs enter the fixture or report.

The native assertions cover:

- Executable JavaScript in same-origin and cross-origin child iframes whose
  upstream responses contain `Content-Security-Policy: default-src 'none'` and
  `X-Frame-Options: DENY`; only the three playback embedding headers are removed.
- `location.origin` retains each original HTTP origin. A 302 from 127.0.0.1 to
  localhost remains a browser redirect, rather than changing the resource to a
  proxy origin.
- The synthetic Anime47 bearer reaches the exact configured provider origin and
  is absent after the cross-origin redirect.
- Imported host cookies, a newly received `Set-Cookie`, and a JavaScript cookie
  reach subsequent same-origin documents. HttpOnly cookies are sent to the
  server while remaining absent from `document.cookie`, and cookies do not leak
  to the redirected host.
- An intrusive advertising request is cancelled before reaching the server.
- A rejected custom media envelope returns status 400 and its complete body to
  browser `fetch`, exercising live CEF cookie enumeration, custom-scheme CORS,
  asynchronous resource headers/read completion, and normal EOF.
- Internal recursion metadata is not sent as an HTTP header, and the native
  browser process exits successfully after all browser assertions pass.

Five Rust tests separately cover partial reads, skip, stream failure, bounded
queue backpressure, cancellation while the queue is full, cookie host/secure/
expiry boundaries, and the exact embedding-header set.

Ordinary media has a four-slot queue of 64 KiB chunks, plus the active upstream
chunk. Existing bounded playlist/FE transformations retain their own limits.
Document replacement uses CEF URLrequest to retain Chromium TLS/cookie handling,
with a 16 MiB document-body limit; it does not collect ordinary video files.
URLrequest stops at each redirect so Chromium re-applies the normal request
policy at the destination. A transport failure cannot become a successful
truncated document.

This fixture does not prove TLS interoperability against HTTPS origins, actual
HDX/DU/provider playback, decoded H.264/AAC, Windows behavior, production sandbox
operation, media Range/HEAD behavior against a real CDN, or persistence of
upstream media cookies back into Chromium. Those require their separate native
acceptance cases. The custom media OPTIONS path is type-checked; this fixture's
media request uses a simple GET and does not prove browser preflight behavior.
