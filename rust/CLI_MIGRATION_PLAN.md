> Implementation status (2026-11-27): người dùng đã yêu cầu thực hiện toàn bộ kế hoạch. CLI/AVS Rust và native cutover đã triển khai; Rust Anything lift/replay pass. Đây là kế hoạch gốc và acceptance criteria, không phải báo cáo nghiệm thu cuối. Kết quả đo, packaging và các phần chưa xác minh nằm tại [HANDOFF.md](HANDOFF.md).

# Rework NekoStream CLI sang Rust — AnimeVietsub trước

Ngày: 2026-11-27. Trạng thái: kế hoạch, chưa triển khai CLI Rust mới.
Tài liệu này thay thế hướng triển khai trong `PROVIDER_MIGRATION_PLAN.md`.

## 1. Phạm vi và kết quả phải đạt

- Toàn bộ entry point terminal, commands/menu, nghiệp vụ AnimeVietsub, HTTP/browser
  scraping, domain resolution, auth/list, storage/history/settings và các tích hợp CLI
  chuyển sang Rust. Không dừng ở một addon Node tối ưu ranking.
- **HDX và DU tiếp tục phát bằng iframe**, theo yêu cầu bổ sung của người dùng.
  Giữ trình phát CLI hiện có như một runtime ngoài tiến trình. Không chuyển hai server
  này sang mpv, không buộc chúng trả HLS/MP4, không bỏ iframe để đạt mục tiêu Rust.
- Xóa app desktop độc lập, website cục bộ, web API, watch party và hạ tầng build/release
  của chúng. `player.html` là asset trình phát CLI, không phải website/server cục bộ.
- Anime47/AnimeHay hoãn hoàn toàn trong bản Rust đầu: không port, không sửa adapter,
  không lấy parity hai provider này làm điều kiện hoàn thành AnimeVietsub. Code TS của
  chúng hiện vẫn tồn tại làm reference; dữ liệu cũ không bị xóa.
- Scrape AnimeVietsub phải có cải thiện **đo được** so với reference cùng workload;
  vẫn xem được phim thực tế. Microbenchmark ranking/parser không chứng minh playback.
- Lượt công việc hiện tại gồm đọc code, lập kế hoạch, lấy baseline offline và xóa
  desktop/web. Các wave port Rust bên dưới chưa được thực hiện.

Quyết định và giả định: [DECISIONS.md](DECISIONS.md). Tiến độ: [MAP.md](MAP.md).
Quy tắc phải giữ: [RULES.md](RULES.md). Tiếp tục phiên sau: [HANDOFF.md](HANDOFF.md).

## 2. Hiện trạng đã xác minh

Luồng CLI: `bin/nekostream.js` → `index.ts` → `cli/application.ts` → menu/flow →
`providers.ts` → `AnimeVietsubProvider` → `launchPlayer(StreamInfo)`.
`cli/flows/anime-flow.ts` lấy detail/episodes song song, chọn tập/server, ghi history,
cập nhật Discord và chạy player. `player.ts` chỉ còn launcher player sau cleanup.

Phân tích bằng Rust Anything `analyze(whole_app: true)`:

| Chỉ số trong tập source analyzer nhận diện | Trước cleanup | Sau cleanup |
| --- | ---: | ---: |
| Packages | 2 | 1 |
| Source files | 100 | 79 |
| LOC | 20.717 | 13.455 |
| Units | 37 | 28 |
| UI files được analyzer nhận diện | 24 | 0 |
| Shape | server | cli |

Đây không phải tổng mọi file/LOC trong repo. Analyzer bỏ sót một số HTML/JS assets
và checks `.mts`; `ui_files: 0` không có nghĩa player iframe đã bị xóa.
Bằng chứng: [cli-migration-analysis.json](research/cli-migration-analysis.json),
[scope-analysis-comparison.json](research/scope-analysis-comparison.json).

Ranking Rust đã có tại `rust/rank-search-results-rs`; report cũ ghi 319/319 cases và
1,2× ở ranh giới gọi addon. Đây là bằng chứng lịch sử của ranking, không phải số đo
scrape/playback mới. Giữ nguyên source, corpus, loader và tests của công việc có sẵn.

