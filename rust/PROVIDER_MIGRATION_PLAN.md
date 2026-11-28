> Kế hoạch migration lịch sử, bao gồm các bước npm/desktop đã được thay thế. Cấu trúc và lệnh hiện hành: [README](../README.md), [TEST_INFRA](../TEST_INFRA.md). Không dùng backlog này để khôi phục npm CLI hoặc desktop/web.

> **Đã thay thế (2026-11-27):** tài liệu lịch sử trước khi chốt CLI-only, hoãn Anime47/AnimeHay và giữ iframe HDX/DU. Dùng [kế hoạch CLI mới](CLI_MIGRATION_PLAN.md). Các chỉ dẫn giữ desktop/web hoặc port ba provider bên dưới không còn áp dụng.

# Kế hoạch chuyển toàn bộ lõi scrape provider sang Rust

Ngày: 2026-11-27 · Trạng thái: **đề xuất để duyệt** · Chưa triển khai unit mới.

## 1. Mục tiêu và ranh giới hoàn thành

Chuyển nghiệp vụ scrape của **AnimeVietsub, Anime47 và AnimeHay** sang Rust,
qua một thư viện lõi và addon Node dùng napi-rs. Giữ các API mà CLI/web/Electron
đang gọi. Mỗi unit đi qua Rust Anything và được merge riêng sau khi qua kiểm thử.

**Trong phạm vi:** model/provider ID, URL/HTML utilities, fingerprint và domain policy,
throttle/retry/timeout, HTTP trực tiếp, HTML/API parsers, tìm kiếm/ranking, home/detail,
episodes/schedule/genre theo khả năng hiện có, server discovery, stream/HLS extraction,
nghiệp vụ auth/session/list/notification, metadata AniList/Jikan và cache liên quan.
AnimeHay giữ nguyên mức tính năng đang có; trạng thái maintenance không đồng nghĩa bỏ khỏi migration.

**Host adapters giữ TypeScript:** CLI/Vue, Electron/player, HTTP routes của ứng dụng,
Discord, API lưu trữ/mã hóa hiện tại và driver Playwright/Ghostery. Driver browser chỉ
thực hiện các tác vụ trình duyệt do lõi yêu cầu và trả snapshot/events; lựa chọn provider,
parse, retry/fallback và chọn stream phải chuyển vào Rust. JavaScript chạy trong trang
vẫn là payload của driver khi cần truy cập DOM/runtime của trang.

Đích của kế hoạch là **lõi scrape bằng Rust với host Node hiện có**, không phải app
standalone không có Node. Thay Playwright bằng driver Rust là nhánh mở rộng cần duyệt riêng.
Nghiệp vụ scrape nào còn nằm trong browser adapter phải được ghi thành blocker,
không được coi là đã port xong.

## 2. Hiện trạng đã kiểm tra

Bằng chứng: [`research/provider-migration-analysis.json`](research/provider-migration-analysis.json),
[`PORT_MAP.md`](PORT_MAP.md), `scrapers/base.ts`, `providers.ts`, `package.json`,
`electron-builder.json`, `.github/workflows/ci.yml` và `.github/workflows/release.yml`.

- Có 41 file TypeScript dưới `scrapers/`, khoảng 7.176 LOC theo bộ phân tích;
  thêm `provider-types.ts` và `providers.ts` ở ranh giới công khai.
- Unit đã port: `rust/rank-search-results-rs`, export `rankSearchResults`;
  map hiện ghi nhận last diff **319/319**. `cleanSearchQuery` vẫn ở TypeScript.
  Giữ nguyên bằng chứng và adapter CommonJS/object identity của unit này trong giai đoạn đầu.
- API provider gồm `search`, `getAnimeDetail`, `getEpisodes`, `getVideoServers`,
  `extractStreamUrl`, `getHomeCards`, `getSchedule`, `getAnimeByGenre`;
  giữ cả kết quả mặc định rỗng ở các tính năng provider chưa hỗ trợ.
- Analyzer đánh dấu nhóm `scrapers/` là `blocked` vì computed require tại
  `scrapers/search-native.ts`, và nhận diện vòng phụ thuộc qua auth/storage/logger.
  Đây là blocker của cách gom unit hiện tại; chưa phải kết luận rằng thuật toán không port được.
- Nhóm class `scrapers/providers/` có 0 export bridgeable theo analyzer.
  Một số parser nhận Cheerio objects hoặc callback nên đánh giá tự động chưa đủ để bridge an toàn.
