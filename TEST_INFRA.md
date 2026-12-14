# Kiểm thử Rust CLI và native CEF player

CLI và player host nằm trong Cargo project tại root. `nekostream` xử lý provider,
scraping, auth và terminal; `nekostream-player` là helper Rust dùng CEF/Chromium được
bundle. Player assets được nhúng trong `src/player/assets/`; main không cần Node/npm
cho build hoặc runtime phát hành.

## Kiểm tra mặc định

```sh
cargo xtask verify-ports
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

Rust Anything harnesses, recordings và gate evidence nằm trong `*-rs`.
`cargo xtask verify-ports` kiểm tra byte equality của các snapshot trong `src/compat`.
Không chỉnh recordings để ép port khớp.

| Suite | Phạm vi |
|---|---|
| `cargo test --locked --test anime47` | Catalog, metadata, tập/server mapping, auth và token refresh |
| `cargo test --locked --test animehay` | Metadata đầy đủ, numbered domains, tất cả server iframe, tập lẻ/SP, follow idempotency, account history và notification cursors |
| `cargo test --locked --test animehay_search` | Tên khác/tên Việt, thứ tự ranking, khử trùng và giới hạn kết quả AnimeHay |
| `cargo test --locked --test animehay_live -- --ignored --test-threads=1` | Opt-in: phiên AnimeHay riêng, account reads, phiên hết hạn/logout và ghi lại tập lịch sử có sẵn; xem `research/animehay-flow-verification.md` |
| `cargo test --locked --test transport_contract` | HTTP pacing/cache/cancellation, browser contract và các test live opt-in |
| `cargo test --locked --test native_player` | Fixture transport; ba test playback native mặc định được ignore |
| `cargo test --locked --test installers` | Cài mới/nâng cấp global command bằng release server local |
| `cargo test --locked --test update` | Checksum, stage/switch, restart và rollback native bundle |
| `cargo test --locked --test cleanup` | Dọn lần đầu sau nâng cấp, migration dữ liệu tạm cũ, giữ user data/bản phục hồi và hoãn dọn khi binary/profile còn được dùng |

## Native CEF helper

Dùng CEF archive đúng phiên bản và SHA-256 trong `cef-bundle.json`. Xem thông tin
bằng `cargo xtask cef-info --target linux-x64` hoặc `--target win32-x64`. Sau khi tải,
kiểm tra archive trước khi giải nén:

```sh
cargo xtask verify-cef --target linux-x64 --archive /absolute/path/to/pinned-cef.tar.bz2
```

`CEF_PATH` phải trỏ tới bundle đã giải nén và chuẩn bị theo layout của CEF bindings
(libraries/resources/locales ở root của bundle). Chạy helper checks riêng:

```sh
cargo clippy --locked --features cef-player --bin nekostream-player -- -D warnings
cargo test --locked --features cef-player --bin nekostream-player
cargo build --locked --features cef-player --bin nekostream-player
```

Trên Windows, build client DLL bằng `cargo build --release --locked -p nekostream-player-windows`. `cargo xtask package` ghép DLL với `bootstrap.exe` từ archive CEF đã xác minh; không chạy raw helper EXE từ Cargo thay cho bootstrap. Package phải có `nekostream-player.exe`, `nekostream-player.dll` và manifest cùng thư mục. Bootstrap sở hữu sandbox context và truyền nó vào Rust.

`tests/native_player.rs` có hướng dẫn đầy đủ cho direct fixture, nested cross-origin
iframe fixture và live provider. Ví dụ trên máy có display hoặc dưới `xvfb-run`:

```sh
NEKOSTREAM_NATIVE_FIXTURE_MP4=/absolute/path/to/90-second-h264-aac.mp4 \
  cargo test --locked --test native_player native_fixture_direct -- --ignored --nocapture

NEKOSTREAM_NATIVE_FIXTURE_MP4=/absolute/path/to/90-second-h264-aac.mp4 \
  cargo test --locked --test native_player native_fixture_nested -- --ignored --nocapture

NEKOSTREAM_NATIVE_PROVIDER=anime47 NEKOSTREAM_NATIVE_EPISODE=PUBLIC_EPISODE_ID \
NEKOSTREAM_NATIVE_SERVER=NF \
  cargo test --locked --test native_player native_live_provider -- --ignored --nocapture
