<div align="center">

# NekoStream CLI

**Tìm anime. Khám phá nội dung. Xem ngay từ terminal.**

CLI viết bằng Rust dành cho AnimeVietsub, Anime47 và AnimeHay, với menu tương tác và đầu ra JSON cho automation.

[![Rust](https://img.shields.io/badge/Rust-1.97%2B-555555?logo=rust)](Cargo.toml)
[![License: MIT](https://img.shields.io/badge/License-MIT-5b8c85)](LICENSE)

[Cài đặt](#cài-đặt) · [Chạy từ source](#chạy-từ-source) · [Sử dụng](#sử-dụng) · [Benchmark](#benchmark-npm-và-rust) · [Phát triển](#phát-triển)

</div>

**[NekoStream Desktop](desktop/README.md)** có [hướng dẫn cài đặt và xem phim bằng hình ảnh](https://stream.nekofoundation.tech/vi/docs/desktop).
Chạy `cargo run --locked -p nekostream-desktop` để mở giao diện Khám phá.
CLI và desktop dùng chung phiên đăng nhập, lịch sử trên máy và cài đặt phát phim.
Mở **Thư viện** để xem các danh sách theo dõi, lịch sử của nguồn và thông báo.
Mục **Duyệt phim** có thể loại, lịch chiếu và xuất danh mục JSON/JSONL.

NekoStream kết hợp tìm kiếm, danh mục phân trang, metadata, quản lý phiên đăng nhập và phát phim trong một luồng làm việc. Chạy `nekostream` để mở menu, hoặc dùng từng command để lấy dữ liệu và viết script.

- **CLI native:** provider, scraping, auth và lưu trữ chạy trong Rust.
- **Danh mục đầy đủ:** duyệt anime mới, xu hướng và sắp chiếu; xem thông tin phim, tập và server.
- **Playback linh hoạt:** HDX/DU giữ nguyên iframe; HLS/MP4 dùng player phù hợp với stream provider trả về.
- **Dùng được trong script:** JSON/JSONL, exit code rõ ràng và concurrency có giới hạn.

| Provider | Trạng thái |
|---|---|
| AnimeVietsub | Tìm kiếm, danh mục, metadata, tập/server; HDX/DU native đã qua kiểm thử playback Linux; Windows còn kiểm chứng |
| Anime47 | Danh mục phân trang, metadata, tài khoản và stream resolution; cần đăng nhập cho API được bảo vệ; FE native đã qua kiểm thử playback Linux; HY còn thiếu subtitle acceptance, Windows còn kiểm chứng |
| AnimeHay | Provider Rust: metadata, catalog, tập/server iframe, đăng nhập, theo dõi và lịch sử; xem phạm vi kiểm chứng trong `research/animehay-provider.md` |
| AnimeTVN | Provider Rust: tìm kiếm, danh mục/xếp hạng/sắp chiếu, metadata, tập/server iframe, đăng nhập và kho phim; phạm vi kiểm chứng tại `research/animetvn-provider.md` |

Nhánh **`main`** chứa Rust CLI hiện tại. Phiên bản npm cũ được giữ tại **[`npm-version`](https://github.com/nekoo-moe/NekoStream-CLI/tree/npm-version)**. Asset iframe được nhúng trực tiếp tại `src/player/assets/`; các recording/reference của migration nằm tại các thư mục `*-rs/`, `reference/` và `research/` ở root.

## Cài đặt

Installer cho các bản native Linux x64 và Windows x64 xác minh SHA-256, giữ bundle cạnh
binary và cài lệnh `nekostream` cho tài khoản hiện tại. Bản native hiện tại là
[v2026.11.8](https://github.com/nekoo-moe/NekoStream-CLI/releases/tag/v2026.11.8),
gồm CLI Rust và CEF player. Xem release notes để biết phạm vi kiểm chứng playback
và các phần còn mở trên Linux/Windows.

### Linux

```sh
curl -fsSL https://github.com/nekoo-moe/NekoStream-CLI/releases/latest/download/install.sh | sh
```

Lệnh được đặt tại `~/.local/bin/nekostream`. Nếu thư mục này chưa có trong `PATH`, thêm nó vào cấu hình shell để dùng trong các terminal sau.

### Windows · PowerShell

```powershell
irm https://github.com/nekoo-moe/NekoStream-CLI/releases/latest/download/install.ps1 | iex
```

Installer cập nhật `PATH` của tài khoản và terminal hiện tại. Có thể chọn phiên bản cụ thể bằng biến `NEKOSTREAM_VERSION`, ví dụ `v2026.11.8`, trước khi chạy installer.

### Mở CLI lần đầu

Cài sẵn Chrome/Chromium nếu cần đăng nhập hoặc browser fallback. Archive native
chứa CEF/Chromium player bundle; không cần cài Electron, Node hoặc một
runtime player riêng. Kiểm tra môi trường rồi mở menu:

```sh
nekostream doctor --json
nekostream
```

HDX và DU tiếp tục chạy bằng iframe thật bên trong CEF. HLS/MP4 dùng media transport
native và giao diện player được bundle cùng archive. CEF là engine native C++ được Rust
host điều khiển; runtime production không khởi chạy Electron hoặc Node.

## Chạy từ source

Cần **Rust 1.97+** để build từ source. Crate Rust nằm ngay tại root repository.
CLI, native helper và player assets đều dùng Cargo/Rust trong main; Node/npm không phải
dependency của runtime hoặc quy trình build phát hành.

```sh
git clone https://github.com/nekoo-moe/NekoStream-CLI.git
cd NekoStream-CLI
cargo run --release --
```

Muốn thử command riêng:

```sh
cargo run --release -- help
cargo run --release -- search "one piece" --json
cargo run --release -- doctor --json
```

Search/catalog và các lệnh không cần cửa sổ phát chạy trực tiếp từ checkout. Playback
cần native helper và CEF bundle đúng phiên bản theo `cef-bundle.json`; xem hướng
dẫn build/package trong [TEST_INFRA.md](TEST_INFRA.md). `cargo xtask cef-info` hiển thị
archive và checksum được ghim.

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

Nhấp vào mục để mở, cuộn chuột để di chuyển hoặc nhấp **Trước** / **Sau** để đổi trang. Có thể dùng ↑/↓, Enter và Esc, hoặc gõ tên để lọc không dấu. Màu tự bật trên Windows Terminal, kể cả khi chưa đặt `TERM`. Đặt `NO_COLOR` hoặc `TERM=dumb` để dùng chế độ đơn sắc.

Cửa sổ player hỗ trợ resize và maximize/restore bằng nút native. Dùng **F11** hoặc
nút fullscreen ở góc phải để bật/tắt toàn màn hình, kể cả khi iframe có focus.
**Esc** thoát fullscreen trước và giữ trạng thái cửa sổ trước đó.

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

Trong menu chi tiết anime, chọn **Thêm vào danh sách** để thêm phim vào tài khoản
Anime47: **Yêu thích**, **Đang xem**, **Hoàn thành**, **Tạm ngưng**, **Bỏ dở** hoặc
**Dự định xem**. Các nhóm đã lưu được hiển thị theo trạng thái trên provider.
**Bỏ theo dõi** xóa phim khỏi các nhóm này trên tài khoản Anime47.

```sh
nekostream --provider anime47 follow "ANIME_ID" --check --json
nekostream --provider anime47 follow "ANIME_ID" --status plan_to_watch --json
nekostream --provider anime47 follow "ANIME_ID" --remove --json
```

`--status` nhận `favorite`, `watching`, `completed`, `on_hold`, `dropped` hoặc
`plan_to_watch`. Chọn nhóm mới sẽ chuyển phim sang nhóm đó theo hành vi của
Anime47. Lệnh `follow` không có `--status` sẽ thêm vào **Đang xem** khi phim chưa
thuộc nhóm nào; nếu đã lưu, nhóm hiện tại được giữ nguyên.

### Theo dõi trên AnimeVietsub

Menu chi tiết anime có **Theo dõi** / **Bỏ theo dõi**, đồng bộ trực tiếp với tài
khoản AnimeVietsub. Nếu chưa đăng nhập, chọn thao tác để mở cửa sổ đăng nhập.

```sh
nekostream --provider animevietsub auth login
nekostream --provider animevietsub follow "ANIME_ID" --check --json
nekostream --provider animevietsub follow "ANIME_ID" --json
nekostream --provider animevietsub follow "ANIME_ID" --remove --json
nekostream --provider animevietsub account following --all --json
```

Cả hai provider đọc trạng thái từ tài khoản trên website và kiểm tra lại sau
khi cập nhật; lỗi đồng bộ không được báo là thành công. Chọn **Đồng bộ lại từ
provider** trong menu để lấy thay đổi vừa thực hiện trên website. Lệnh `follow`
hỗ trợ `--dry-run` để kiểm tra thao tác dự kiến mà không ghi lên provider.

### AnimeTVN

```sh
nekostream --provider animetvn search "one piece" --json
nekostream --provider animetvn catalog --page 2 --json
nekostream --provider animetvn catalog --section upcoming --json
nekostream --provider animetvn detail "f7489-gensou-suikoden" --json
nekostream --provider animetvn episodes "f7489-gensou-suikoden" --json
nekostream --provider animetvn servers "f194075-gensou-suikoden-tap-01" --json
nekostream --provider animetvn watch "f7489-gensou-suikoden" --episode 1 --server '#4-HYD'
nekostream --provider animetvn auth login
nekostream --provider animetvn follow "f7489-gensou-suikoden" --status plan_to_watch --json
nekostream --provider animetvn account following --all --json
```

Provider dùng domain `https://animetvn.gay/`. ID phim và ID tập khác nhau; lấy ID
thực từ `search`, `catalog` và `episodes`. Chọn đúng tên server từ `servers`;
link iframe được giải mã lại theo phiên hiện tại trước khi mở native player.
Server lỗi hoặc link rỗng được báo là không khả dụng.

Đăng nhập mở cửa sổ riêng của provider. Để điền bằng file mật khẩu riêng, dùng
`auth login --username TEN_DANG_NHAP --password-file /duong/dan/rieng/password`;
mật khẩu không đi qua tham số dòng lệnh. Phiên được mã hóa và tách khỏi các nguồn khác.

**Kho phim** đồng bộ với tài khoản website: yêu thích/theo dõi (`favorites`,
`following`), chưa xem (`plan_to_watch`), đang xem (`watching`) và đã xem
(`completed`). Lệnh `follow --check`, `--remove`, `--dry-run` hoạt động tương tự
các provider khác; thêm `--status watching|completed|plan_to_watch` để đổi nhóm.
CLI đọc lại trạng thái trên website sau khi cập nhật và không báo thành công
khi chưa xác nhận được kết quả. AnimeTVN không có nhóm tạm ngưng/bỏ dở riêng.

**Lịch sử AnimeTVN** do website lưu trong cookie trình duyệt, không phải lịch sử
đồng bộ của tài khoản. CLI lưu và khôi phục cookie này trong phiên riêng, cập
nhật sau khi player kết thúc thành công; `account history` ghi rõ
`historyScope: "browser-cookie"`. Mục **Tiếp tục xem** vẫn dùng lịch sử trên máy.
Lịch chiếu được giữ theo đúng nguồn, kể cả các ngày hiện chưa có phim.

### AnimeHay

```sh
nekostream --provider animehay domains --refresh --json
nekostream --provider animehay search "one piece" --json
nekostream --provider animehay detail "one-piece-34" --json
nekostream --provider animehay episodes "one-piece-34" --json
nekostream --provider animehay servers "EPISODE_ID_OR_URL" --json
nekostream --provider animehay watch "ANIME_ID" --episode 1 --server AHS
nekostream --provider animehay watch "ANIME_ID" --episode-id "EPISODE_ID" --server HY
```

Danh sách server được đọc từ từng trang tập, bao gồm các server mới mà provider
công bố; AHS và HY giữ iframe thật. `--episode-id` chọn được cả tập `.5`, `SP` và
`Full` mà không gán số tập giả. `detail` giữ tên khác, mô tả đầy đủ, poster, năm,
trạng thái, thể loại, điểm/số lượt đánh giá, tập hiện có, phim liên quan và trạng
thái theo dõi. Trường provider không cung cấp được để trống/null.

```sh
nekostream --provider animehay auth login
nekostream --provider animehay auth status --json
nekostream --provider animehay account following --all --json
nekostream --provider animehay account history --all --json
nekostream --provider animehay account continue-watching --json
nekostream --provider animehay account notifications --all --json
nekostream --provider animehay follow "ANIME_ID" --check --json
nekostream --provider animehay follow "ANIME_ID" --dry-run --json
nekostream --provider animehay follow "ANIME_ID" --json
nekostream --provider animehay follow "ANIME_ID" --remove --json
```

Đăng nhập mở Chrome/Chromium và lưu phiên mã hóa. Automation có thể dùng
`auth login --email EMAIL --password-file /private/path/password` cho AnimeHay;
không truyền mật khẩu qua argument. Tài khoản cần được kích hoạt trên provider.
`following` và `favorites` cùng trỏ đến danh sách theo dõi duy nhất của nguồn.
Sau khi player thoát thành công, CLI lưu lịch sử trên máy và cố đồng bộ tập đã xem
lên tài khoản; lỗi đồng bộ được báo riêng trên stderr. `continue-watching` trả dữ
liệu nguồn đang có, không suy diễn tiến độ từ việc đóng cửa sổ.

`animehay.tv` là trang công bố domain, được dùng để tìm các địa chỉ ứng viên;
CLI xác minh nội dung trước khi ghi cache. Domain có số như `animehay17.site`
được hỗ trợ. AnimeHay hiện không công bố danh mục sắp chiếu hoặc các danh sách
`completed`/`plan_to_watch`; menu và lỗi CLI phản ánh giới hạn này.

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

Khi mở app, CLI kiểm tra phiên bản mới trực tiếp, không dùng lại cache của lần mở
trước. Nếu có bản mới, chọn **Cập nhật ngay** để tải, xác minh SHA-256, cài và tự mở
lại CLI, hoặc **Để sau** để vào menu. Menu vẫn giữ thông báo có bản mới và mục
**Cập nhật**. Nếu không kiểm tra được, menu báo lỗi và cho phép thử lại. Provider,
thư mục dữ liệu, history và phiên đăng nhập được giữ lại.

```sh
nekostream update
nekostream update --check --json
```

`--check` chỉ kiểm tra; `update` cài bản mới và tự khởi động lại, không cần chạy lại
installer. Chưa có bản mới thì CLI báo đang dùng phiên bản mới nhất.

Bundle native được quản lý tự dọn các release cũ hơn, giữ bản đang dùng và một
bản trước đó để dự phòng. Lần cài/khởi chạy đầu tiên cũng dọn binary Electron cũ
và profile Chromium tạm bị bỏ lại bởi các bản trước; tệp đang dùng được thử lại
sau. Settings, history, phiên đăng nhập, dữ liệu provider và profile CEF đang
dùng được giữ nguyên. Xem [cơ chế dọn tự động](guide/updates.vi.mdx#tự-dọn-dữ-liệu-cũ).

Trong terminal, updater cập nhật đè trong **3 dòng**: trạng thái luân phiên với
phiên bản/ghi chú phát hành (ghi chú dài chia thành các đoạn); thanh khối lấp
dần theo số byte thực tế; dung lượng, tốc độ và thời gian còn lại.
Xác minh SHA-256, giải nén và cài đặt thay thế ngay trong
cùng vị trí. Nguồn không cung cấp tổng dung lượng thì hiện `?` và không đoán
phần trăm. Terminal hẹp luân phiên các số liệu để tránh xuống dòng; `--json`
và output qua pipe không có animation hoặc mã điều khiển terminal.

### Tùy chọn runtime

| Tùy chọn | Mục đích |
|---|---|
| `NEKOSTREAM_CHROMIUM` | Đường dẫn Chrome/Chromium dùng cho browser fallback và login |
| `--player-dir` / `NEKOSTREAM_PLAYER_DIR` | Chọn thư mục native helper và `player-bundle.json` |
| `NEKOSTREAM_PLAYER_PATH` | Chọn executable native helper cụ thể |
| `NEKOSTREAM_CEF_DIR` | Chọn CEF bundle native khi chạy helper từ source |
| `--data-dir` / `NEKOSTREAM_DATA_DIR` | Chọn nơi lưu settings, history và session |
| `--base-url` | Override origin provider cho một lần chạy |

Mặc định dữ liệu nằm tại `~/.nekostream-cli/`; session được mã hóa trên máy. Browser
login có bộ lọc quảng cáo tích hợp. AniList enrichment và Discord Presence là tùy chọn.
Chạy `nekostream doctor --json` để kiểm tra bundle native hoặc
`nekostream settings show --json` để xem cấu hình.

## Benchmark npm và Rust

Đo ngày **29/11/2026** trên Linux Mint 22.3 x86_64, Intel Core i3-6100
(2 core / 4 thread), Node **22.23.4**. So sánh npm **2026.11.1**
(`npm-version`, commit `f64ec3e`) với binary Linux x64 của Rust **2026.11.5**
(commit `ed44907`, đúng artifact release).

Mỗi bài có **5 lượt warmup**, sau đó **50 mẫu thời gian và 50 mẫu RAM riêng biệt**
cho mỗi implementation; luân phiên thứ tự chạy npm/Rust. Thời gian tính cả khởi tạo
process và kết thúc lệnh, không tính build/cài dependency. Đơn vị thời gian là **ms**;
RAM là **median của peak RSS process**, đơn vị **MiB**.

| Tác vụ | npm median / p95 (ms) | Rust median / p95 (ms) | Tỉ lệ median npm/Rust | Peak RSS npm / Rust (MiB) |
|---|---:|---:|---:|---:|
| `--version` | 580.88 / 671.34 | 6.09 / 9.75 | 95.34× | 81.76 / 6.45 |
| `--help` | 582.52 / 717.78 | 5.85 / 9.90 | 99.52× | 81.88 / 6.45 |
| AVS: danh sách 48 phim | 641.49 / 728.27 | 30.90 / 43.03 | 20.76× | 83.64 / 12.81 |
| AVS: danh sách 500 tập | 564.36 / 707.03 | 37.51 / 43.41 | 15.05× | 78.12 / 13.53 |

Hai bài AVS dùng cùng HTML tổng hợp qua localhost, kiểm tra **toàn bộ JSON kết quả
bằng nhau**, đủ 48 phim / 500 tập và đúng một HTTP request mỗi process. Bản npm
chưa có subcommand lấy dữ liệu nên dùng adapter gọi API provider đã compile;
Rust chạy command `--json` đầy đủ. Đây là phép đo **process mới + tác vụ**, với
filesystem cache nóng và cache provider trong RAM mới ở mỗi process.

Startup/import chiếm phần lớn chi phí npm. Các tỉ lệ trên chỉ áp dụng cho bốn bài
đo này trên máy đo; **không đại diện tốc độ scraping Internet, Anime47, playback,
FPS hay hiệu năng Windows**. Không tái sử dụng số liệu ranking/migration lịch sử.

[Phương pháp và lệnh tái lập](tools/benchmarks/README.md) ·
[Script benchmark](tools/benchmarks/npm-vs-rust.py) ·
[Toàn bộ mẫu đo, lệnh, hash và môi trường](research/benchmarks/npm-vs-rust-v2026.11.5-linux-x64.json)

## Phát triển

```text
Cargo.toml / Cargo.lock   Crate Rust production và CEF player helper
src/                     CLI, provider, browser, storage, native playback host
tests/                   Rust unit/integration fixtures và command contracts
src/player/              CEF host, policy, media transport và iframe assets nhúng
tools/                   Kiểm tra source, CEF pin và đóng gói archive native
*-rs/, reference/, research/  Rust Anything harnesses, recordings và migration evidence
```

Kiểm tra CLI và player:

```sh
cargo xtask verify-ports
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

Build archive cùng checksum:

```sh
cargo build --release --locked
cargo build --release --locked --features cef-player --bin nekostream-player
cargo xtask package --cef-dir /absolute/path/to/pinned-cef
```

Kết quả nằm trong `release/`. CI **Rust CLI** kiểm tra Rust/installer trên Linux và
Windows, xác minh CEF archive đã ghim, rồi build và đóng gói mỗi nền tảng một lần.
Cache Cargo/CEF được tái sử dụng; push mới hủy build cũ đang chạy trên cùng nhánh.
Thay đổi chỉ ở tài liệu hoặc website không khởi chạy build Rust.

Để phát hành, tăng version trong `Cargo.toml`, manifest Windows và `Cargo.lock`,
rồi push lên `main`. Sau khi **Rust CLI** thành công, **Publish Rust CLI release**
tự lấy đúng hai artifact của run đó, kiểm tra checksum/version, tạo tag `v<version>`
tại commit đã build và publish đủ archive, checksum cùng installer lên
[GitHub Releases](https://github.com/nekoo-moe/NekoStream-CLI/releases).
Publisher không build lại và bỏ qua `cargo xtask verify-release` theo cấu hình
maintainer. Kiểm thử playback/live được thực hiện local khi cần.

Có thể retry hoặc phát hành từ một build `main` đã thành công bằng cách chạy
**Publish Rust CLI release** thủ công với `run_id` của **Rust CLI** (artifact được
lưu 7 ngày). Tag đã có không bị di chuyển; version đã phát hành không bị ghi đè.
Commit mới cần tăng version để tạo release mới.

Các kiểm thử browser/live là opt-in. Kết quả fixture, playback thực tế và benchmark có phạm vi riêng; xem [hạ tầng kiểm thử](TEST_INFRA.md) và [migration evidence](HANDOFF.md) để tái lập và đọc các giới hạn.

[Kiến trúc](ARCHITECTURE.md) · [Đóng góp](CONTRIBUTING.md) · [Kế hoạch migration](CLI_MIGRATION_PLAN.md)

## Giấy phép

[MIT](LICENSE) · © 2026 NekoTech LLC. NekoStream là client kết nối tới provider, không lưu trữ video. Quyền sử dụng nội dung và điều khoản truy cập thuộc từng provider.
