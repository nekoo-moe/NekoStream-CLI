# NekoStream CLI

CLI Rust để tìm, scrape và xem AnimeVietsub và Anime47. HDX và DU tiếp tục phát **iframe** qua runtime Electron riêng. App desktop, website/API local và watch party đã bị xóa. Anime47 đã tích hợp API hiện tại và đăng nhập native; AnimeHay vẫn tạm hoãn (`provider_deferred`).

## Cài bản phát hành Rust

Linux x64:

```sh
curl -fsSL https://github.com/nekoo-moe/NekoStream-CLI/releases/latest/download/install.sh | sh
```

Windows x64 (PowerShell):

```powershell
irm https://github.com/nekoo-moe/NekoStream-CLI/releases/latest/download/install.ps1 | iex
```

Installer tải archive theo hệ điều hành, xác minh SHA-256, cài lệnh `nekostream` toàn cục cho tài khoản hiện tại và giữ assets của iframe player cạnh binary. Linux đặt lệnh tại `~/.local/bin`; nếu thư mục này chưa có trong `PATH`, thêm nó rồi mở terminal mới. Windows cập nhật `PATH` của tài khoản; terminal hiện tại cũng dùng được ngay.

Muốn ghim phiên bản cụ thể, đặt `NEKOSTREAM_VERSION=v2026.11.1` trước khi chạy installer. Rust CLI không cần Node/npm để chạy. Chromium và Electron vẫn là runtime ngoài; cài Electron bằng `nekostream runtime install` sau khi cài CLI.

GitHub Release chứa archive Linux x64 và Windows x64 cùng file SHA-256. Mỗi tag `v*` sẽ build, kiểm thử và phát hành tự động khi version tag khớp với `rust/app/Cargo.toml`.

## Chạy từ source

Cần Rust >=1.97. Node >=22.12/npm chỉ dùng để build assets iframe và chạy kiểm thử player; bản CLI đã phát hành là binary Rust. Chromium/Chrome cần cho provider chặn HTTP; Electron cần cho playback.

```bash
npm ci --ignore-scripts
npm run build
cargo run --release --manifest-path rust/app/Cargo.toml -- help
cargo run --release --manifest-path rust/app/Cargo.toml -- doctor --json
```

`npm run build` chỉ tạo policy/assets cho iframe player. Mã nghiệp vụ CLI nằm trong Rust; TypeScript CLI/npm launcher đã được gỡ khỏi `main`. Dùng `cargo run --release --manifest-path rust/app/Cargo.toml -- ...` khi chạy từ source, hoặc cài binary phát hành bằng lệnh ở trên.

## Sử dụng

```bash
nekostream search "one piece" --json
nekostream detail <anime-id> --enrich --json
nekostream episodes <anime-id> --json
nekostream servers <episode-id-or-url> --json
nekostream watch <anime-id> --episode 1 --server HDX
nekostream watch <anime-id> --episode 1 --server DU
nekostream scrape home --section trending --json
nekostream scrape catalog --max-pages 20 --concurrency 2 --jsonl > anime.jsonl
nekostream scrape catalog --start-page 21 --max-pages 20 --jsonl >> anime.jsonl
nekostream auth login
nekostream --provider anime47 search "one piece" --json
nekostream --provider anime47 auth login
nekostream --provider anime47 catalog --section latest --page 1 --json
nekostream --provider anime47 catalog --section upcoming --page 1 --json
nekostream --provider anime47 detail <anime-id> --json
nekostream --provider anime47 episodes <anime-id> --json
nekostream --provider anime47 servers <episode-id-or-url> --json
nekostream --provider anime47 watch <anime-id> --episode 1 --server 1
nekostream account favorites --all --json
nekostream history list --json
nekostream settings set autoPlayNext true
nekostream domains --refresh --json
```

Chạy không có command trong TTY mở menu với theme đã chuyển từ giao diện CLI cũ: logo xám, điểm nhấn tím, thanh chọn cam, card căn giữa và tự căn khi resize. Hỗ trợ lọc không dấu, phím ↑↓/1–9/Enter/Esc và đổi provider ngay trong menu; `NO_COLOR`/`TERM=dumb` bỏ màu. Menu Anime47 có **Toàn bộ anime** và **Sắp ra mắt**, cùng trang tiếp/trước/đến trang. Danh mục lấy từ API filter có tổng số phim/trang thật; lần kiểm ngày 2026-11-27 trả 7.809 phim trên 326 trang và 21 phim sắp chiếu. Card giữ loại phim, số tập hiện tại/tổng, ngôn ngữ phụ đề và trạng thái. Chọn **Thông tin đầy đủ** để cuộn mô tả, studio, thể loại, lịch phát và các metadata provider cung cấp; phim sắp chiếu không tự chuyển vào player.