### Các điểm nghẽn thực tế

| Source | Hành vi hiện tại | Hướng cải thiện trong Rust |
| --- | --- | --- |
| `scrapers/providers/animevietsub.ts:408`, `:493` | Mỗi browser fetch launch/close Chromium | Pool browser sống suốt phiên CLI; context theo session/provider; page lease hữu hạn |
| Cùng file `:453`, `:479`, `:500` | CF loop tới 20s, card selector tới 12s, settle 1s và teardown 500ms | Điều kiện ready riêng cho home/detail/episodes; trả sớm; deadline tổng; cleanup không sleep vô điều kiện |
| `streams/extractors.ts:119` | Generic extraction chờ 3s rồi 2s | Chỉ tối ưu fallback cần interception; không thay nhánh iframe HDX/DU |
| `auth/animevietsub/lists.ts:22`, `:173` | Browser mới mỗi trang; phân trang tuần tự, thêm 300ms/trang | Dùng lại context đăng nhập, bounded pagination, giữ thứ tự/dedup |
| `animevietsub.ts:704` | Thử hai URL search tuần tự, sau đó browser fallback | Cache transport health, coalesce cùng request, thử URL hữu ích trước |
| `animevietsub.ts:755` | Detail đợi metadata AniList | Cache/deadline enrichment; không chặn episodes hoặc player khi metadata lỗi |
| `animevietsub.ts:814`, `:838`; `interceptor.ts:90` | Một số AJAX/playlist fetch không qua timeout/throttle chung | Một transport coordinator; cancel, deadline, retry budget rõ ràng |
| `scrapers/fingerprint.ts:228` | Throttle hiện chưa reserve slot nguyên tử giữa caller đồng thời | Scheduler có reservation và pacing theo host, độc lập với concurrency cap |

Throttle thật là **350ms/host** (`scrapers/http-client.ts:14`), không phải comment
800ms cũ trong provider. Giữ mức khởi đầu này khi so sánh; không tăng tải provider
để tạo số benchmark đẹp. Network latency và challenge không tự hết khi đổi ngôn ngữ.

### Baseline offline đã chạy

[bench-avs-reference.mts](research/bench-avs-reference.mts) đọc ba fixture AVS có sẵn,
warmup 5 lần, đo 100 lần/parser, không gọi mạng hay đọc session thật.

| Parser | Kết quả | p50 | p95 |
| --- | ---: | ---: | ---: |
| Home cards | 30 cards | 68,17ms | 137,20ms |
| Detail | 1 detail | 138,14ms | 228,11ms |
| Episodes | 46 episodes | 36,25ms | 48,92ms |

Node v22.23.4, Linux x64, máy phiên này. Số đo một lượt, chịu nhiễu hệ thống;
không phải SLA hoặc kết quả Rust. Xem [JSON](research/avs-reference-baseline.json).
Rust Anything profile cùng workload trong [avs-reference-profile.json](research/avs-reference-profile.json)
gợi ý port `parseDetailFromHtml` và `parseHomeCards` cùng parser boundary. Phần lớn
thời gian nằm trong thư viện DOM; inclusive times có thể chồng nhau, không cộng các
phần trăm thành tổng. Các line trong profile qua loader TS có thể khác source.

Chưa có baseline mạng, authenticated lists hoặc thời gian có frame đầu tiên;
chưa thực hiện live playback trong lượt lập kế hoạch.

## 3. Kiến trúc đích

```text
nekostream (Rust executable)
 ├─ clap commands / interactive terminal menu
 ├─ application services: browse, scrape, watch, auth, history, settings
 ├─ AVS engine: parsers + server resolution + iframe/direct stream DTOs
 ├─ HTTP client pool + domain scheduler + cache + cancellation
 ├─ browser adapter Rust/CDP: scrape/login khi HTTP không đủ
 ├─ storage: settings/history/session/domain-cache tương thích
 └─ iframe player launcher
       └─ Electron player runtime (giữ)
            player-main.js + player.html + webview-preload.js
            isolate.js/css + ArtPlayer/HLS.js + host/ad policy
            HDX/DU iframe, request headers, cookies/localStorage
```

