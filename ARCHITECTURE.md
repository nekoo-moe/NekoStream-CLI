# Kiến trúc NekoStream CLI

## Desktop Rust

Theo ADR-012, [desktop/](desktop/README.md) là thành viên workspace độc lập.
eframe/egui sở hữu cửa sổ. Worker Tokio giữ client và phiên, trả dữ liệu hiển thị
theo ID yêu cầu qua kênh có giới hạn. Hàng gợi ý được tạo trên máy từ hai danh
sách và lịch sử của cùng nguồn. CLI và desktop dùng chung `src/watch.rs`,
`src/storage.rs` và `src/playback.rs`. Chỉ tiến trình player tải CEF.
Giao diện Electron cũ và máy chủ web cục bộ vẫn đã được gỡ.

## CLI và trình phát

Nghiệp vụ CLI/AnimeVietsub/Anime47/AnimeHay chạy bằng Rust tại root (`Cargo.toml`, `src/`, `tests/`). TypeScript CLI đã được gỡ khỏi `main`; các asset JavaScript còn lại chỉ là giao diện iframe chạy bên trong native CEF player. Standalone desktop shell, local web/API, watch party và build riêng của chúng đã bị xóa. HDX/DU và AnimeHay AHS/HY tiếp tục là iframe thật trong CEF.

```text
Rust `nekostream` executable → Rust provider, scraping and CLI logic
                              ├─ clap commands / interactive menu
                              ├─ ProviderClient → AvsClient / Anime47Client → pooled HTTP / Chromium CDP
                              ├─ gated HTML parsers / search ranking
                              ├─ compatible encrypted storage
                              ├─ optional AniList / Discord
                              └─ private session snapshot + StreamInfo
                                  → nekostream-player (Rust + CEF)
                                  → embedded index.html / CEF frame tree / iframe HDX, DU
```

## Module Rust

| Module | Trách nhiệm |
|---|---|
| main.rs, cli.rs, interactive.rs | Command dispatch, JSON, TTY prompts, browse/watch/account/settings |
| provider.rs, anime47.rs | Native dispatch, current Anime47 API, metadata/episodes/account/session and authenticated stream resolution |
| terminal.rs | Published CLI theme, centered searchable menus, Unicode widths, resize, progress and color policy |
| avs.rs | Home/search/detail/episodes/servers/resolve/schedule/genres, bounded catalog |
| animehay.rs, animehay/parsers.rs | HTML metadata/catalog/episodes, checker animehay.tv, complete per-episode server map, cookie login, follow/history/notification API |
| transport.rs | Pooled reqwest, atomic350ms/host scheduling, TTL/singleflight, retries/deadlines/cancel |
| browser.rs | Native CDP websocket, reuse Chromium process, session scoping/cleanup, provider fallback/login; native request/cosmetic adblock, guarded popups, sessionStorage/localStorage |
| domains.rs | Candidate domains, explicit overrides, verify redirect identity, compatible cache |
| auth.rs | Session status/login/account pagination |
| avs-parsers-rs/src/port.rs | Whole-page HTML→DTO boundary and iframe/direct source classification |
| rank-search-results-rs/src/port.rs | Existing deterministic ranking port, called directly without NAPI |
| storage.rs + storage-codec-rs/src/port.rs | Atomic JSON/settings/history and compatible GCM/CBC encrypted sessions |
| playback.rs | Stream validation, native helper/CEF bundle discovery, private temp context, child lifecycle |
| metadata.rs, presence.rs, update.rs | Optional bounded enrichment, best-effort Discord worker, update check |

Browser fallback uses external Chromium with native Rust CDP; no Playwright/Node business fallback. Browser fetch operations serialize within reused process to keep session/page isolation. HTTP catalog tasks are bounded (1–4); pacing applies per host. The playback helper uses a pinned codec-enabled CEF/Chromium bundle and keeps provider iframe origins intact. Actual behavior/effect tests use local HTTP fixtures; remote reachability, codecs and platform support remain acceptance gates.

## Player contract

Rust encodes StreamInfo and writes a version-1 session snapshot to a private temporary file. The native helper receives that file and the matching CEF directory through explicit arguments; the CLI removes the snapshot after the helper terminates. Renderer context is passed through CEF `extra_info`, never through renderer argv or an untrusted global file. Sessions/localStorage remain scoped by policy.

`src/player/assets/index.html`, `player.js` and the embedded CSS/vendor assets retain iframe isolation and provider-specific behavior. HDX/DU never require conversion to mpv/direct media. Direct HLS alone may use the validated `nekostream-media` protocol with ranged responses and rewritten playlists. HLS.js ships as a player asset; debug is opt-in.

## Distribution and references

The app, native player helper and embedded iframe assets are built directly with Cargo. Main has no Node/npm build path, CLI package or Electron runtime. `cargo xtask package` creates an archive containing the Rust binaries and matching CEF resources, without a local server. Rust Anything harnesses and migration references are verification materials; production CLI and playback orchestration run in Rust.

See [TEST_INFRA.md](TEST_INFRA.md), [MAP](MAP.md) and [HANDOFF](HANDOFF.md) for evidence and remaining acceptance gaps. A successful compilation, fixture test or configured CI target alone does not prove remote playback or platform support.

Các source TypeScript tối thiểu trong `reference/` chỉ là đầu vào kiểm chứng Rust Anything; chúng không chứa launcher npm hoặc runtime fallback. Mã npm CLI đầy đủ nằm trên nhánh `npm-version`. Asset iframe được nhúng tại `src/player/assets/`, còn helper native và packaging nằm trong Cargo project. Chi tiết CEF bundle và các gate còn mở: [TEST_INFRA.md](TEST_INFRA.md).
