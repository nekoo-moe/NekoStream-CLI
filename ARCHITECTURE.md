# Kiến trúc NekoStream CLI

Nghiệp vụ CLI/AnimeVietsub/Anime47 chạy bằng Rust tại root (`Cargo.toml`, `src/`, `tests/`). TypeScript CLI đã được gỡ khỏi `main`; chỉ policy của player iframe còn TypeScript để build. Standalone desktop shell, local web/API, watch party và build riêng của chúng đã bị xóa. HDX/DU tiếp tục là iframe trong CLI player Electron.

```text
Rust `nekostream` executable → Rust provider, scraping và CLI logic
                              ├─ clap commands / interactive menu
                              ├─ ProviderClient → AvsClient / Anime47Client → pooled HTTP / Chromium CDP
                              ├─ gated HTML parsers / search ranking
                              ├─ compatible encrypted storage
                              ├─ optional AniList / Discord
                              └─ private session snapshot + StreamInfo
                                  → Electron player-main.js
                                  → player.html / webview / iframe HDX, DU
```

## Module Rust

| Module | Trách nhiệm |
|---|---|
| main.rs, cli.rs, interactive.rs | Command dispatch, JSON, TTY prompts, browse/watch/account/settings |
| provider.rs, anime47.rs | Native dispatch, current Anime47 API, metadata/episodes/account/session and authenticated stream resolution |
| terminal.rs | Published CLI theme, centered searchable menus, Unicode widths, resize, progress and color policy |
| avs.rs | Home/search/detail/episodes/servers/resolve/schedule/genres, bounded catalog |
| transport.rs | Pooled reqwest, atomic350ms/host scheduling, TTL/singleflight, retries/deadlines/cancel |
| browser.rs | Native CDP websocket, reuse Chromium process, session scoping/cleanup, provider fallback/login; native request/cosmetic adblock, guarded popups, sessionStorage/localStorage |
| domains.rs | Candidate domains, explicit overrides, verify redirect identity, compatible cache |
| auth.rs | Session status/login/account pagination |
| avs-parsers-rs/src/port.rs | Whole-page HTML→DTO boundary and iframe/direct source classification |
| rank-search-results-rs/src/port.rs | Existing deterministic ranking port, called directly without NAPI |
| storage.rs + storage-codec-rs/src/port.rs | Atomic JSON/settings/history and compatible GCM/CBC encrypted sessions |
| playback.rs | Stream validation, external runtime discovery/install, private temp context, child lifecycle |
| metadata.rs, presence.rs, update.rs | Optional bounded enrichment, best-effort Discord worker, update check |

Browser fallback uses external Chromium with native Rust CDP; no Playwright/Node business fallback. Browser fetch operations serialize within reused process to keep session/page isolation. HTTP catalog tasks are bounded (1–4); pacing applies per host. Actual behavior/effect tests use local HTTP fixtures; network reachability remains provider dependent.

## Player contract

Rust encodes StreamInfo in `NEKOSTREAM_CLI_STREAM`; version1session snapshot is a private temporary JSON file passed via `NEKOSTREAM_CLI_CONTEXT_FILE`. The child receives explicit data dir/debug settings; context is deleted after child termination. Player loads `player-context.cjs` and standalone `player-runtime/*.cjs`; no `dist/storage`/TypeScript CLI dependency. Sessions/localStorage remain scoped by policy.

`player-main.js`, `player.html`, `webview-preload.js`, `isolate.js/css` retain iframe isolation and provider-specific behavior. HDX/DU never require conversion to mpv/direct media. Direct HLS alone may use the validated `nekostream-media` protocol with ranged responses and rewritten playlists. ArtPlayer/HLS.js/Eruda ship as player assets; debug is opt-in.

## Distribution and references

The app binary is built directly with Cargo. Node/npm under `player/` remain build and test tooling for the player policy and bundled ArtPlayer/HLS.js/Eruda assets; they do not provide a CLI package or launch path. `node scripts/package-rust.mjs` creates a native archive with the Rust binary and iframe player assets, without a Node CLI or local server. Browser and Electron remain external runtime requirements. Rust Anything harnesses and migration references are verification materials; production CLI behavior runs in Rust.

See [TEST_INFRA.md](TEST_INFRA.md), [MAP](rust/MAP.md) and [HANDOFF](rust/HANDOFF.md) for evidence and remaining acceptance gaps. A successful compilation, fixture test or configured CI target alone does not prove remote playback or platform support.

Các source TypeScript tối thiểu trong `rust/reference/` chỉ là đầu vào kiểm chứng Rust Anything; chúng không chứa launcher npm hoặc runtime fallback. Mã npm CLI đầy đủ nằm trên nhánh `npm-version`. Tất cả assets player và manifest frontend riêng nằm ở `player/`. Đánh giá runtime thay Electron: [player/RUNTIME.md](player/RUNTIME.md).