```

Chọn helper bằng `NEKOSTREAM_PLAYER_PATH` và CEF bundle bằng `NEKOSTREAM_CEF_DIR` khi
cần. Helper cần `player-bundle.json` khớp CLI/CEF bên cạnh executable. Fixture video
cần tối thiểu 75 giây, H.264/AAC, để kiểm pause, seek +35 giây, resume và subtitle cues.
Report chỉ ghi metrics đã làm sạch; không ghi cookie, token hoặc signed URL.

Harness kiểm decoded/presented frames, audio bytes, time, pause/seek/resume, subtitle
cues và trusted shell close. Các counters không tự chứng minh âm thanh từ loa,
subtitle pixels, codec provenance, leak freedom hoặc toàn bộ matrix Linux/Windows.
`NEKOSTREAM_NATIVE_NO_SANDBOX_DIAGNOSTIC=1` chỉ cho fixture và không bao giờ tính là
acceptance.

### Window controls và icon của native player

Linux/X11 cần một window manager thật (ví dụ Metacity dưới Xvfb), `wmctrl`, Python
và `python3-xlib`. Không cần file video hoặc đăng nhập provider:

```sh
NEKOSTREAM_PLAYER_PATH="$PWD/target/debug/nekostream-player" \
NEKOSTREAM_CEF_DIR="$CEF_PATH" \
  cargo test --locked --test native_player native_window_maximize_fullscreen_and_icon -- --ignored --nocapture
```

Case này kiểm WM resize/maximize/restore, native window icon, favicon và nút fullscreen;
gửi phím X11 F11/Esc thật khi iframe khác origin có focus; kiểm fullscreen từ iframe,
thoát fullscreen không đóng player và giữ trạng thái maximized trước đó. Cả hai
provider dùng fixture có tài nguyên treo để không phụ thuộc `iframe.load`.
Đây là kiểm chứng Linux, không thay cho chạy playback/window acceptance trên Windows.

Logo chữ N có source vector tại `src/player/assets/icons/neko.svg`. Khi sửa source:

```sh
python3 tools/generate-player-icon.py
python3 tools/generate-player-icon.py --check
```

PNG 16/32/64/128/256 px được nhúng vào native helper; favicon SVG/PNG được phục vụ
qua local scheme. Script chỉ dùng Python standard library; build/runtime Rust không
cần Python hoặc một dependency tạo ảnh.

## Browser và provider opt-in

```sh
NEKOSTREAM_TEST_BROWSER=1 NEKOSTREAM_CHROMIUM=/path/to/chrome \
  cargo test --locked --test transport_contract

NEKOSTREAM_TEST_LIVE=1 NEKOSTREAM_CHROMIUM=/path/to/chrome \
  cargo test --locked --test transport_contract live_animevietsub_smoke -- --nocapture
```

Dùng data directory riêng. Phiên provider đã lưu có thể được đọc để resolve fresh
stream nhưng không được ghi secrets vào stdout/report. Chrome/CDP dùng cho scraper
và login là subsystem riêng, không phải bằng chứng playback CEF.

## Đóng gói và release

```sh
cargo build --release --locked --bin nekostream
cargo build --release --locked --features cef-player --bin nekostream-player
cargo xtask package --cef-dir /absolute/path/to/pinned-cef
cargo xtask check-package --directory release/nekostream-linux-x64
```

Archive Linux chứa CLI và helper Rust; Windows chứa CLI, bootstrap CEF và client DLL Rust. Cả hai kèm `player-bundle.json`, CEF libraries/resources/locales và license notices. Packaging so khớp từng file CEF staged với bytes trong archive pinned, đọc streaming; từ chối file bị sửa hoặc symlink. Package layout audit loại bỏ các file ngoài allowlist. Installer
và updater cài nguyên bundle; không cài runtime riêng hoặc gọi npm/Electron.

CI chỉ giữ kiểm tra/build/package Linux và Windows trong **Rust CLI**. Khi run
trên `main` thành công, publisher tái sử dụng artifact để phát hành, không build lại
và không chạy `cargo xtask verify-release`. Xem luồng phát hành và retry trong
[README](README.md#phát-triển).

Các workflow native acceptance, Windows harness và provider network diagnostics
đã được gỡ. Chạy kiểm thử installer/updater hoặc playback trên máy local khi cần;
[tools/acceptance/README.md](tools/acceptance/README.md) mô tả harness cập nhật.
Lệnh `cargo xtask verify-release` vẫn có thể dùng local để đối chiếu acceptance
đã ghi trong pin; nó không thuộc luồng publish tự động. Khi test Windows, khôi
phục User PATH sau kiểm installer để không thay môi trường lâu dài.

## Đọc bằng chứng

Kết quả trong `research/` phân biệt fixture, browser local, provider-live và
media-playback. Các báo cáo Electron là baseline lịch sử. Fixture network CEF tại
`research/cef-network-fixture.md` chứng minh network contract trong phạm vi test,
không chứng minh remote video/audio decode. Không gộp chúng thành tốc độ hoặc độ ổn
định chung cho mọi phim/server.

## Kiểm thử desktop

Chạy [các lệnh của desktop](desktop/README.md) riêng vì root là thành viên
mặc định của workspace. Dùng dữ liệu tạm khi thử đăng nhập, lịch sử và thoát.
Fixture của worker dùng HTTP loopback để kiểm tra chuyển đổi dữ liệu và luồng
chọn phim. Gói thử nghiệm phải qua `check-package --desktop` trên từng OS.
Tách kết quả fixture, chạy giao diện với nguồn thật và phát CEF thực tế.
Áp dụng các kiểm tra native player ở trên trước khi công bố hỗ trợ phát.
