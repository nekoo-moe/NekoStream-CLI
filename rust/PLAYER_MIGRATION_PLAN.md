# Thay Electron player bằng Rust

Ngày: 2026-11-28. Trạng thái: kế hoạch đã đối chiếu code và Rust Anything;
chưa triển khai backend mới, chưa có kết quả playback của backend mới.

## Đầu ra bắt buộc

- `main` giữ Cargo project ngay root. Binary Rust điều khiển toàn bộ CLI và player;
  bản phát hành cuối không cài, gọi hoặc fallback sang Electron/Node/npm.
- AnimeVietsub phát được HDX và DU dưới dạng **iframe thật**, kể cả iframe con khác
  origin. Giữ provider-page bootstrap khi cần; không ép trích direct URL/mpv.
- Anime47 dùng phiên đăng nhập đã lưu, API episode thật, đúng `player_type`, server,
  chất lượng và phụ đề. NF/FE HLS phải decode video và audio, không chỉ tải manifest.
- Giữ metadata/catalog, adblock tích hợp, Material 3 gọn, history, settings, phiên
  đăng nhập, lệnh global và cập nhật trong app rồi tự restart.
- Không khôi phục desktop catalog/local website; AnimeHay tiếp tục ngoài phạm vi.

“Thuần Rust” trong kế hoạch này là **application host/nghiệp vụ bằng Rust**, không
còn runtime Electron hay Node. Iframe vẫn chạy HTML/JavaScript của provider trong
engine web. CEF/Chromium và codec native không được viết bằng Rust; không
gọi đây là binary tự chứa cả browser engine. Assets DOM/media chạy trong WebView
được ghi rõ ở dependency table, không giấu chúng thành Rust port đã hoàn thành.

## Kiến trúc được chọn để kiểm chứng

Rust + **CEF qua crate `cef` của `tauri-apps/cef-rs`**, đóng gói Chromium cùng app
trên Linux/Windows. Installer/updater cài cả bundle; người dùng không chạy thêm
lệnh cài Electron hay tải browser playback riêng. Engine Chromium native vẫn là
dependency trong bundle, không được gọi là browser engine viết bằng Rust.

Không giới hạn số crates: ưu tiên library có sẵn phù hợp hơn là tự viết lại browser,
HLS parser, adblock engine hoặc IPC theo OS. Chỉ thêm crate vào Cargo ở wave sử dụng,
pin lockfile/feature/version sau kiểm chứng; không thêm hàng loạt dependency chưa
được gọi. CDP scraping/login hiện có là subsystem riêng; thay nó không phải điều
kiện để bỏ Electron player.