- `start_here` tự động có Anime47 streams, provider IDs/registry, AVS streams,
  cùng player/UI/logger nằm ngoài phạm vi hoặc phụ thuộc host. Không dùng nguyên thứ tự đó:
  Anime47 streams còn đọc session, dùng clock và gọi browser/HTTP.
- Có bốn fixture HTML: AVS home/detail/episodes và Anime47 home. Parser checks
  hiện chủ yếu kiểm tra cấu trúc. Search checks có stub HTTP; domain/scraping checks đã
  kiểm tra nhiều policy nền tảng. `direct_tests: 0` từ analyzer không có nghĩa repo không có test.
- `tsconfig.json` là CommonJS. CI quality hiện chạy Ubuntu; release desktop hiện là Windows x64.
  `electron-builder.json` chưa liệt kê thư mục runtime Rust trong file allowlist của desktop,
  dù npm package đã có allowlist cho addon ranking. Cần xử lý riêng cả hai kênh đóng gói.

## 3. Kiến trúc đích và hợp đồng tương thích

```text
CLI / web-server / Electron
          |
Provider facade TypeScript — cùng method names, Promise và kiểu lỗi hiện tại
          |
Một addon Node napi-rs tại điểm tích hợp cuối
          |
Rust provider core
  ├─ models + JS compatibility + errors
  ├─ parser / ranking / domain / stream policy
  ├─ shared runtime: HTTP, throttle, cookies, caches, clock
  ├─ providers: anime47 / animevietsub / animehay
  └─ metadata + auth/list orchestration
          |
Host adapters: browser operations, encrypted persistence, logging, cache hooks
```

1. Chỉ truyền DTO thuần: HTML/JSON/text/bytes, URL, headers, cấu hình và snapshot session.
   Không truyền CheerioAPI, Page, Response, AbortSignal, class instance hoặc callback tùy ý.
   Browser/persistence dùng giao thức tác vụ và kết quả có kiểu, timeout/cancel và request ID.
2. Giữ nguyên field presence (`undefined` khác `null`), thứ tự mảng, quy tắc dedup,
   provider IDs, quality priority, header Referer/Origin, proxy scheme, error message/name
   và `instanceof` qua lớp chuyển đổi lỗi TypeScript.
3. Giữ facade `getProvider`, singleton/lazy creation và việc áp lại baseUrl hiện hành.
   Mỗi request lấy snapshot cấu hình/session có revision; thay domain/logout phải
   invalidation đúng, không dùng nhầm cookie giữa provider hoặc account.
4. Một chủ sở hữu cho throttle/domain/blocked-host/session cache trong quá trình chuyển.
   Không để hai bộ throttle JS/Rust độc lập làm tăng lưu lượng host; không nhân đôi retry.
5. Public async API không block Node event loop. Parser CPU chạy trên worker phù hợp;
   browser JS chỉ chạy trên luồng host. Có kiểm thử concurrent requests và shutdown.
6. Trong migration, dùng các unit crate do Rust Anything tạo để kiểm chứng độc lập.
   Cuối cùng gom implementation thuần Rust vào core và một addon; giữ harness cũ gọi
   implementation chung, giữ test baseline, rồi gate lại cả harness lẫn facade tổng.
   Không link mù nhiều generated addon/wire globals hoặc duy trì hai bản thuật toán.
7. Port ranking hiện có được tái sử dụng và chỉ hợp nhất ở bước cuối, sau khi corpus cũ
   vẫn match. Fallback cho dữ liệu đặc biệt như lone surrogate phải được thống kê và
   xử lý bằng compatibility layer hoặc ghi rõ ngoại lệ chờ duyệt; không che dưới con số 0% fallback.

## 4. Lộ trình theo đợt merge

Mỗi hàng có thể gồm vài PR nhỏ; trong một PR chỉ thay một unit hoặc một ranh giới liên quan.
P0/P1 là điều kiện mở các đợt port sau. Thứ tự provider đề xuất: Anime47 → AnimeVietsub → AnimeHay.