Anime47 yêu cầu phiên đăng nhập cho metadata/tập và API stream. Phiên CLI đã lưu được dùng thành công để lấy metadata và danh sách server thật; không cần đăng nhập lại khi phiên còn hợp lệ. Nếu chưa có phiên hoặc refresh hết hạn, dùng **Tài khoản** trong menu hoặc `nekostream --provider anime47 auth login`. Server được lấy từ API từng tập: `jwplayer`/HLS chuyển qua media proxy của player, iframe thật tiếp tục dùng iframe. Không còn đưa toàn bộ trang watch vào một iframe giả định.

Trình phát dùng Material Design 3 gọn: app bar 48px, màu semantic trung tính/teal, trạng thái tải/lỗi có nút thử lại, focus bàn phím rõ và hỗ trợ reduced motion. Giao diện đã kiểm ở cửa sổ 560×360, 660×400 và 1280×720. Kiểm thử local đã phát video/âm thanh và pause/seek/resume cho HDX, DU, direct video và Anime47 iframe. Rust `watch` cũng đã phát liên tục video/âm thanh 1080p và phụ đề Việt từ Anime47 thật cho One Piece tập1, Tongari tập2 và Steel Ball Run tập1; pause/seek/resume, đóng player và lưu history đều pass. Đây là ba mẫu playback, chưa phải kiểm toàn bộ catalog hoặc xem dài hạn.

Chạy không có command trong TTY mở menu. `nekostream help` và `<command> --help` mô tả giao diện mới; root `--help`/`--version` giữ output tương thích cũ. Automation dùng `--json`, watch cần chỉ rõ episode/server; thao tác xóa/reset cần `--yes` khi không có TTY. Exit codes: 0 thành công, 1 runtime/network, 2 usage/provider hoãn, 3 cần đăng nhập, 4 không tìm thấy, 130 bị hủy. JSON dùng envelope `schemaVersion: 1`; dữ liệu ra stdout, lỗi/tiến độ ra stderr.

## Runtime và dữ liệu

```bash
nekostream runtime install
nekostream runtime status --json
nekostream doctor --json
```

Có thể đặt `NEKOSTREAM_CHROMIUM` đến Chrome/Chromium và `NEKOSTREAM_ELECTRON_PATH` đến Electron có sẵn. `--player-dir` / `NEKOSTREAM_PLAYER_DIR` chọn thư mục player; `--data-dir` / `NEKOSTREAM_DATA_DIR` chọn dữ liệu. `--base-url https://...` override origin cho một lần chạy, hoặc lưu bằng `settings set providerDomains.animevietsub https://...`.

Mặc định dữ liệu ở `~/.nekostream-cli/`. Rust giữ schema settings/history/session, đọc AES-GCM và CBC legacy, giữ dữ liệu provider đang hoãn. Lịch sử tối đa100mục. Login tương tác mở Chromium riêng có chặn request quảng cáo, banner nổi và popunder; không đợi ảnh quảng cáo tải xong, vẫn giữ CAPTCHA/OAuth/form đăng nhập. Bộ lọc native được nhúng sẵn, không tải extension khi khởi động; session mã hóa trên máy. AniList enrichment và Discord Presence là tùy chọn; thất bại không chặn scrape/playback. Debug player qua `settings set debugMode true`.

## Gói native

```bash
npm run package:rust
```

Tạo archive và SHA256 trong `release/`, chứa binary Rust cùng `player/` và assets cần thiết; không chứa `dist/` hoặc Node CLI. Giải nén và chạy binary trực tiếp, không cần Node/npm cho nghiệp vụ. Chromium và Electron là runtime ngoài tiến trình; gói không phải một binary tự chứa mọi thứ. CI có Linux x64 và Windows x64; kết quả thực nghiệm hiện tại ghi trong [HANDOFF](rust/HANDOFF.md), không suy từ workflow thành Windows đã kiểm thử.

