# Bản đồ CLI Rust / AnimeVietsub + Anime47

## Migration player mới — 2026-11-28

Yêu cầu mới **bỏ Electron hoàn toàn**, vẫn giữ HDX/DU iframe và cả hai provider.
[PLAYER_MIGRATION_PLAN](PLAYER_MIGRATION_PLAN.md) là kế hoạch hiện hành cho player;
[ADR-010/011](DECISIONS.md#adr-010-bỏ-electron-giữ-iframe) thay thế các quyết định
giữ Electron cũ. Những kết quả bên dưới là bằng chứng của CLI/player cũ, không
chứng minh CEF host mới đã phát phim thành công.

| Unit mới | Trạng thái | Gate tiếp theo |
| --- | --- | --- |
| P0 CEF feasibility | implemented locally; Linux fixture verified | codec-enabled bundle, HDX/DU + NF/FE thật trên Linux/Windows; response/origin/streaming |
| P1 player characterization | implemented | deterministic network/media/window fixtures và browser assertions |
| P2A policy/session | gate pass | Rust Anything policy/adblock recordings và native context tests |
| P2B media transport | gate pass | Rust media transforms + native streaming/Range/error tests |
| P2C window/frame/UI | implemented; Linux direct+nested fixture pass | renderer tests pass; live provider playback và Windows còn thiếu |
| P3 provider integration | Linux HDX + Anime47 FE pass; matrix open | DU upstream verification, NF và Windows cần native evidence |
| P4 live/hardening/update | in progress | codec/sandbox matrix, provider soak, update/restart trên archive native |
| P5 Electron removal/release | source cutover done; publish blocked | Cargo-only package, không Electron/Node process hoặc fallback; release matrix còn mở |

Đã triển khai native helper CEF và các gate pure Rust. Playback native trực tiếp trên
provider, codec/sandbox và Windows vẫn là acceptance mở; `cargo xtask verify-release`
chặn publish cho tới khi pin bundle được đánh dấu `verified`. Không dùng báo cáo
Electron lịch sử để thay thế các gate này.
Không giới hạn số crates; dùng library phù hợp cho adblock/HLS/IPC/streaming thay vì
tự viết lại để giữ dependency count thấp.

## Kết quả migration CLI trước đó

Yêu cầu và thứ tự kế hoạch: [CLI_MIGRATION_PLAN](CLI_MIGRATION_PLAN.md). Quyết định: [DECISIONS](DECISIONS.md), rules giữ iframe: [RULES](RULES.md). Người dùng đã yêu cầu thực hiện toàn bộ plan với đội agent (2026-11-27).

| Đơn vị | Trạng thái implementation | Bằng chứng |
|---|---|---|
| Desktop/local website/watch party cleanup | done | Files/build/routes/deps riêng đã xóa; package allowlist cấm tái xuất |
| W0 characterization/research | implemented | Offline profile, original process recordings, HTTP/CLI fixture contracts, live scrape và synthetic playback riêng |
| Ranking đã có | preserved existing port | Rust Anything gate319/319; historical benchmark không phải speedup mới |
| U01/U02 AVS parsers/stream policy | gated | diff372/372, gate; iframe HDX/DU preserved; production scraper0.27 khớp harness |
| U03 HTTP/domains | implemented/tested | Local deadlines/cancel/cache/coalescing/pacing, fresh-default live smoke |
| U04 storage/codec | gated + module tests | diff313/313; GCM/CBC synthetic TS↔Rust; deferred data preserved |
| U05 CDP/auth/lists | implemented/tested | Reused real Chromium, account pagination local tests; saved real Anime47 session works for API; fresh interactive login/account-list acceptance remains separate |
| U06 AVS engine/scrape | implemented/tested | Home/search/detail/episodes/servers/DU resolve live; bounded catalog/JSONL/resume cursor |
| U07 Rust CLI/player handoff | lifted/tested | CLI-contract gate250/250 before pure Rust lift, replay5/5fallback0; local executable contracts; iframe runtime external |
| U09 Anime47 | gated parsers + native API integration | rust/parsers-rs gate2357/2357; current API/JWT refresh/metadata/episodes/account; filter catalog/upcoming với totals/pagination; pre-CEF Rust CLI watch3/3mẫu NF/FE1080p, phụ đề Việt, pause/seek/resume/close/history; không phải native acceptance/long soak/toàn catalog |
| U10 Native browser adblock / terminal / player UI | implemented/tested | Native CDP filtering/cosmetics, sessionStorage replay, paginated catalog/full-metadata PTY smoke, compact Material3 player, HDX numeric-success fix; Linux CEF direct+nested playback fixtures pass, live provider and Windows remain open |
| U08 metadata/presence/distribution | implemented; final evidence in HANDOFF | Optional services unit tests, native launcher, release packaging, CI Linux+Windows; platform/live limits explicit |

Đội agent: animevietsub_review (parsers/CLI/player tests), rust_research (transport/CDP/AVS), storage_port (codec/services/process contract), benchmark_finish (final performance/default smoke), runtime_audit (installer/player proxy), root (integration/lift/native package/docs). Các agent cũ không có tools khi resume; root và agent mới tiếp tục kiểm chứng, không coi báo cáo chưa chạy là kết quả.

App-lift đã pass trên bản sao độc lập. Exact snapshots của gated Rust sources được kiểm byte equality bằng `cargo xtask verify-ports`; không nối NAPI/Node trong production. TypeScript giữ làm reference. Chỉ wired process-contract crate được app_lift chuyển harness thành pure library; các harness khác giữ nguyên phục vụ đối chiếu.

Ngoài scope: port/update AnimeHay, desktop shell, local web/API/frontend, watch party/tunnel/voice, đổi HDX/DU sang mpv, macOS/ARM release. Chi tiết kết quả và acceptance còn mở: [HANDOFF](HANDOFF.md).

Yêu cầu mở rộng mới: Anime47 không còn deferred. Đội agent `anime47_full`, `browser_adblock`, `hdx_player_ui` và root triển khai API/auth/metadata, chặn quảng cáo native và theme/iframe UI; các giới hạn remote authentication ghi trong HANDOFF.

Cập nhật 2026-11-27: `a47_catalog`, `a47_stream_fix`, `player_material3` và root triển khai danh mục/metadata, stream API thật và player Material 3. Anime47 không còn chỉ mở toàn bộ watch page như một server; `jwplayer`/HLS được resolve native, actual iframe vẫn giữ nguyên. Các báo cáo Electron cũ cho thấy provider contract nhưng không phải native CEF acceptance. Native CEF phải chạy lại One Piece/Tongari hoặc mẫu tương đương với codec/sandbox trên package mới trước khi đánh dấu release.
