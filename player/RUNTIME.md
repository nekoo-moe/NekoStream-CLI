# Playback runtime

Mục tiêu hiện hành: **thay toàn bộ host Electron bằng Rust**, giữ HDX/DU iframe
và playback AnimeVietsub/Anime47. Kế hoạch chi tiết:
[PLAYER_MIGRATION_PLAN](../rust/PLAYER_MIGRATION_PLAN.md),
[nghiên cứu engine/crates](../rust/research/rust-player-webview.md),
[ADR-010/011](../rust/DECISIONS.md#adr-010-bỏ-electron-giữ-iframe).

## Runtime hiện có

Source hiện vẫn gọi Electron ngoài tiến trình qua `nekostream runtime install`
hoặc `NEKOSTREAM_ELECTRON_PATH`. `src/playback.rs` lo discovery, private session
handoff, download và launch; `player-main.js` giữ session/network/window logic.
Chưa có backend CEF mới được triển khai hoặc kiểm thử playback.

Đây là baseline để ghi nhận hành vi. Những báo cáo phát phim Electron đã có không
chứng minh Rust host thay thế đã hoạt động.

## Target trong kế hoạch

Ưu tiên crate [`cef`](https://github.com/tauri-apps/cef-rs) cùng matching Chromium
bundle. Rust quản lý cửa sổ, session, policy, adblock, media và lifecycle. Installer
và updater cài nguyên bundle; không yêu cầu người dùng cài Electron/Node/CEF thủ công.
CEF/Chromium vẫn là engine native C++, iframe vẫn chạy JavaScript của provider;
không gọi toàn bộ browser engine là Rust hoặc hứa một binary tự chứa mọi thứ.

Không giới hạn số packages. Dùng các crate phù hợp như `adblock`, `m3u8-rs`,
`bytes`/`tokio-util`, `interprocess`, `tracing` thay vì tự viết các thư viện tương
đương. Giữ CLI và helper player trong root Cargo project; không tạo desktop catalog
hoặc local website.

Wry/WebView hệ thống đã được nghiên cứu nhưng không ưu tiên vì gap response-header
handling/bindings trên Linux. CDP Chromium cho scraper/login là subsystem riêng;
không coi việc đổi launcher sang Chrome là đã port player sang Rust.

## Điều kiện chuyển runtime

1. Có codec-enabled CEF bundle thực sự decode H.264/AAC trên Linux và Windows;
   bindings/engine/API hash, sandbox và resources được đóng gói đúng.
2. `ResourceHandler` trả response theo original URL, async Read/Skip/Cancel,
   cookie/referrer/redirect semantics đúng. `OnResourceResponse` là read-only,
   không phải thay thế trực tiếp cho Electron `onHeadersReceived`.
3. Giữ parent provider page + iframe HDX/DU, document-start storage và nested
   cross-origin frames; không ép direct extraction/mpv.
4. Phát thật HDX/DU và Anime47 NF/FE, có video/audio, phụ đề, pause/seek/resume,
   fullscreen, close/history; chạy matrix Linux/Windows bằng native package.
5. Rust Anything pure-unit diff/gate, package/update/restart tests và benchmark cùng
   workload pass. Không coi fixture/HTTP 200/cargo build là bằng chứng playback thật.

Sau các gate mới cutover và xóa Electron host, dependency, installer/discovery và
tooling liên quan. Bản cuối không fallback Electron. Nếu codec/network/iframe còn
lỗi, backend giữ trạng thái blocked và không được phát hành như đã hoàn thành.
