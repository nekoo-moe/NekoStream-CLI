# Port rules

Behavior the port must keep exactly, learned from corrections. Every agent prompt rust-anything writes includes these rules. Edit them by hand, or add one with `rust-anything rules --add`.

- Migration scope is the standalone CLI with AnimeVietsub and Anime47 (Anime47 enabled by the user's latest request); AnimeHay remains deferred. Neither provider may silently fall back through Node in the final Rust CLI.
- Remove the standalone desktop shell and local website; retain the CLI iframe player as a supported external playback runtime in the final Rust CLI.
- Preserve existing Rust search-ranking implementation, recordings, tests, and reports; never claim a new port or scrape speedup from its historical ranking benchmark.
- Preserve AnimeVietsub iframe and nekostream-media proxy URLs, headers, localStorage state, host policy and the existing player handoff. Do not pass iframe or custom-scheme URLs to mpv.
- User correction: HDX and DU must continue to play as iframes. Preserve the iframe playback contract and its existing player runtime; do not require direct-media extraction or mpv for these servers. This supersedes any earlier plan to remove the CLI iframe player after a Rust media resolver.
- User correction: Native Chrome must include ad blocking and avoid waiting on advertising resources; login, challenge widgets, provider iframes, and media must remain functional.
- User correction: Restore the latest npm CLI's terminal theme in Rust and improve the retained player's top bar; do not restore the standalone desktop catalog or local website.
- Anime47 stores access_token/user/token_expires_at in sessionStorage and refresh_token/device_name in localStorage; replay these namespaces separately before the SPA runs, and send bearer headers only to the exact configured provider or current HTTPS animevui.com/api origin/path.
- Episode numbers returned by JavaScript parsers can be integral JSON floats (1.0); native watch/resume/auto-next must accept them as episode 1 while rejecting fractional, negative and out-of-range numbers.
- User correction: Anime47 catalog browsing must expose the complete paginated filter/upcoming listings and provider metadata; home-page rails alone do not represent the full catalog.
- User correction: Resolve Anime47 episodes through the provider's real watch/stream API; an authenticated whole-page iframe fixture does not establish real playback. Keep HDX/DU iframe behavior unchanged.
- User correction: The retained player uses a compact, restrained Material Design 3 interface with semantic tokens, clear loading/error recovery and accessible window controls; avoid decorative brand splash, gradients and unnecessary pills.
- Anime47 playback must resolve the authenticated /anime/watch/episode/{id} response and honor each stream's player_type, actual server, quality and subtitles; a whole watch-page iframe is not a substitute for a playable stream.
- User correction: Keep the production Rust Cargo project at the repository root on main; retain the legacy npm CLI only on npm-version. Player frontend/runtime assets and developer tooling must be clearly isolated from CLI production code.
- User correction (2026-11-28): Replace the entire Electron/Node player host with Rust-owned playback, session, network/media transport, adblock and window lifecycle; the final release must not install, launch or fall back to Electron. This supersedes earlier rules retaining the existing Electron runtime.
- Keep HDX and DU as real iframes, including required nested cross-origin frames, while migrating the host; do not replace them with mandatory direct-stream extraction or mpv.
- Electron removal is complete only after AnimeVietsub and authenticated Anime47 real playback pass the Linux and Windows acceptance matrix; synthetic fixtures and scraper success alone are insufficient.
- User clarification (2026-11-28): There is no small-dependency limit; add suitable Rust crates proactively and prefer maintained libraries for browser integration, adblock, HLS, streaming, IPC and distribution over bespoke low-level implementations, while preserving the playback contracts and proving platform compatibility.
