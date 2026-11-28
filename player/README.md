# CLI iframe player

Đang lập kế hoạch thay host Electron bằng Rust theo yêu cầu mới:
[PLAYER_MIGRATION_PLAN](../rust/PLAYER_MIGRATION_PLAN.md). Các lệnh bên dưới mô tả
runtime hiện có; chưa phải hướng dẫn chạy backend Rust player mới.

Thư mục này chứa giao diện phát phim và tooling frontend riêng của CLI Rust. `package.json` là package **private**, chỉ để build policy/assets và kiểm thử player; không cung cấp lệnh npm CLI. Phiên bản CLI npm cũ được giữ ở branch `npm-version`.

CLI production nằm ở `Cargo.toml` và `src/` tại root repository. Chạy các lệnh dưới đây từ root:

```sh
cargo run --release -- help
npm ci --prefix player --ignore-scripts --include=optional
npm run build --prefix player
cargo run --release -- runtime install
cargo run --release -- runtime status --json
cargo run --release -- doctor --json
cargo run --release
```

`npm ci --ignore-scripts` không tải Electron bằng npm. `runtime install` của Rust cài runtime riêng và kiểm tra SHA-256 trước khi giải nén. Nếu đã có Electron, đặt `NEKOSTREAM_ELECTRON_PATH` đến executable; CLI sẽ dùng runtime đó. Không cần chạy player trực tiếp bằng npm hoặc Electron vì Rust chuẩn bị stream, cookies và session khi gọi `watch`.

HDX và DU tiếp tục dùng **iframe**. Nguồn HLS/MP4 dùng Artplayer/Hls.js và media transport của player. Đây là cửa sổ playback do CLI gọi, không phải app desktop catalog hoặc website local.

Kiểm tra frontend:

```sh
npm run check --prefix player
```

Node/npm cần cho phát triển frontend; người dùng bản release chạy binary Rust và runtime playback riêng. Đánh giá các lựa chọn thay Electron nằm trong [RUNTIME.md](RUNTIME.md).