| Đợt | Phạm vi nguồn / công việc | Điều kiện để merge |
| --- | --- | --- |
| **P0 — Baseline và corpus** | Chốt model/method matrix cho cả ba provider; lưu reference outputs và request traces. Bổ sung fixtures thiếu cho A47 detail/API/episodes/streams, AVS schedule/servers/auth và toàn bộ AnimeHay. Tạo workload offline parser + provider pipeline. Spike browser task protocol và async bridge với dữ liệu giả. Chốt Rust/MSRV, Node/Electron và target Linux x64 + Windows x64. | TypeScript reference chạy lặp lại ổn định; mọi method đang hỗ trợ có ít nhất happy path, rỗng/lỗi và fallback path. Quyết định browser bridge thực hiện được, có bằng chứng Node main loop không bị khóa. |
| **P1 — Tách ranh giới và lõi dùng chung** | Giữ public imports bằng facade; tách data-only units khỏi loader, logger, storage và browser. Port HTML/URL compatibility, models/errors, Vietnamese title lookup và phần search còn lại. Tách pure domain/fingerprint/adblock policy khỏi effects. | Export mới nhận/trả dữ liệu thuần; analyzer nhận unit riêng; từng unit có record/diff/gate. Không thay hành vi provider hoặc format storage. |
| **P2 — Parsers Anime47** | `anime47/parsers/{cards,detail,episodes}.ts`: initial state, list mapping, HTML fallback, JSON-LD, episode normalization/dedup/order. Giữ API-vs-HTML precedence hiện tại. | Snapshot parity chính xác, không chỉ structural assertions; API payload lỗi/thiếu key, HTML cũ/mới, Unicode, duplicate và empty inputs đều có case. |
| **P3 — Parsers AnimeVietsub và AnimeHay** | AVS cards/detail/episodes/schedule và server-parser. Wrapper whole-page thay các tham số Cheerio. Tách parser hiện nằm trong `animehay.ts`, rồi port cards/detail/episodes/servers/schedule của nó. | Toàn bộ fixture ba provider match; clock được điều khiển cho schedule. Không còn Cheerio object qua FFI. AnimeHay không bị bỏ qua vì thiếu fixture. |
| **P4 — Runtime HTTP/domain/cache** | `http-client.ts`, phần effect của `fingerprint.ts`, `domain-resolver.ts`, fetch paths trong provider. Reuse async HTTP client, timeout/cancel, throttle 350 ms/host, retry+jitter, blocked-host escalation, manual override, verified-domain cache/cooldown, fan-out. | Local HTTP server kiểm chứng cả chuỗi request, redirect, cookie/header, timeout/abort, 403/429/520/challenge và fallback. State dùng chung hoạt động khi JS/Rust cùng tồn tại. Session/domain revision không race. |
| **P5 — Stream và browser fallback** | Pure `parseM3U8`, stream/server ranking, `nekostream-media://proxy`, direct HLS/MP4/DASH/iframe. Sau đó đưa orchestration từ AVS/A47 extractors, `interceptor.ts`, `crawler.ts` và AnimeHay interception vào Rust; host chỉ thực thi browser tasks. | Match StreamInfo, qualities, headers, referer, localStorage snapshot và thứ tự fallback. Replay browser events cho response/evaluate/click/timeouts/close; bảo toàn player/adblock policy. Không rò page/context, không tăng retry khi browser lỗi. |
| **P6 — Auth, lists, metadata** | Auth-session logic, AVS/A47 login result parsing, token/profile mapping, favorites/history/watch-status/notifications, pagination. Chuyển AniList/Jikan/external-api normalization/matching/cache/fallback. Browser login và encrypted storage là host adapters. | Synthetic session fixtures cover expired/logout/refresh/error/page merge. Token/cookie scope và cache invalidation đúng. External metadata lỗi vẫn không làm hỏng scrape. Không record bí mật tài khoản thật hoặc thực hiện ghi yêu thích hai lần trong shadow. |
| **P7 — Provider engine và cutover** | Lần lượt chuyển toàn bộ method của Anime47, AVS, AnimeHay sang Rust orchestration; giữ public class/facade. Chuyển cache hooks thành effects có kiểu. Gom core/addon, tích hợp ranking đã port, loại JS business-logic fallback còn sót khỏi đường chạy native. | Feature matrix đủ cho cả ba provider; mỗi unit và aggregate gate pass; kiểm thử ép native chứng minh thực sự gọi Rust. Không fallback ngầm trong contract đã chốt; rollback theo provider vẫn hoạt động. |
| **P8 — CI và phát hành** | Build/prebuild target artifacts; cập nhật npm files, desktop files/ASAR unpack, artifact naming và loader. CI Rust + Node + Electron smoke, installed/portable Windows và npm tarball ngoài checkout. Chốt report và migration map. | Artifact cài đặt chạy native ở cả Linux x64 và Windows x64; missing/wrong-arch addon có hành vi theo chế độ đã định. `npm run check`, mọi native suite và gate đều pass. Rust core xử lý toàn bộ nghiệp vụ trong phạm vi; JS cũ chỉ còn reference/rollback cho đến khi duyệt xóa. |

