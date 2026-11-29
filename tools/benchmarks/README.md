# Benchmark npm CLI và Rust CLI

Script `npm-vs-rust.py` đo bốn tác vụ trên Linux, dùng binary Rust release và source
npm đã compile, không sửa source của hai implementation:

| Bài đo | npm | Rust |
|---|---|---|
| Version | `node bin/nekostream.js --version` | `nekostream --version` |
| Help | `node bin/nekostream.js --help` | `nekostream --help` |
| AVS: 48 phim | Adapter gọi `AnimeVietsubProvider.getHomeCards('latest', 1)` | `nekostream scrape home --section latest --json` |
| AVS: 500 tập | Adapter gọi `AnimeVietsubProvider.getEpisodes('benchmark-a1')` | `nekostream episodes benchmark-a1 --json` |

Bản npm cũ chỉ có menu tương tác, chưa có các subcommand lấy dữ liệu. Hai bài AVS
vì thế dùng adapter Node nhỏ gọi **API provider thật của bản npm**, trong khi Rust
chạy command public đầy đủ. Cả hai đều tính startup process/import, HTTP localhost,
parse, serialize JSON và kết thúc process. Đây là phép đo tác vụ process mới, không
phải microbenchmark parser thuần hoặc thời gian thao tác trong menu đã mở lâu.
Adapter nằm trong script để không cần thay đổi source npm.

## Tái lập

Cần Linux, Git, Node theo `engines` của bản npm (kết quả đã ghi dùng Node 22.23.4),
Python 3.10+ và GNU `/usr/bin/time`. Chạy từ root repository:

```sh
set -eu
npm_commit=f64ec3ea0d82e79ea699e4b1a619764fc9e3e8a7
rust_commit=ed44907efcef4cc903d1a5dc16c301260618f23b
benchmark_dir=$(mktemp -d)
mkdir "$benchmark_dir/npm"
git fetch origin npm-version
git archive "$npm_commit" | tar -x -C "$benchmark_dir/npm"
(cd "$benchmark_dir/npm" && npm ci --ignore-scripts --no-audit --no-fund && npm run build)
# Hoàn tất dependency bootstrap trước khi bắt đầu đo.
node "$benchmark_dir/npm/bin/nekostream.js" --version

gh release download v2026.11.5 --repo nekoo-moe/NekoStream-CLI \
  --pattern 'nekostream-linux-x64.tar.gz*' --dir "$benchmark_dir"
(cd "$benchmark_dir" && sha256sum -c nekostream-linux-x64.tar.gz.sha256)
tar -xzf "$benchmark_dir/nekostream-linux-x64.tar.gz" -C "$benchmark_dir"

python3 tools/benchmarks/npm-vs-rust.py \
  --rust-bin "$benchmark_dir/nekostream-linux-x64/nekostream" \
  --npm-root "$benchmark_dir/npm" \
  --rust-commit "$rust_commit" --npm-commit "$npm_commit" \
  --samples 50 --warmup 5 --output "$benchmark_dir/result.json"
```

Không chạy build/download hoặc workload nặng song song với benchmark. Script không
cần Cargo, không chạy `cargo xtask verify-release` và không cập nhật release.
Giữ `--output` bên ngoài file kết quả đã commit nếu chỉ muốn đo trên máy khác.
Hai tùy chọn commit là nhãn provenance do người chạy cung cấp; dùng đúng checkout
và release trong hướng dẫn trên. Script cũng ghi hash binary, package-lock và script.

## Phương pháp và kiểm tra

- 5 lần warmup cho mỗi implementation/bài, sau đó 50 mẫu latency và 50 mẫu RAM
  riêng biệt. Tiến trình chạy nối tiếp, luân phiên thứ tự npm/Rust theo từng mẫu.
- Latency dùng `perf_counter_ns`, từ lúc tạo subprocess đến khi kết thúc; stdin EOF,
  stdout/stderr qua pipe. Không thêm shell, `npm run`, `tsx` hoặc GNU time vào bài
  đo latency. Build và cài dependency nằm ngoài vùng đo.
- RAM là peak RSS của process qua GNU time `%M` (KiB chia 1024 thành MiB), lấy
  trong các lượt chạy riêng. Không phải RAM của Electron/CEF player hoặc tổng RAM
  cài đặt; so sánh CLI process khi chưa mở cửa sổ phát.
- Filesystem cache được làm nóng; mỗi mẫu là một process mới với cache provider
  trong RAM mới. Các lần chạy cùng dùng một HOME/data directory tạm riêng,
  không đọc session/history thật. Không xóa OS page cache, không ghim CPU/governor.
- Fixture HTML tổng hợp được sinh ngay trong script: 48 card hoặc 500 episode,
  phục vụ từ HTTP server ở `127.0.0.1` với `Connection: close`. Không fetch provider
  thật, AniList, browser hoặc video; thời gian server localhost vẫn nằm trong phép đo.
- Trước warmup, kiểm tra **toàn bộ JSON data** bằng nhau và đủ số phần tử. Key order
  object không ảnh hưởng parity. Mỗi mẫu sau đó phải có stdout giống lượt đầu và
  exit 0, không có stderr. Version được kiểm tra theo package npm; help được kiểm tra
  các mục chung, không yêu cầu hai version hoặc danh sách flag giống nhau.
- Kiểm tra số request và route của từng bài: đúng một request/mỗi process cho hai
  bài AVS; version/help không được gửi request tới fixture. Bài lỗi không tạo report.
- Median dùng `statistics.median`; p95 theo nearest-rank `ceil(0.95 × n)`.
  JSON report giữ mọi mẫu gốc, lệnh thực tế, môi trường, số request và hash fixture.

## Giới hạn

Kết quả chỉ mô tả bốn tác vụ trên máy đo. Startup/import chiếm phần lớn chi phí npm;
không dùng các tỉ lệ này làm tốc độ parser thuần, tốc độ scraping Internet, hiệu năng
Anime47, playback, FPS, toàn bộ app hoặc Windows. Giao diện help của Rust và npm có
khác biệt được giữ nguyên. Các benchmark ranking/migration lịch sử vẫn là các phép đo
khác và không được tái sử dụng thành kết quả của lần đo này.

Kết quả đã commit:
[`npm-vs-rust-v2026.11.5-linux-x64.json`](../../research/benchmarks/npm-vs-rust-v2026.11.5-linux-x64.json).