Mục tiêu là **CLI và nghiệp vụ chạy Rust, với runtime phát iframe ngoài tiến trình**.
Không gọi đây là một binary tự chứa hoàn toàn hoặc repo không còn JavaScript:
Electron/Chromium và các asset player vẫn là phụ thuộc được giữ có chủ ý. Browser
scraping Rust cũng vẫn cần Chromium cài sẵn/cached, không nhúng browser engine vào Rust.
Không dựng lại local website/API hoặc chuyển sang Tauri để thay app desktop đã xóa.

Layout đề xuất (chưa scaffold): `Cargo.toml` tại root làm executable; thư viện core gồm models,
compat, parsers, transport, domains, avs, storage, auth, metadata, playback, presence.
Các crate do Rust Anything tạo là harness chuyển đổi; cuối cùng dùng implementation
thuần Rust từ core, bỏ N-API khỏi đường chạy terminal. Tách crate thêm chỉ khi có
ranh giới cần kiểm chứng/đóng gói, không tạo một crate cho mỗi helper nhỏ.

### Hợp đồng iframe và player

1. `extractFromAbyssServer`/`extractFromDUServer` (`streams/extractors.ts:24`, `:57`)
   tiếp tục trả `type: 'iframe'`. Giữ embed URL/params, Referer/Origin/UA, quality,
   provider và session/localStorage. Không xem thiếu direct media URL là thất bại.
2. Giữ `nekostream-media://proxy` cho các đường direct hiện dùng custom protocol;
   không đưa custom URL vào parser URL HTTP hoặc tự thay protocol trong migration.
3. Rust launcher giữ payload base64 JSON `NEKOSTREAM_CLI_STREAM`, debug chỉ bật
   theo setting, spawn không qua shell, wait/exit/cancel đúng; player đóng thì trở
   lại CLI. Giới hạn kích thước payload và giữ bí mật ngoài argv/log.
4. **Dependency ẩn cần xử lý trước bỏ TS runtime:** `player-main.js:49` require
   `dist/player-policy`, `:648` require `dist/storage` để giải mã cookie. Chuyển
   phần glue này sang contract player-owned: policy data có nguồn duy nhất và
   snapshot session do Rust đọc/giải mã, truyền qua kênh riêng có version/scope.
   Player vẫn validate cookie/host/payload. Không giữ nguyên cả storage/provider
   TypeScript chỉ để hai require này còn chạy, cũng không copy crypto sang JS lần nữa.
5. Freeze iframe rendering, preload, ad/popup isolation và token scoping. Thay đổi
   glue có characterization riêng; không tranh thủ viết lại player UI.
6. Gate iframe: HDX và DU đều load đúng embed, xuất frame/audio, pause/resume/seek
   khi provider hỗ trợ, đóng/mở lại, đổi tập/server, session còn/hết hạn. HTTP 200
   hay một StreamInfo khác null chưa chứng minh xem được phim.

## 4. Thiết kế CLI mới

Giữ `nekostream`, `--help`, `--version` và menu TTY tiếng Việt. Thêm interface
không tương tác để script và Rust Anything replay kiểm chứng được:

```sh
nekostream search "one piece" --json
nekostream detail <anime-id> --json
nekostream episodes <anime-id> --json
nekostream servers <episode-id-or-url> --json
nekostream resolve <episode-id-or-url> --server HDX --json
nekostream watch <anime-id> --episode 1 --server HDX
nekostream scrape home --section latest --page 1 --json
nekostream scrape schedule --json
nekostream scrape genre <genre> --page 1 --json
nekostream scrape catalog --max-pages 5 --concurrency 2 --jsonl
nekostream auth login
nekostream account favorites --json
nekostream history list --json
nekostream settings show --json
nekostream doctor --json
```