## 5. Các unit triển khai và thứ tự phụ thuộc

Đây là ID thiết kế; ID `bridge` chính thức phải lấy từ `analyze` sau khi tách module ở P1.
Không mặc định rằng đường dẫn file bất kỳ là unit ID hiện có của Rust Anything.

| ID | Nội dung | Phụ thuộc | Trạng thái |
| --- | --- | --- | --- |
| U00 | Ranking hiện có | Compatibility/adapter hiện có | Đã có port, last diff 319/319; giữ baseline |
| U01 | HTML/URL JS compatibility | Model DTO và error contract | **Unit port đầu tiên đề xuất**, sau P0 + tách module P1 |
| U02 | Provider models, lỗi và title lookup/search helpers | U01; giữ TS UI action types ngoài core | Chưa bắt đầu |
| U03 | Pure domain/fingerprint/adblock policy | U01/U02 | Chưa bắt đầu |
| U04–U06 | Anime47 cards → detail → episodes | U01/U02 | Chưa bắt đầu |
| U07–U11 | AVS cards → detail → episodes → schedule → server-parser | U01/U02/U03 | Chưa bắt đầu |
| U12 | AnimeHay pure parsers | U01/U02 + fixtures P0 | Chưa bắt đầu |
| U13 | Shared HTTP/domain runtime | U03 + async/browser/state spikes | Chưa bắt đầu |
| U14 | HLS và stream orchestration | U07–U13 + browser task adapter | Chưa bắt đầu |
| U15 | Auth/profile/session/list orchestration | U01/U02/U13/U14 + persistence boundary | Chưa bắt đầu |
| U16 | AniList/Jikan/external-api service | U01/U02/U13 | Chưa bắt đầu |
| U17–U19 | Provider engine A47 → AVS → AnimeHay | Các parser tương ứng, U13–U16 | Chưa bắt đầu |
| U20 | Aggregate core/addon và distribution | U00–U19 | Chưa bắt đầu |

Không merge cả cụm auth/storage/logger 4.254 LOC chỉ vì analyzer gợi ý một tangled wave.
Tách effects khỏi pure logic, giữ storage/logger làm adapter, chạy test reference sau mỗi lần tách.
Nếu một nhánh không thể tách mà giữ semantics, ghi blocker và duyệt lại ranh giới trước khi port.

## 6. Quy trình Rust Anything bắt buộc cho mỗi unit

1. Chọn unit chưa ai nhận, đọc source/risk samples và chạy `rust-anything rules .`.
2. Rerun `analyze` sau khi tách source; lấy đúng unit ID. `bridge` tạo crate riêng,
   không overwrite crate đã có. Đọc TASK.md và manifest trước khi viết port.
3. Record implementation TypeScript reference, thêm inputs thực tế và calls từ tests.
   Khi source đang bật native, ép implementation gốc; xác minh reference không vô tình gọi Rust.
   Các function declaration/export mà recorder không bắt được cần wrapper hoặc corpus rõ ràng.
4. Viết `src/port.rs`, thêm test cho các quy tắc suy luận; thêm dependency trong manifest.
   Thay signature thì `refresh`; giữ bindings được sinh tự động, loader CommonJS nằm ở adapter.
5. `build → diff → fuzz → bench → gate`. Sai khác phải sửa port, không sửa recordings để làm xanh.
   Chỉ re-record khi reference thay đổi có chủ ý, vẫn giữ corpus và test baseline cũ.
6. Với network/browser/state, diff cả DTO và effect/request trace bằng fixture replay.
   Unit gate không thay thế kiểm chứng provider pipeline hay package.
7. Tạo shadow drop-in bằng `rust-anything shadow` và tích hợp adapter thật sự.
   Chỉ đặt `RUST_ANYTHING_MODE=shadow` trên loader hiện tại không tự tạo so sánh hai implementation.
   Replay cùng response snapshot; không nhân đôi login, favorite, history writes hoặc request thật.
8. Sau khi được duyệt: chuyển provider/unit qua native, smoke compiled/packaged app,
   cập nhật map/report và giữ kill switch. Mỗi checkpoint báo cases, error coverage,
   fallback, request counts và timing, rồi mới nhận unit tiếp theo.