## Kiểm chứng và hiệu năng

```bash
npm run check
npm run check:rust
node scripts/test-iframe-player.mjs
```

`npm run check` kiểm player policy/context/proxy; `npm run check:rust` kiểm mã CLI Rust. `check:rust` chạy fmt, clippy với warnings là lỗi, unit tests và local HTTP/CLI integration tests. Browser/live/benchmark tests opt-in; xem [TEST_INFRA.md](TEST_INFRA.md). Parser/storage/legacy CLI contract được record/diff/gate bằng Rust Anything; ranking Rust cũ được giữ nguyên.

Số đo và giới hạn nằm trong [rust/research](rust/research), [parser benchmark](rust/avs-parsers-rs/parser-benchmark.json) và [migration status](rust/HANDOFF.md). Benchmark31lượt cùng HTML/Chromium có p50warm2.572→469ms (5,49×), browser launches31→1, nội dung và request counts bằng nhau. Đây là browser lifecycle local, không phải tốc độ mạng live. Parser benchmark riêng cũng không đại diện cho mạng/provider. DU từ provider thật đã decode video1920×1080 và audio trong iframe; HDX đã được sửa nhận diện API `success: 1` và kiểm tra phát iframe từ nguồn thật (Dandadan); contract/synthetic playback cảHDX/DU cũng pass. Anime47 catalog/metadata/API stream thật đã được kiểm với phiên CLI đã đăng nhập. Lỗi Electron referrer gây502 đã sửa; media proxy chỉ gỡ PNG bọc MPEG-TS khi xác minh đúng cấu trúc trên CDN FE được cho phép. Playback thật pass3/3mẫu: [One Piece](rust/research/anime47-live-one-piece.json), [Tongari](rust/research/anime47-live-tongari.json), [Steel Ball Run](rust/research/anime47-live-steel-ball-run.json), gồm video/audio tăng liên tục, phụ đề Việt, pause/seek/resume và history. Xem thêm [catalog](rust/research/anime47-catalog-current.json) và [stream discovery](rust/research/anime47-stream-discovery.json).

[Kiến trúc](ARCHITECTURE.md) · [Kế hoạch](rust/CLI_MIGRATION_PLAN.md) · [Quyết định](rust/DECISIONS.md) · [Bản đồ](rust/MAP.md)

## Miễn trừ trách nhiệm

- Dự án **không** lưu trữ, phát tán hoặc sở hữu bất kỳ nội dung video nào.
- NekoStream CLI là client kết nối trực tiếp từ máy người dùng đến provider — **không có server trung gian**.
- Dự án không thu thập dữ liệu cá nhân. Toàn bộ lịch sử và session nằm trong `~/.nekostream-cli/` trên máy bạn.
- Vui lòng sử dụng có trách nhiệm và tuân thủ điều khoản của từng provider.

> [!CAUTION]
> ### TUYÊN BỐ MIỄN TRỪ TRÁCH NHIỆM PHÁP LÝ (DISCLAIMER)
>
> 1. **Sử dụng với rủi ro tự chịu (As-Is):** Mã nguồn này được cung cấp theo nguyên trạng "như hiện có" mà không có bất kỳ sự đảm bảo nào, dù là rõ ràng hay ngầm định, bao gồm nhưng không giới hạn ở các bảo đảm về khả năng thương mại hoặc tính phù hợp cho một mục đích cụ thể.
> 2. **Giới hạn trách nhiệm:** Trong mọi trường hợp, **NekoTech** cũng như các thành viên phát triển không chịu trách nhiệm pháp lý đối với bất kỳ khiếu nại, thiệt hại hoặc tổn thất nào (bao gồm tổn thất dữ liệu, lỗ hổng bảo mật, hoặc thiệt hại về tài chính) phát sinh từ hoặc có liên quan đến việc sử dụng, sửa đổi, hoặc phân phối mã nguồn này.
> 3. **Không hỗ trợ pháp lý:** Việc bạn sử dụng lại mã nguồn để vận hành các dịch vụ công cộng hoặc thương mại tự chịu hoàn toàn trách nhiệm trước pháp luật hiện hành. NekoTech không có nghĩa vụ bảo vệ, can thiệp hoặc chịu trách nhiệm thay cho bất kỳ hành vi vi phạm bản quyền hay pháp lý nào từ phía bên thứ ba.

<div align="center">

</div>