Đây là giao diện đề xuất, **chưa có trong CLI TS hiện tại**. `resolve --json` vẫn
trả iframe cho HDX/DU; không in cookie/token mặc định. Provider mặc định AVS;
request Anime47/AnimeHay trả lỗi `provider_deferred`, không chạy TS fallback ngầm.
`scrape catalog` có max-pages/concurrency/deadline và Ctrl+C trả partial/cursor rõ
ràng; không quét vô hạn. Retry không được làm ghi favorite/history hai lần.

stdout chỉ dữ liệu khi `--json`/`--jsonl`; spinner/log/error ở stderr, không ANSI
khi pipe hoặc `NO_COLOR`. Exit codes đề xuất: 0 thành công, 1 lỗi runtime/network,
2 tham số sai/provider hoãn, 3 cần đăng nhập, 4 không có dữ liệu/stream, 130 Ctrl+C.
JSON có schema version, error code và message; lựa chọn server/tập bắt buộc phải
đủ khi stdin không phải TTY, không treo chờ prompt. Không khóa snapshot theo màu,
padding terminal hoặc timestamp; khóa DTO, thứ tự, lỗi, exit/effect contracts.

## 5. Thư viện và những chỗ không có thay thế 1:1

Nguồn chính thức, fit và semantic traps ở [cli-dependencies.md](research/cli-dependencies.md).

| Hiện tại | Đích / quyết định | Fit / giới hạn |
| --- | --- | --- |
| tsx, TypeScript, Node CLI | Rust executable, clap | `tsx` fit none: bỏ khỏi runtime terminal cuối, không tìm crate chạy TS |
| prompts-wrapper, chalk, ora | inquire/crossterm nếu cần, anstream/owo-colors, indicatif | Thiết kế lại menu, không hứa pixel/grid parity |
| Cheerio | scraper | Partial: selectors, text/entity, DOM lỗi và thứ tự phải diff |
| fetch/undici/cross-fetch | reqwest + Tokio | Pooled HTTP tốt; không giả lập browser fingerprint/Cloudflare |
| Playwright | chromiumoxide | Partial: handler lifecycle/CDP/login phải spike; giữ Chromium thực |
| Ghostery plugin | Browser routing + policy hiện có; đánh giá adblock engine nếu thiếu | Unknown: chưa chứng minh parity filter engine, không tự viết replacement toàn bộ |
| JSON/maps/regex | serde/serde_json, indexmap, regex/fancy-regex, Unicode helpers | Giữ missing/null, order, UTF-16 offsets, regex ASCII JS |
| AES-GCM + legacy CBC | aes-gcm, sha2, cbc/aes, base64/hex | Byte-format và key derivation phải cross-language test |
| Cache | moka future cache | TTL + singleflight theo URL/provider/session revision |
| Discord RPC | discord-rich-presence | Ứng viên, optional; lỗi không block scrape/player |
| electron/@electron/get | Giữ external player + launcher/cache/discovery Rust | Unknown trong analyzer không có nghĩa phải port Electron sang Rust |
| ArtPlayer, HLS.js, Eruda | Giữ trong player runtime | Không có Rust replacement cần dùng; Eruda vẫn opt-in local asset |
| @inquirer/prompts | Kiểm tra usage khi dọn deps terminal | Analyzer unknown/used_by=0 chưa đủ chứng minh có thể xóa |

Pin crate versions, features, Cargo.lock và MSRV sau spike tại W0; không dùng `latest`
làm release policy. Target mặc định đề xuất Linux x64 trước, Windows x64 tiếp;
chỉ công bố target đã CI/smoke. macOS/ARM hoãn, không giả vờ đã kiểm chứng.

## 6. Waves triển khai và điều kiện thoát