Ví dụ cho U01 **sau khi đã tạo module tách biệt** `scrapers/core/html-utils/` và corpus bên dưới:

```sh
rust-anything analyze . --json
rust-anything rules .
rust-anything bridge . scrapers/core/html-utils/ --name provider-html-utils-rs
RUST_ANYTHING_MODE=old rust-anything record rust/provider-html-utils-rs \
  --node-arg=--import=tsx \
  --inputs rust/provider-html-utils-rs/reference-inputs.jsonl \
  --from-tests -- node --import tsx checks/scraping-check.mts
rust-anything build rust/provider-html-utils-rs
rust-anything diff rust/provider-html-utils-rs
rust-anything fuzz rust/provider-html-utils-rs --cases 2000 --seed 20261127
rust-anything bench rust/provider-html-utils-rs
rust-anything gate rust/provider-html-utils-rs
rust-anything shadow rust/provider-html-utils-rs
rust-anything report rust/provider-html-utils-rs
rust-anything map . --write
```

Lệnh/corpus ví dụ này chưa được tạo/chạy trong lượt lập kế hoạch.
`go` phù hợp chọn một hot function; migration toàn core dùng analyze/bridge theo bản đồ,
không lặp `go` để tự chọn ngẫu nhiên unit kế tiếp. Profile benchmark parser và provider pipeline
trước khi hứa hẹn speedup; không lấy benchmark ranking suy ra tốc độ HTTP/browser.

## 7. Rủi ro phải giải quyết bằng corpus/spike

| Rủi ro có thật trong source | Hành động |
| --- | --- |
| `decodeHtml` dùng chuỗi replace theo thứ tự và `String.fromCharCode` | Record nested entities, code point lớn hơn 0xFFFF, invalid numeric entities, UTF-16/lone surrogates. Không thay decoder theo chuẩn khác trước khi có chấp thuận behavior change. |
| `absolutizeUrl(baseUrl, input)` nối chuỗi; một số caller truyền thứ tự đáng ngờ | Ghi nhận đúng hành vi hiện tại tại helper và caller. Không đổi mọi chỗ sang `url::Url::join`; bugfix là thay đổi riêng cần duyệt. |
| Cheerio selectors, text/HTML lỗi và HTML-vs-API precedence | Whole-page DTO wrappers; golden outputs đầy đủ; thử corpus trên scraper trước khi chọn hẳn. |
| JS Number/parseInt, Object.values/Map order, missing/null | Compatibility tests cho số, sort tie/dedup, integer-like keys, optional fields; không dựa vào HashMap iteration. |
| Regex lookaround/backreference, Unicode folding và UTF-16 offsets | Dùng regex/fancy-regex theo pattern; tests tiếng Việt, Kelvin sign/Turkish i/emoji, word boundary và offsets. |
| Auth/state và mốc thời gian động | Synthetic session, clock/random injection hoặc pin-clock; giữ Unix ms, cookie scope, refresh/logout và invalidation. |
| Browser/CDP và Ghostery không có chứng minh thay thế 1:1 | Giữ driver host hẹp; spike task protocol ở P0. Chromiumoxide là ứng viên riêng, không tự động chọn hoặc viết lại browser engine. |
| Mất throttle khi tách provider hoặc retry chồng lớp | Một coordinator/state owner; trace test đồng thời nhiều provider cùng host. |
| Fallback âm thầm làm test xanh dù native không chạy | Chế độ required-native và spy/counter/diagnostic engine; test binary thiếu, sai target và packaged require. |
| Chỉ kiểm tra npm, bỏ sót Electron artifact | Windows installer/portable + ASAR/native file smoke; assert runtime addon thực sự có trong từng artifact. |

## 8. Thư viện ứng viên và giới hạn

Chi tiết và nguồn chính thức: [`research/provider-dependencies.md`](research/provider-dependencies.md).

- napi-rs + Tokio: bridge async/runtime; bảo toàn Promise và kiểm thử thread/state ownership.
- Cheerio → `scraper`: fit **partial**, chưa chứng minh selector/text parity của repo.
- fetch/undici/cross-fetch → `reqwest`: ứng viên HTTP; browser TLS và cookie behaviors vẫn phải test.
- regex → `regex` hoặc `fancy-regex`; Unicode dùng compatibility helpers và `unicode-normalization` hiện có.
- ordered data → `serde_json` preserve_order/`indexmap`; contracts phải giữ missing/null rõ ràng.
- HLS → thử `m3u8-rs`, fit **chưa xác minh** với semantics parser hiện tại.
- Playwright → `chromiumoxide`: analyzer báo **partial**; kế hoạch mặc định giữ Playwright làm driver.
- Ghostery plugin: analyzer báo **unknown**, chưa có thay thế tương đương được kiểm chứng;
  giữ host integration và test chính sách chặn đang dùng.