Wry/Tao đã được đánh giá và **không được chọn làm mặc định**: response-header hook
trên Linux còn thiếu, cần hai engine/media adapter và có gap bindings WebKit.
CEF có resource handler cho response do host cung cấp và incremental reads; đây
là hướng gần contract Electron hơn. `on_resource_response` của CEF cũng read-only:
đường thay response phải dùng `ResourceHandler`, không giả định sửa được getter.
Nguồn: [cef-rs](https://github.com/tauri-apps/cef-rs),
[ResourceRequestHandler](https://docs.rs/cef/latest/cef/trait.ImplResourceRequestHandler.html).

```mermaid
flowchart LR
  CLI[CLI Rust: provider / resolve / auth] -->|IPC riêng có version| HOST[Player host Rust]
  HOST --> WIN[Window / state / history events]
  HOST --> NET[Policy / adblock / session / media transport Rust]
  HOST --> WV[CEF Rust bindings + Chromium đi kèm]
  WV --> FRAME[Provider parent + iframe HDX / DU]
  WV --> VIDEO[HTML video + HLS adapter]
  NET --> CDN[Provider API / media CDN / subtitle]
```

Backend này chỉ được chốt sau P0. Một Rust crate không tự chứng minh được
`session.webRequest`, stream protocol hoặc cross-frame behavior tương đương. Nếu P0
không vượt qua được khác biệt engine/network, đánh dấu backend **blocked**, giữ
bằng chứng lỗi và tiếp tục xử lý adapter; không publish hoặc tự fallback Electron.
Không đổi sang một runtime khác chỉ để báo rằng migration đã xong.

### Các điều kiện kỹ thuật cần chứng minh ở P0

1. **Codec-enabled CEF bundle:** default CEF distribution không được coi là đủ
   H.264/AAC. Xác minh hoặc build reproducible codec-enabled CEF từ source/pin chính
   xác, kiểm cả video và audio trên Linux/Windows; giữ build flags, checksums và
   notices. Không giả định thêm crate FFmpeg khiến iframe trong CEF tự có codec.
   Nếu chưa có bundle phát được nguồn thật, P0 còn blocked.
2. **Iframe và origin:** tái tạo `Referer provider page -> iframe server`, storage
   trước SPA, cookie và iframe động khác origin. Không thay parent bằng một trang
   local khi server cần kiểm tra `window.self !== window.top` và origin/referrer.
3. **Network:** chặn quảng cáo/popup trước tải, nhưng cho probe/challenge/media cần
   thiết hoạt động. Hook phải áp dụng cả iframe động, redirects và request từ worker.
4. **Response replacement:** Electron đang sửa CSP/X-Frame-Options trong phạm vi
   playback hosts. CEF `ResourceHandler` cung cấp response cho request original URL;
   phải chứng minh origin/referrer/cookie/redirect/header semantics vẫn đúng. Dùng
   CEF URLRequest hoặc reqwest adapter theo kết quả thử cookie/cache/cancel, tránh
   interceptor recursion. Không đổi HTTPS iframe thành một proxy origin khác.
5. **Streaming:** nối async body vào CEF Read/Skip/Cancel, bounded queue và callback
   đúng IO thread; không block callback hoặc đọc cả MP4 vào RAM. Test Range/HEAD,
   cancellation và no-body statuses. Body filter không thay response headers.
6. **ABI/process:** pin `cef` + binary CEF cùng version/API hash; đóng đủ resources,
   locales, sandbox/helper và shared libraries. Tách loader CEF khỏi command CLI để
   `search`, `scrape`, `--help` không cần khởi động/link-load engine playback.

Nguồn và đánh giá chi tiết: [research/rust-player-webview.md](research/rust-player-webview.md).

## Rust Anything: kết quả và cách dùng

Đã chạy `analyze(whole_app=true, lang=ts)` trên `player/` và root repository.
Phần player: 15 source files, 9 units, 2.412 LOC theo parser của công cụ;
`start_here`: `player-proxy.cjs`, `adblock-policy.ts`, `policy.ts`.
Report root: [electron-repository-analysis.json](research/electron-repository-analysis.json).

Các hiệu chỉnh bắt buộc khi đọc report tự động:

- `shape=server` là do HTTP fixture trong test scripts. Sản phẩm là **CLI + cửa sổ
  playback**, không tạo thêm axum server/front door hoặc local website.
- `ready` không có nghĩa Electron có crate thay thế đầy đủ. `player-main.js`,
  `webview-preload.js` và `isolate.js` không có exported function bridge được;
  chúng cần tách contract, Rust implementation và kiểm thử theo engine.
- `test_files=0` không có nghĩa không có test: các checks `.mts/.mjs` và browser
  scripts đang có assertions và phải được giữ làm characterization inputs.
- HLS/Artplayer trong `player.html` không được dependency parser nhận diện đầy đủ.
  Không coi các thư viện DOM là đã có Rust replacement.
- Root đã `lifted=true` cho CLI cũ. Không chạy lại `app_front_door`/`app_lift` để
  tạo `rust/app`, không ghi đè process recordings hoặc config lift hiện có.

Mỗi pure unit: đọc `rules` -> claim trong MAP -> `bridge` với unit ID của root ->
`record` original (cả inputs thực và errors) -> viết `port.rs` -> `build` -> `diff`
100% -> `bench` -> `gate`. NAPI chỉ là harness phát triển tạm thời. Sau gate, gọi
Rust trực tiếp từ root crate; không mang NAPI/Node vào artifact phát hành.

Record trước khi sửa/tách source. Pure functions nằm chung với Electron APIs được
đặt vào wrapper reference không thay đổi semantics; giữ snapshot và hash của source
đã record. Không bridge `BrowserWindow`, DOM hoặc protocol network bằng dữ liệu giả
rồi tuyên bố chúng đã port. Browser contract được kiểm bằng cùng fixture/provider
trên hai runtime, với ảnh, media metrics và network assertions riêng.

Chỉ normalize timestamp, random fixture ID và vị trí temp directory có tên rõ ràng.
Không normalize URL/origin/header, HTTP status/body, redirect policy, media bytes,
error category hoặc provider/server. Không sửa recording để ép diff pass.

Baseline provider đã có để chọn workload, không phải kết quả của CEF:
[AVS HDX/DU](research/iframe-player-avs-current.json),
[Anime47 Tongari/NF](research/anime47-live-tongari.json),
[One Piece/FE](research/anime47-live-one-piece.json),
[Steel Ball Run/FE](research/anime47-live-steel-ball-run.json). Resolve lại bằng
provider/session hiện tại ở mỗi lượt; không reuse signed URL hết hạn hoặc ghi token,
cookie và signed URL vào báo cáo chia sẻ.

## Bản đồ Electron -> Rust

| Hiện tại | Đích tại root `src/` | Contract phải giữ |
| --- | --- | --- |
| `playback.rs` launcher/context/runtime installer | `playback.rs` facade + `player/mod.rs`, `player/ipc.rs` | validate source, phiên riêng, đợi child đóng, cancellation/cleanup/exit code |
| `player-main.js` app/BrowserWindow/IPC | `player/window.rs`, `player/state.rs` | resize, fullscreen, minimize/maximize, Esc, loading/error/retry, close |
| `player-context.cjs` | `player/context.rs` | versioned DTO, cookie attributes và namespace provider |
| `adblock-policy.ts`, `policy.ts` | `player/policy.rs`; dùng chung `browser/adblock.rs` khi semantics trùng | host-boundary matching, probe exception, exact credential scope, URL validation |
| `session.webRequest` | `player/cef/network.rs` + request context | request cancel/headers, scoped resource replacement, redirects, worker/frame coverage |
| `player-proxy.cjs` | `player/media.rs`, `player/playlist.rs` | Range/HEAD/status, rewrite relative URIs và KEY/MAP/subtitles, allowed redirects, FE unwrap |
| `webview-preload.js`, frame instrumentation | `player/frame.rs` + reviewed document-start DOM adapter | storage trước SPA, nested frames, ad cosmetics, media events; remote frame không có host quyền |
| `player.html`, `isolate.js/css` | embedded player assets + Rust state/commands | iframe bootstrap/isolation, controls Material 3, direct video và phụ đề |
| Node fs/path/env/assets | Rust fs/include_bytes/IPC | không đọc assets từ npm/dist, không ghi vào thư mục cài đặt |
| Node browser/package test scripts | Rust integration harness và platform playback jobs | assertions tương đương, báo cáo pass/fail/skip tách biệt |

Root Cargo package build `nekostream` và helper Rust `nekostream-player` từ
`src/bin/nekostream-player.rs`; không tạo lại project `rust/app` hoặc npm launcher.
CLI chỉ gọi helper thuộc cùng release bundle, giữ commands không cần browser nhẹ.
P0 phải audit native dependencies của CLI để không load CEF khi chỉ chạy help/search.
CEF-only modules thuộc helper, không được kéo vào public CLI library. Giữ
`default-run = "nekostream"`; dùng feature/target cho helper và kiểm cả build
CLI-only lẫn full bundle để tránh phá `cargo run`/`--help`. Windows sandbox có thể
cần bootstrap/cdylib theo bundler; giữ layout upstream và probe trên máy sạch.
Helper gọi CEF subprocess dispatch trước Tokio, chạy browser UI loop trên main
thread; render/utility subprocesses dùng entry/helper theo bundler chính thức.
Window ưu tiên CEF Views API qua Rust; chỉ thêm Tao/native toolkit nếu có nhu cầu
đã kiểm được. Network/resolve async trên worker và gửi event về UI; không block
CEF UI/IO thread. CEF callbacks/refcount dùng bindings có sẵn, không viết raw vtable.
IPC qua pipe/socket riêng có version/nonce và giới hạn kích thước. Không đưa token
vào argv/log/URL. Chỉ UI tin cậy được gọi window commands; remote iframe không được
gọi update, filesystem, shell hoặc API host tổng quát.

### Dependencies và mức phù hợp

| Dependency | Vai trò | Fit / việc còn thiếu |
| --- | --- | --- |
| `cef` + matching CEF native bundle | Rust browser/window/frame/network host | ưu tiên; P0 xác minh resource response replacement, codec, sandbox, thread/lifetime, packaging |
| `adblock` (Brave engine) | network/cosmetic filtering và scriptlets | ưu tiên; giữ provider probe/challenge exceptions; không nạp broad lists rồi làm hỏng iframe |
| `m3u8-rs` (đối chiếu `hls_m3u8` nếu cần) | master/media playlist, KEY/MAP/alternate renditions | chọn bằng recorded corpus; giữ unknown tags/query/format semantics; không mặc định parse+serialize là lossless |
| `bytes`, `tokio-util`, `futures-util` | bounded media chunks, stream/cancel bridging | ưu tiên dùng có sẵn; CEF async read callback vẫn cần adapter đúng thread |
| `reqwest`, `tokio`, `url`, `serde`, `sha2` đang có | HTTP pool, cancellation, DTO/URLs, checksums | reuse; phân biệt cookie HTTP và CEF request-context cookie store |
| `interprocess` | private local sockets/named pipes | dùng cross-platform crate thay tự viết hai IPC stack; giới hạn message và xác thực peer |
| `tracing` + `tracing-subscriber` | structured state/network/startup diagnostics | log opt-in, redact token/signed URLs; không in debug vào JSON stdout |
| `thiserror` | typed error boundary | giữ error category/exit codes thay string nối rời rạc |
| `tar` + `flate2`, `zip` | native package/extraction | tránh shell archive parsing khi port distribution; giới hạn size/path/link như contract hiện tại |
| `self_replace` / `self_update` | single-binary updater primitives nếu phù hợp | evaluate; không thay whole-bundle atomic update bằng chỉ thay exe, phải giữ data/restart/rollback |
| `hls.js` | MSE media adapter bên trong WebView | browser asset, **không phải Rust port**; pin/vendor có license/hash, không npm runtime/CDN |
| Artplayer | UI điều khiển video | bỏ dependency, thay bằng controls/state Rust + DOM adapter tối thiểu; record keyboard/subtitle behavior trước |
| Eruda | debug console | bỏ khỏi production; dùng host diagnostics/devtools opt-in |
| Playwright | harness hiện tại | thay bằng Rust/platform test hooks; chỉ dùng tạm làm oracle trong migration |

Nguồn package: [adblock](https://docs.rs/adblock/latest/adblock/),
[m3u8-rs](https://docs.rs/m3u8-rs/latest/m3u8_rs/),
[interprocess](https://docs.rs/interprocess/latest/interprocess/local_socket/),
[tracing](https://docs.rs/tracing/latest/tracing/),
[self-replace](https://docs.rs/self-replace/latest/self_replace/).
Mỗi library phải được thử với original corpus và target build; nếu thiếu semantics
thì ghép adapter nhỏ quanh crate hoặc chọn crate khác, không ép giữ vài dependency.

Không chọn Tauri framework/catalog desktop cho target này.
Bundled engine và codec phải được installer/doctor phát hiện rõ; không quảng cáo
`cargo build` thành công đồng nghĩa máy đích có đủ môi trường phát phim.

## Các wave và chia việc song song

| Wave / unit | Công việc | Điều kiện hoàn thành |
| --- | --- | --- |
| P0 — feasibility + baseline | codec-enabled CEF bundle + minimal Rust helper trên Linux/Windows; provider parent/iframe/session; resource/stream adapter; HDX/DU và NF/FE thật | engine/API hash/codec, frame/audio, original-origin headers, sandbox và bounded memory; cả hai OS pass; thiếu thì blocked |
| P1 — characterization | snapshot/hash Electron reference ngoài production; record policy/context/proxy/adblock + lỗi; mở rộng fixture network/media/window | original chạy 2 lần ổn định; corpus đầy đủ; không thay recordings CLI cũ |
| P2A — policy/session | Rust Anything port adblock, URL/host/payload, cookies và storage namespaces | diff/gate; credential không ra CDN/ad/redirect sai host |
| P2B — media | port proxy, playlist, PNG-wrapped TS; async streaming/backpressure/range/subtitles | diff/gate pure transforms + HTTP byte/range/incremental-delivery tests |
| P2C — window/frame | Rust lifecycle, typed IPC, document-start scripts, bootstrap/isolation, Material 3 | engine fixture: nested dynamic frame, popup, loading/retry/fullscreen/resize/close |
| P3 — integrate providers | nối existing AVS/Anime47 Rust resolve/watch vào host mới; giữ server/source metadata, account/history | cùng command `watch`; source iframe giữ nguyên; cả NF/FE, subtitle/seek/resume hoạt động |
| P4 — hardening + updater | chạy matrix thật, offline/timeout/expired session/retry; update safe point, checksum/apply/restart; package ngoài checkout | Linux/Windows đủ functional/live/update evidence; không skip coi như pass |
| P5 — cutover + delete | chuyển default Rust host, xóa Electron/Node player host/build/install paths, cập nhật README/doctor/CI/release | Cargo-only build/package test, dependency/process audit, playback lại trên native archive |

P0/P1 làm song song. Sau P0+P1, P2A/B/C giao ba agent có ownership file tách biệt;
root tích hợp tuần tự sau gate từng unit và replay lại. Không đổi gated unit sang
`done` từ lời báo cáo chưa có file log. `MAP.md` giữ trạng thái/claim; HANDOFF trỏ
tới report thay vì chép số liệu chưa kiểm chứng.

## Kiểm thử bắt buộc trước khi bỏ Electron

Mọi hàng phải chạy trên **Linux x64 và Windows x64**, bằng release package ở ngoài
checkout. Linux kiểm X11 và Wayland khi công bố hỗ trợ. CI headless chỉ là lớp
fixture; phiên desktop thật dùng cho codec/audio/fullscreen/window acceptance.

| Nhánh | Dữ liệu thật tối thiểu | Assertions |
| --- | --- | --- |
| AVS HDX | 2 phim/tập hiện có HDX, iframe thật | đúng parent/iframe, video frame + audio decoded, không ad/popup phá player |
| AVS DU | 2 phim/tập hiện có DU, iframe thật | như HDX; cookie/referrer/redirect giữ đúng |
| Anime47 NF | 2 phim/tập qua authenticated episode API | đúng server/quality, video/audio, rendition và phụ đề Việt render |
| Anime47 FE | 2 phim/tập qua authenticated episode API | PNG TS unwrap khi đúng định dạng, seek qua segment, subtitles |
| Anime47 actual iframe | server iframe được API trả nếu có | iframe thật; không dùng toàn watch page thay nguồn; nếu không có thì ghi thiếu coverage |
| Direct media fixture | MP4, master/variant HLS, KEY/MAP, redirects, subtitle | bytes/status/HEAD/Range, no-body 204/205/304, partial delivery, bounded RAM, cancel, retry; FE không unwrap HEAD/Range/ordinary PNG |
| Auth + policy fixture | access token hết hạn/refresh, hai provider, host giả và worker/frame redirects | storage trước SPA, không lẫn session, credential đúng origin/path, adblock exception |
| Window + lifecycle | 10 lần mở/đóng liên tiếp | không process rác/leak/timer rác; focus/keyboard/fullscreen/resize/close, CLI trở lại prompt |
| Update | cài version N -> N+1 từ fixture release | thông báo trong menu, tải/checksum/apply, tự restart, giữ provider/data/history/session; failure giữ bản cũ |

Mỗi nhánh remote HDX/DU/NF/FE chạy 10 lần mở liên tiếp, sau đó một phiên xem 30 phút
trên mỗi OS. Kiểm pause/resume, seek +35s qua segment và seek về trước, đổi chất
lượng/phụ đề nếu nguồn cung cấp, kết thúc/next/reopen và history. Counter
`currentTime` hoặc HTTP 200 một mình không chứng minh decode/audio/subtitle render.
Dùng video-frame observation + audio decode/output evidence; metric engine thiếu
phải bổ sung bằng native observation/ghi nhận kiểm thử, không tự pass.

Điều kiện phát hành: 100% corpus/gates pass; không crash, treo, credential leak,
unbounded memory hoặc regression chức năng trong matrix. Provider outage ghi rõ
và rerun; cell chưa kiểm được là pending. Không tuyên bố “không lỗi toàn catalog”
từ vài mẫu hoặc hứa browser/provider bên ngoài không bao giờ thay đổi.

### Hiệu năng: đo cùng điều kiện

Record baseline Electron trước cutover với cùng phim/tập, network/máy/session,
cold/warm cache tách biệt, ít nhất 10 lần mỗi nhánh. Ghi launch -> window visible,
resolve -> first decoded frame, p50/p95, peak RSS **cả cây process**, bytes tải và
request ad bị chặn. Các số cũ trong research chỉ là lịch sử, không là benchmark
của CEF host mới.

Mục tiêu đề xuất để thử: window visible p95 <= 2s; fixture first frame p95 <= 5s;
remote first frame p95 <= 20s sau resolve khi provider khỏe, đồng thời không chậm
hơn baseline cùng nguồn. Đây là **mục tiêu chưa đo**, không là kết quả. Nếu không
đạt, profile đường critical trước khi tối ưu; tách startup host khỏi chờ provider.

## Xóa Electron và phát hành

Sau P4, xóa `player-main.js`, `player-context.cjs`, `player-proxy.cjs`, Electron
preload/IPC và generated `player-runtime` đã được Rust thay thế; xóa dependency
Electron, runtime download/checksum/extraction/discovery, env `NEKOSTREAM_ELECTRON_PATH`
và package/test workflow kéo Electron. Chuyển những assets DOM/media còn cần vào
embedded assets có manifest/license/hash; không mang thư mục `node_modules`.

Port packaging/installer smoke và source-sync checks còn dùng Node sang Cargo
tooling. Lấy npm CLI và Electron oracle lịch sử từ commit/ref cố định; sau cutover
không giữ executable legacy host trong production main. Giữ nguyên corpus/gate
evidence và nhánh `npm-version`; không xóa dữ liệu Electron profile của người dùng
trước khi session import vào CEF được xác minh.

`runtime install` thôi tải Electron: giữ alias tương thích có thông báo rõ hoặc
chuyển sang kiểm tra bundle/prerequisite theo OS. `doctor --json` báo backend/engine,
version/codecs và lỗi prerequisite; không yêu cầu user cài Electron. Standard install
commands trong README giữ nguyên; installer lo dependency theo OS nếu đủ quyền,
không tự nâng quyền im lặng. CEF resources/helper/codec đi cùng release; các thư viện
hệ thống còn cần được công bố. Không yêu cầu người dùng tự tìm/cài CEF sau installer.

Updater tải native package + checksum, stage riêng, switch atomically, khởi động
binary mới cùng provider/data. Nếu player đang mở, queue apply tới khi player đóng;
không thay module/assets đang dùng hoặc replay internal-player/update arguments.
Rollback về **bản Rust đã kiểm chứng**, không dùng Electron fallback sau cutover.
Giới hạn updater hiện tại là archive 256 MiB/expanded 768 MiB; đo CEF bundle thật ở
P0 rồi điều chỉnh finite limits và tests theo artifact, không bỏ giới hạn hoặc để
bản mới tải được nhưng bị từ chối giải nén vì dùng quota cũ.

Trước tag/release: `cargo fmt --check`, Clippy warnings-as-errors và tests cho cả
CLI-only/full-feature helper (không để feature-gated CEF source bị bỏ qua),
unit gates/replay, release package smoke, matrix live và update N->N+1. Audit archive
và process tree không có Electron/Node; kiểm `PATH` global trên máy sạch. Bản đang
dùng Electron không được gắn nhãn là đã hoàn thành yêu cầu này.
