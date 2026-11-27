# CLI Rust implementation audit

Date: 2026-11-27. Read-only review of the implemented Rust CLI against the accepted AnimeVietsub plan and retained TypeScript reference. This report separates implemented behavior from external acceptance that still needs evidence.

## Implemented and checked

- Production command routing, scraping, account orchestration, storage/crypto, metadata and Discord support run in Rust. The former TypeScript CLI remains an explicit reference command; the production business path has no Node fallback. Rust Anything app lift/replay results are tracked separately by the root agent.
- Search, home/catalog, detail, episodes, server listing and stream resolution are callable noninteractively with JSON output. Catalog uses bounded concurrency and resumes via page cursor; the root agent owns its final partial/cancellation checks.
- HDX and DU remain iframe streams. Rust hands the stream, headers and a temporary private session snapshot to the retained Electron player. The player assets/session policy no longer require the TypeScript CLI storage module. Synthetic video/audio decoding and live remote playback are separate acceptance results; see the playback reports.
- Local history is deduplicated by provider/anime and capped at 100 entries. The Rust launcher saves a history entry after a successful player exit; failed player startup/exit does not replace the previous entry. This differs intentionally from the reference, which saved before playback started. Neither implementation proves that a successful window close means the episode was watched to completion.
- Episode numbers are emitted as integer JSON values by the gated parser; the Rust `as_u64()` reads used by watch, next-episode lookup and resume are valid. Pagination totals are emitted as floating JSON numbers; the account-all path was fixed to read them with `as_f64()` before applying its 100-page cap.
- Account-all fetches at most two pages concurrently, preserves page order, deduplicates anime IDs and reports the last nonempty completed page. The focused local-origin test covers three declared pages with an empty third page. The notification path uses the same account-card parser as the original `fetchAnimeVietsubNotifications`; there is no missing notification-specific parser in this port.
- Native transport retains per-host 350 ms scheduling, deadlines/body limits, bounded permits, coalescing/cache and cancellation. Native blocked/challenge replies fall back to one reused external Chromium process; timeout/network failures move to alternate provider domains.
- Fresh default-domain scraping succeeded without an override or domain cache: the registry verified `.fan` redirecting to `.zone`, obtained 33 home cards and 24 search cards, parsed 1,204 episodes and resolved a real DU iframe. See `live-avs-smoke.md` for timing and transient failures.
- After origin preflight, `auth login` opens a visible browser at the selected base. Preflight failure does not prevent visible login; explicit manual origins are preserved.
- Linux transport integration tests passed 10/10 with actual Chromium reuse; final all-targets clippy passed. The controlled 31-request browser benchmark validates exact rendered HTML hashes and equal request counts; its 5.487× warm p50 result is not a live-provider or video-bandwidth claim.

## Findings sent to the root agent

These were identified during the final review; consult the final source/tests for their disposition:

- Numeric server selector `0`: root already added an explicit rejection before indexing; final source review confirmed the fix.
- `defaultQuality` is persisted and editable but was not read by watch; only explicit `--quality` changed selection. The TypeScript reference also exposed an unused default-quality setting. Applying it in Rust is an intentional additive correction, rather than a parity requirement.
- `autoPlayNext` advances after any successful player window exit; no player completion event currently distinguishes natural episode end from manual close. Documentation should describe this behavior rather than promise end-of-video automation.
- Interactive schedule choices pass objects with a `day` field to a generic label helper that originally handled only title/name/animeTitle, displaying the whole schedule JSON. A day-label fallback avoids excessively large choices.

## External acceptance not established by this audit

- Real user login and account-list reads with an existing encrypted user session were not exercised; tests use synthetic data and temporary profiles. Redirect-driven login/auth status therefore still needs a human credentialed run.
- Dedicated playback work confirmed real remote DU video/audio decoding (1920×1080, 22 decoded frames and 17,794 decoded audio bytes) in `iframe-player-live.json`; HDX live testing was still in progress when this audit finished. Successful AJAX iframe resolution alone remains insufficient playback evidence.
- Windows packaging/playback and cross-platform runtime installation require the configured target CI or platform-specific smoke; Linux compilation alone does not verify them.
- The controlled browser benchmark measures lifecycle/readiness. There is no paired TypeScript/Rust live-provider network benchmark proving the same numeric speedup on today's provider.
- The browser-reuse integration test asserts one process launch for three successful requests; the source closes targets, but the test does not query CDP's target inventory to independently count target leaks. No long-running authenticated soak is claimed.

Anime47/AnimeHay remain deferred by user request. Their stored data is retained; they are not included in the implementation or performance acceptance scope. Standalone desktop, local website/API and watch-party functionality remain removed; the iframe player is the explicitly retained playback runtime.