| Wave | Công việc, source và dependency | Điều kiện thoát |
| --- | --- | --- |
| **W0: Contracts/baseline** | Freeze TS reference AVS, input/effect fixtures, cùng throttle/cache state. Spike Rust→iframe player và Rust CDP fetch/login sớm. Chốt phạm vi runtime và packaging. | HDX/DU iframe handoff chứng minh khả thi; corpus không có secret; baseline parser + HTTP/browser + time-to-frame tái lập; dependency blockers liệt kê |
| **W1: Pure AVS core** | DTO/errors/compat → HTML/URL helpers/title lookup → cards/detail/episodes/schedule/server-parser/HLS policy; giữ ranking crate cũ, tích hợp lại sau. | Rust Anything diff/gate từng unit; outputs đầy đủ chứ không chỉ invariant; parser bench gồm overhead boundary; không đổi iframe |
| **W2: Transport/domain** | reqwest pool; atomic host scheduler, timeout toàn body, cancellation/retry/jitter, cache/coalescing; domain registry/resolver override/cache/verification. Phụ thuộc models/errors W1. | Fake origin trace đúng headers/cookie/redirect/request count; cancel/429/challenge tests; không tạo hai throttle khi Rust/TS cùng tồn tại |
| **W3: Browser/auth/storage** | CDP browser pool, bounded page leases, session contexts, AVS login/lists; JSON files, key/crypto/history; bỏ browser launch-per-page. W0 spike, W2 transport và codec W1. | Cookie scope/expiry/logout/domain switch đúng; không leak page/context/process; legacy session đọc được; authenticated list order/dedup đúng |
| **W4: AVS engine + scrape commands** | Toàn bộ methods AVS trong `animevietsub.ts`, coordinator HTTP→browser, AJAX servers và iframe stream DTO; batch catalog/pagination hữu hạn. W1–W3. | Home/search/detail/episodes/servers/resolve/schedule/genre/account có replay; benchmark p50/p95 và throughput cùng request budget tốt hơn baseline; lỗi typed |
| **W5: Rust CLI + player handoff** | `Cargo.toml` tại root front door theo lộ trình dưới; commands + interactive flows, terminal restore/signals; history/settings; launch/cache player; loại require TS của player bằng contract versioned. | CLI replay 100%; HDX/DU iframe playback thật; package player đủ assets; watch hoàn tất quay về CLI, không có desktop/web listener |
| **W6: Enrichment/integration/release** | AniList/Jikan/external metadata và Discord thuộc CLI chuyển Rust; update checker không gọi npm để cập nhật binary; distribution Linux/Windows + checksums; bỏ N-API/TS fallback terminal. | Optional service failure không block core; quality + scoped gate/replay + installed-artifact smoke; không còn nghiệp vụ CLI/scrape chạy Node |

W0 thử hai rủi ro lớn sớm; không đợi port hết parser mới phát hiện mất playback/auth.
W5 front door có thể scaffold sớm ngay sau recordings W0, rồi wire dần W1–W4;
wave ở bảng thể hiện phụ thuộc/điều kiện hoàn tất, không buộc chờ tới cuối mới có executable.
Metadata/UI/provider có vòng import trong TS: tách effects/DTO boundary, không port
cả SCC hàng nghìn LOC một lần chỉ vì analyzer gộp chung.

### Unit port đầu tiên và thứ tự thực tế

Analyzer tự động đề xuất `player-policy.ts`, UI, `providers.ts`, Anime47 streams…;
không dùng nguyên danh sách vì lệch mục tiêu hiệu năng/phạm vi. Chọn:

1. **U01 — AVS whole-page parser boundary**, bắt đầu cards/detail theo profile,
   thêm episodes; phụ thuộc HTML/URL/title compatibility đi cùng. Public inputs
   là `(html, id?, baseUrl)` và owned JSON DTO. Không bridge CheerioAPI/DOM/callback.
2. U02 — schedule/server-parser + HLS/direct/iframe DTO policy.
3. U03 — domain/pacing/cache/HTTP; U04 — session/storage codec và state.
4. U05 — Rust browser pool/login/list, U06 — AVS coordinator và bounded scrape.
5. U07 — terminal/command application + player launcher contract.
6. U08 — optional metadata/Discord/update + packaging/cutover.

