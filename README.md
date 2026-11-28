<div align="center">

# NekoStream CLI

**Tìm anime. Khám phá nội dung. Xem ngay từ terminal.**

CLI viết bằng Rust dành cho AnimeVietsub và Anime47, với menu tương tác và đầu ra JSON cho automation.

[![Rust](https://img.shields.io/badge/Rust-1.97%2B-555555?logo=rust)](Cargo.toml)
[![License: MIT](https://img.shields.io/badge/License-MIT-5b8c85)](LICENSE)

[Cài đặt](#cài-đặt) · [Chạy từ source](#chạy-từ-source) · [Sử dụng](#sử-dụng) · [Phát triển](#phát-triển)

</div>

NekoStream kết hợp tìm kiếm, danh mục phân trang, metadata, quản lý phiên đăng nhập và phát phim trong một luồng làm việc. Chạy `nekostream` để mở menu, hoặc dùng từng command để lấy dữ liệu và viết script.

- **CLI native:** provider, scraping, auth và lưu trữ chạy trong Rust.
- **Danh mục đầy đủ:** duyệt anime mới, xu hướng và sắp chiếu; xem thông tin phim, tập và server.
- **Playback linh hoạt:** HDX/DU giữ nguyên iframe; HLS/MP4 dùng player phù hợp với stream provider trả về.
- **Dùng được trong script:** JSON/JSONL, exit code rõ ràng và concurrency có giới hạn.

| Provider | Trạng thái |
|---|---|
| AnimeVietsub | Tìm kiếm, danh mục, metadata, tập/server và playback |
| Anime47 | Danh mục phân trang, metadata, tài khoản và playback; cần đăng nhập cho các API được bảo vệ |
| AnimeHay | Tạm hoãn cập nhật |

Nhánh **`main`** chứa Rust CLI hiện tại. Phiên bản npm cũ được giữ tại **[`npm-version`](https://github.com/nekoo-moe/NekoStream-CLI/tree/npm-version)**. JavaScript/TypeScript trong [`player/`](player/) phục vụ trình phát iframe và công cụ build của nó.

## Cài đặt

Bản phát hành cung cấp **Linux x64** và **Windows x64**. Installer xác minh SHA-256, giữ assets cạnh binary và cài lệnh `nekostream` cho tài khoản hiện tại. Bản CLI phát hành chạy mà không cần Node/npm.

### Linux

```sh
curl -fsSL https://github.com/nekoo-moe/NekoStream-CLI/releases/latest/download/install.sh | sh
```

Lệnh được đặt tại `~/.local/bin/nekostream`. Nếu thư mục này chưa có trong `PATH`, thêm nó vào cấu hình shell để dùng trong các terminal sau.

### Windows · PowerShell

```powershell
irm https://github.com/nekoo-moe/NekoStream-CLI/releases/latest/download/install.ps1 | iex
```

Installer cập nhật `PATH` của tài khoản và terminal hiện tại. Có thể chọn phiên bản cụ thể bằng biến `NEKOSTREAM_VERSION`, ví dụ `v2026.11.2`, trước khi chạy installer.

### Mở CLI lần đầu

Cài sẵn Chrome/Chromium cho đăng nhập và browser fallback. Cài runtime trình phát, kiểm tra môi trường rồi mở menu:

```sh
nekostream runtime install
nekostream doctor --json
nekostream
```

Electron hiện là runtime trình phát riêng, được tải bởi `runtime install`; HDX và DU tiếp tục chạy bằng iframe. [Kế hoạch thay toàn bộ host Electron bằng Rust](rust/PLAYER_MIGRATION_PLAN.md) đã được tách riêng; backend mới đang ở giai đoạn thiết kế và kiểm chứng.

## Chạy từ source

Cần **Rust 1.97+**. **Node 22.12+ và npm** chỉ cần để build/kiểm tra assets của player. Crate Rust nằm ngay tại root repository.

```sh
git clone https://github.com/nekoo-moe/NekoStream-CLI.git
cd NekoStream-CLI
npm ci --prefix player --ignore-scripts --include=optional
npm run build --prefix player
cargo run --release -- runtime install
cargo run --release --
```

Muốn thử command riêng:

```sh
cargo run --release -- help
cargo run --release -- search "one piece" --json
cargo run --release -- doctor --json
```

Giữ thư mục `player/` cạnh source khi chạy từ checkout; dùng `--player-dir` nếu đặt assets ở vị trí khác.

## Sử dụng

### Tìm và xem phim

```sh
nekostream search "one piece"
nekostream detail "ANIME_ID" --enrich --json
nekostream episodes "ANIME_ID" --json
nekostream servers "EPISODE_ID_OR_URL" --json
nekostream watch "ANIME_ID" --episode 1 --server HDX
```

Thay các giá trị viết hoa bằng ID hoặc URL trả về từ provider. Với AnimeVietsub, chọn `--server DU` để dùng iframe DU. Chạy `nekostream` trong terminal để chọn phim, tập và server bằng menu.

Menu hỗ trợ phím ↑/↓, Enter, Esc, tìm không dấu và chuyển provider. `NO_COLOR` hoặc `TERM=dumb` tắt màu.

### Anime47

```sh
nekostream --provider anime47 auth login
nekostream --provider anime47 catalog --section latest --page 1 --json
nekostream --provider anime47 catalog --section upcoming --page 1 --json
nekostream --provider anime47 detail "ANIME_ID" --json
nekostream --provider anime47 episodes "ANIME_ID" --json
nekostream --provider anime47 servers "EPISODE_ID_OR_URL" --json
nekostream --provider anime47 watch "ANIME_ID" --episode 1 --server "SERVER_ID"
```

Dùng ID server từ kết quả `servers`. Phiên đăng nhập được lưu và tái sử dụng; khi cần kiểm tra hoặc đăng nhập lại, dùng `auth status` và `auth login` với cùng provider. Danh mục có tổng số trang; metadata hiển thị theo dữ liệu provider cung cấp.

### Scrape và automation

```sh
nekostream scrape home --section trending --json
nekostream scrape catalog --max-pages 20 --concurrency 2 --jsonl > anime.jsonl
nekostream scrape catalog --start-page 21 --max-pages 20 --jsonl >> anime.jsonl
nekostream account favorites --all --json
nekostream history list --json
```

`--json` trả envelope có `schemaVersion: 1`; `--jsonl` xuất từng bản ghi trên một dòng. Dữ liệu ra stdout, lỗi và tiến độ ra stderr. Catalog scraping cho phép concurrency từ 1 đến 4. Xem toàn bộ tùy chọn bằng `nekostream help` hoặc `nekostream <command> --help`.

| Exit code | Ý nghĩa |
|---|---|
| `0` | Thành công |
| `1` | Lỗi runtime hoặc mạng |
| `2` | Tham số không hợp lệ hoặc provider tạm hoãn |
| `3` | Cần đăng nhập |
| `4` | Không tìm thấy |
| `130` | Đã hủy |

## Runtime và cấu hình

### Cập nhật trong app

Menu chính kiểm tra phiên bản mới ở nền; thông báo xuất hiện khi menu được hiển thị
lại. Chọn **Cập nhật** để tải, xác minh SHA-256, cài và tự mở lại CLI. Provider,
thư mục dữ liệu, history và phiên đăng nhập được giữ lại.

```sh
nekostream update
nekostream update --check --json
```

`--check` chỉ kiểm tra; `update` cài bản mới và tự khởi động lại, không cần chạy lại
installer. Chưa có bản mới thì CLI báo đang dùng phiên bản mới nhất.

### Tùy chọn runtime

| Tùy chọn | Mục đích |
|---|---|
| `NEKOSTREAM_CHROMIUM` | Đường dẫn Chrome/Chromium dùng cho browser fallback và login |
| `NEKOSTREAM_ELECTRON_PATH` | Dùng Electron có sẵn thay cho runtime đã cài |
| `--player-dir` / `NEKOSTREAM_PLAYER_DIR` | Chọn thư mục assets trình phát |
| `--data-dir` / `NEKOSTREAM_DATA_DIR` | Chọn nơi lưu settings, history và session |
| `--base-url` | Override origin provider cho một lần chạy |

Mặc định dữ liệu nằm tại `~/.nekostream-cli/`; session được mã hóa trên máy. Browser login có bộ lọc quảng cáo tích hợp. AniList enrichment và Discord Presence là tùy chọn. Chạy `nekostream runtime status --json` để kiểm tra runtime hoặc `nekostream settings show --json` để xem cấu hình.

## Phát triển

```text
Cargo.toml / Cargo.lock   Crate Rust production
src/                     CLI, provider, browser, storage và playback handoff
tests/                   Rust unit/integration fixtures và command contracts
player/                  Giao diện iframe, media proxy và frontend tooling
scripts/                 Đồng bộ port và đóng gói bản native
rust/                    Rust Anything harnesses, recordings và migration evidence
```

Kiểm tra CLI và player:

```sh
node scripts/sync-rust-ports.mjs --check
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
npm run check --prefix player
```

Build archive cùng checksum:

```sh
cargo build --release --locked
node scripts/package-rust.mjs
```

Kết quả nằm trong `release/`. Workflow release kiểm tra tag khớp version trong `Cargo.toml`, build từng nền tảng và xuất assets lên [GitHub Releases](https://github.com/nekoo-moe/NekoStream-CLI/releases).

Các kiểm thử browser/live là opt-in. Kết quả fixture, playback thực tế và benchmark có phạm vi riêng; xem [hạ tầng kiểm thử](TEST_INFRA.md) và [migration evidence](rust/HANDOFF.md) để tái lập và đọc các giới hạn.

[Kiến trúc](ARCHITECTURE.md) · [Đóng góp](CONTRIBUTING.md) · [Player](player/README.md) · [Kế hoạch migration](rust/CLI_MIGRATION_PLAN.md)

## Giấy phép

[MIT](LICENSE) · © 2026 NekoTech LLC. NekoStream là client kết nối tới provider, không lưu trữ video. Quyền sử dụng nội dung và điều khoản truy cập thuộc từng provider.
