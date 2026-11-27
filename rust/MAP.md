# Bản đồ CLI Rust / AnimeVietsub + Anime47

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
| U09 Anime47 | gated parsers + native API integration | rust/parsers-rs gate2357/2357; current API/JWT refresh/metadata/episodes/account; filter catalog/upcoming với totals/pagination; real Rust watch3/3mẫu NF/FE1080p, phụ đề Việt, pause/seek/resume/close/history; không phải long soak/toàn catalog |
| U10 Native browser adblock / terminal / player UI | implemented/tested | Native CDP filtering/cosmetics, sessionStorage replay, published npm theme + paginated catalog/full-metadata PTY smoke, compact Material3 player, HDX numeric-success fix + live decode; current local playback4/4branches |
| U08 metadata/presence/distribution | implemented; final evidence in HANDOFF | Optional services unit tests, native launcher, release packaging, CI Linux+Windows; platform/live limits explicit |

Đội agent: animevietsub_review (parsers/CLI/player tests), rust_research (transport/CDP/AVS), storage_port (codec/services/process contract), benchmark_finish (final performance/default smoke), runtime_audit (installer/player proxy), root (integration/lift/native package/docs). Các agent cũ không có tools khi resume; root và agent mới tiếp tục kiểm chứng, không coi báo cáo chưa chạy là kết quả.

App-lift đã pass trên bản sao độc lập. Exact snapshots của gated Rust sources được kiểm byte equality bằng scripts/sync-rust-ports.mjs; không nối NAPI/Node trong production. TypeScript giữ làm reference. Chỉ wired process-contract crate được app_lift chuyển harness thành pure library; các harness khác giữ nguyên phục vụ đối chiếu.

Ngoài scope: port/update AnimeHay, desktop shell, local web/API/frontend, watch party/tunnel/voice, đổi HDX/DU sang mpv, macOS/ARM release. Chi tiết kết quả và acceptance còn mở: [HANDOFF](HANDOFF.md).

Yêu cầu mở rộng mới: Anime47 không còn deferred. Đội agent `anime47_full`, `browser_adblock`, `hdx_player_ui` và root triển khai API/auth/metadata, chặn quảng cáo native và theme/iframe UI; các giới hạn remote authentication ghi trong HANDOFF.

Cập nhật 2026-11-27: `a47_catalog`, `a47_stream_fix`, `player_material3` và root triển khai danh mục/metadata, stream API thật và player Material 3. Anime47 không còn chỉ mở toàn bộ watch page như một server; `jwplayer`/HLS được resolve native, actual iframe vẫn giữ nguyên. Đã sửa Electron referrer502 và PNG bọc MPEG-TS trên CDN FE có phạm vi cho phép. Phiên đăng nhập đã lưu hoạt động cho API và real Rust watch3/3mẫu1080p/âm thanh/phụ đề Việt; báo cáo research/anime47-live-{tongari,one-piece,steel-ball-run}.json giữ riêng với discovery/HTTP probes, không suy thành toàn catalog hoặc long soak.