Đây là **ID thiết kế**, chưa phải `bridge` ID. Hiện parser unit thật là
`scrapers/providers/animevietsub/parsers/`; các export DOM không bridge trực tiếp
được. Tạo wrappers/refactor ranh giới pure trong reference, giữ behavior, chạy
checks, chạy lại analyze rồi lấy unit ID thật. `scrapers/` đang blocked vì computed
require tại `search-native.ts:28`; không cần JS engine chỉ để thay loader native.
Provider classes có ít/không bridgeable exports: tách hàm DTO hoặc dùng process/effect
replay cho orchestration. Không đánh dấu ready chỉ vì class compile được.

## 7. Quy trình Rust Anything

Mỗi unit: nhận việc trong MAP → đọc RULES/risk source → bridge → record reference →
port `src/port.rs` → refresh nếu đổi signature → build → diff → bench → gate →
shadow/replay → wire vào Rust CLI → cập nhật map/report. Không sửa expected output
để match port, không bật native khi gate chưa pass, không nhân đôi effects khi shadow.

Lệnh mẫu sau khi W0 chuẩn bị wrappers/corpus; **chưa chạy các bước port này**:

```sh
rust-anything analyze . --whole-app --json
rust-anything rules .
rust-anything bridge . <unit-id-tu-analyze> --name avs-parsers-rs
RUST_ANYTHING_MODE=old rust-anything record rust/avs-parsers-rs \
  --node-arg=--import=tsx --inputs rust/avs-parsers-rs/reference-inputs.jsonl
rust-anything build rust/avs-parsers-rs
rust-anything diff rust/avs-parsers-rs
rust-anything bench rust/avs-parsers-rs
rust-anything gate rust/avs-parsers-rs
rust-anything shadow rust/avs-parsers-rs
rust-anything map . --write
```

`reference-inputs.jsonl` phải được tạo tại W0/W1, không phải file đã tồn tại.
Ghi thêm calls từ offline tests khi recorder bắt được; generated strings không
thay thế whole-page HTML/JSON và request traces. Unicode/entity/JS number/order
compatibility phải có inputs riêng. Dùng fuzz bổ sung khi unit bridge hỗ trợ.

Whole CLI: `app record` với help/version/unknown args/non-TTY và inputs xác định;
interactive menu dùng scripted PTY + fake provider/player harness, không record
live Internet/menu vô hạn. Kiểm tra doc auto-discovery để không chạy install/update
examples. Chỉ normalize noise xác định (timestamp/id), không wildcard toàn output.
Original replay phải 100% trước `app front-door`; wire từng unit và replay lại.

**Phạm vi lift:** `app lift` của repo gốc có thể đòi cả JS player, Anime47/AnimeHay
và developer scripts. Không khai chúng là đã port. Tạo reference/harness có phạm vi
CLI+AVS rõ ràng, giữ player là external-process fixture, rồi analyze/record/replay/lift
trên phạm vi đó nếu công cụ biểu diễn được. Nếu lift không hỗ trợ ngoại lệ runtime
player, ghi blocker công cụ và dùng explicit release checklist; không ép bỏ iframe,
không báo toàn repo thuần Rust. Không xóa TS reference trước khi parity/perf xác nhận.

## 8. Storage và semantic compatibility

- Giữ `~/.nekostream-cli/`, settings/history/auth-sessions/home-cache/domain-cache
  JSON hiện có; Unix milliseconds; history newest-first, dedup `(provider, animeId)`,
  tối đa 100. Giữ unknown/deferred-provider records khi ghi lại file.
- Session GCM: `gcm1:<iv hex 12 bytes>:<tag hex 16 bytes>:<ciphertext base64>`;
  key SHA-256 của UTF-8 `nekostream-cli:${hostname}:${username}:auth-v1`, không AAD.
  Legacy CBC 16-byte IV + PKCS#7 chỉ đọc; không nhận `plain:`. Test vector synthetic
  TS↔Rust, tag sai/invalid encoding/expiry; file mode 0600 ở hệ hỗ trợ.
- Không đổi cách lấy hostname/username hoặc chuyển keychain âm thầm; sẽ làm mất
  khả năng đọc session cũ. Rust writes dùng temp + rename/permission bảo toàn file.