- Electron/@electron/get, tsx, UI libraries và Discord: ở ngoài Rust core; `none/unknown`
  trong whole-app analysis không phải yêu cầu viết lại các thư viện đó trong dự án này.

## 9. Kiểm thử, rollback và Definition of Done

**Tầng kiểm thử:** pure functions → whole-page parsers → replay provider với HTTP/browser giả →
concurrency/state/error trace → Node compiled → npm tarball → Electron installed/portable.
Live provider smoke là tín hiệu bổ sung có ghi ngày/domain, không thay fixture CI deterministic.

Điều kiện hoàn thành từng unit:

- Diff N/N, mọi error path có chủ ý có input; fmt/clippy/tests/lockfile/API/build/coverage gate pass.
- Test và assertion baseline không giảm; seed/corpus lưu được; không hard-code outputs.
- Benchmark tính cả FFI, cold/warm cache, memory, request count và p50/p95 cho pipeline.
  Với unit migration chỉ ngang tốc độ hoặc chậm hơn: nêu số đo và duyệt trade-off,
  không đổi contract hoặc tuyên bố tối ưu hóa. Không tăng fan-out để làm đẹp benchmark.
- Native mode thực sự chạy Rust; TypeScript mode tái tạo baseline; shadow không gây effects đôi.
- Chế độ phát triển có thể fallback khi thiếu addon; CI/release native-required phải fail rõ
  nếu addon thiếu hoặc không load được. Có thử rollback ở đúng facade/provider.

Điều kiện hoàn thành toàn core:

1. Ba provider có matrix tất cả method hiện có và toàn bộ nghiệp vụ trong phạm vi chạy Rust.
2. Có report/gate cho từng unit, aggregate integration suite và `npm run check` đều xanh.
3. Linux x64 và Windows x64 có artifacts build/test đúng target; Node và Electron thật đều
   load native được. Chỉ công bố hỗ trợ target đã qua CI; macOS/ARM cần bổ sung matrix trước.
4. Không còn fallback scrape logic ngầm trong native-required path; browser/storage drivers
   giữ TS được liệt kê rõ là host boundaries, không dùng để che phần port chưa xong.
5. Map/report chỉ rõ fallback, sai khác được duyệt, nguồn reference và cách rollback.
   Chưa xóa source reference và kill switch cho tới khi có quyết định riêng.

Rollback trong migration: switch theo provider/unit về reference với cùng API và schema;
không cần migrate dữ liệu ngược. Hai biến có sẵn của ranking là
`RUST_ANYTHING_MODE=old` và `RUST_ANYTHING_UNIT_RANK_SEARCH_RESULTS=original`.
Các provider/unit mới cần định nghĩa và test switch tương ứng trong facade;
không giả định switch của ranking đã điều khiển được các provider khác.

## 10. Checkpoint duyệt và công việc kế tiếp

Các lựa chọn mặc định cần xác nhận trước khi triển khai: phạm vi gồm auth + metadata + AnimeHay;
Playwright/Ghostery tiếp tục làm driver; giữ API/storage/Electron; target đầu Linux x64 và Windows x64.
Nếu yêu cầu loại hoàn toàn Node/browser driver TypeScript, cần một kế hoạch mở rộng với spike
CDP/auth/adblock và tiêu chí hoàn thành mới trước khi port phần browser.

**Bước tiếp theo đề xuất:** duyệt P0 và việc tách module P1, sau đó port U01 HTML/URL compatibility.
Checkpoint sau P1, sau mỗi provider parser/runtime lớn và trước native cutover/release.
Mỗi PR có diff/gate report, fixture/effect trace và rollback; không tự merge PR lên nhánh chính
hoặc phát hành khi mới hoàn thành kế hoạch.

Rust Anything skill yêu cầu: “Wait for the user's approval of the plan and of the first unit.”
Do đó lượt này chỉ tạo kế hoạch và bằng chứng phân tích; mọi trạng thái unit mới đều là chưa bắt đầu.