- Giữ DOM order/dedup/tie sort, number parsing, Vietnamese/Unicode/UTF-16 offsets,
  missing khác null, relative URL và entity behavior. Ví dụ episode duplicate
  numbering tại `parsers/episodes.ts:25`, regex backreference tại `cards.ts:136`.
- Network tests gồm CF challenge 200/403/520, 429 Retry-After, redirect host lạ,
  cookie hết hạn, response quá lớn, timeout trong body, user cancel và shutdown.
  Không mặc định reqwest có cùng TLS/browser identity như Chromium.

## 9. Hiệu năng, kiểm thử và Definition of Done

W0 bổ sung fixtures còn thiếu: AJAX backup/default JSON+HTML, watch PLAYER_DATA,
HDX/DU iframe params, schedule/genre, account pagination, HLS direct/custom-proxy.
Mọi snapshot phải bỏ secrets và signed URL sống lâu; không lưu session thật vào git.

Đo riêng public/authenticated, HTTP/browser, cold/warm/cache hit-miss. Parser ít
nhất 100 samples; pipeline local replay ít nhất 30 samples sau warmup. Live smoke
có ngày/domain/server và tải giới hạn, không dùng làm load test provider.

| Phép đo | Tiêu chí |
| --- | --- |
| Functional parity | Diff N/N và gate mọi unit trong phạm vi; CLI process/effect replay 100% |
| Scrape throughput/latency | Cùng page/item outputs, request pacing/concurrency, cache/session và network responses; pages/s, items/s, elapsed p50/p95 |
| Mục tiêu tối ưu đề xuất | Sau khi có pipeline baseline, nhắm giảm ít nhất 20% p50 cho workload scrape chậm đã chọn, p95 không tệ hơn; báo độ dao động và các case chưa đạt, không xem đây là speedup đã có |
| Resource | CPU/peak RSS, request count, browser launches/pages/context leaks, fallback rate; thêm soak bounded-crawl |
| Browser reuse | Warm session không spawn Chromium mỗi trang; cancel/error trả lease và kết thúc process đúng |
| Playback | HDX và DU vẫn iframe; frame/audio thật, điều khiển cơ bản/đổi tập/đóng player, auth và header context đúng |
| Packaging | Binary Rust ở ngoài checkout vẫn tìm đúng player/assets/runtime; không lệ thuộc `dist/storage.js`/CLI Node, không website listener |
| Final scope | Không TS/Node fallback nghiệp vụ CLI/AVS; player JS external được liệt kê, Anime47/AnimeHay lỗi deferred rõ ràng |

Rust gate không thay thế playback thật, installed-package test hoặc network-effect
replay. Không dùng tỷ lệ fallback của CLI để che player external: báo hai chỉ số
riêng, “business fallback = 0” và “iframe runtime = Electron, có chủ ý”.

Rollback giai đoạn chuyển: unit kill switch/reference command riêng, giữ schema;
không chạy double login/favorite writes. Bản phát hành Rust cuối không fallback
ngầm sang CLI TS; khi lỗi quay về bản reference bằng release rollback rõ ràng.

## 10. Cleanup được thực hiện trong lượt này

Đã xóa `web/`, `desktop-main.js`, `desktop-preload.js`, `electron-builder.json`,
`cli/web-server.ts`, `cli/party/`, checks/preview/tests riêng của web, assets icon
desktop, icon generator và workflow release Windows desktop. Gỡ `electron-builder`,
direct deps `ws/@types/ws`; dependency transitive còn cần browser không bị ép xóa.

`npm start` chạy CLI, bỏ menu/flags mở desktop/web, unknown argument trả exit 2;
CI/Dependabot/dependency updater không gọi web build, package allowlist/check không
đòi desktop/web assets. Clean build xóa output web server cũ trong dist.

Giữ `player.ts` launcher, `player-main.js`, `player.html`, preload/isolate assets,
Electron/ArtPlayer/HLS.js/Eruda và policy checks vì đây là đường phát iframe được yêu cầu.
Không sửa logic HDX/DU, không thay đổi adapter Anime47/AnimeHay, không ghi đè công
việc ranking Rust có sẵn. Kết quả validation thực tế ghi tại HANDOFF sau khi chạy.
