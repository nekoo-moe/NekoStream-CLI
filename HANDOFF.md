> Yêu cầu 2026-11-28: bỏ Electron, Rust sở hữu toàn bộ player host, giữ iframe
> HDX/DU và AnimeVietsub/Anime47. Đọc [PLAYER_MIGRATION_PLAN](PLAYER_MIGRATION_PLAN.md),
> ADR-010/011 và phần đầu MAP trước khi tiếp tục. Native CEF host đã có trong source;
> codec/sandbox, real-provider playback và Windows acceptance vẫn mở. Các kết quả
> Electron phía dưới chỉ là baseline lịch sử, không chứng minh native playback.
>
> Production crate ở root (`Cargo.toml`, `src/`, `tests/`); CEF host và assets nhúng ở
> `src/player/`, npm CLI cũ chỉ còn ở nhánh `npm-version`.
> Cargo version `2026.11.3` chưa đồng nghĩa native release đã được nghiệm thu.
> `cargo xtask verify-release` chặn publish cho đến khi acceptance hoàn tất.

## Native player checkpoint — 2026-11-28

- Runtime path trong source là Rust `nekostream-player` + pinned CEF/Chromium bundle;
  Electron launcher/runtime đã được thay khỏi production path trong checkout. HDX/DU
  vẫn là iframe thật, bao gồm iframe lồng nhau khác origin.
- Rust Anything gates: player policy `1912/1912`, adblock `1062/1062`, media `283/283`.
- CEF local network fixture pass: origin/referrer, cookie lifecycle, origin-scoped
  bearer, bounded CSP/XFO handling, Range/HEAD/CORS/error responses. Bằng chứng ở
  [cef-network-fixture.md](research/cef-network-fixture.md).
- `tests/native_player.rs` có fixture transport và ba playback tests được ignore mặc
  định: direct media, nested iframe và live-provider. Linux sandbox acceptance đã chạy
  direct H.264/AAC + VTT và nested cross-origin iframe, cả hai pass video/audio,
  pause/seek/resume và trusted close. Live HDX và Anime47 FE đã pass trên Linux; DU đang kiểm chứng security verification phía upstream. Direct fixture còn pass khi không đặt `CHROME_DEVEL_SANDBOX`. Counters không chứng minh âm thanh ra loa hoặc subtitle pixels; Windows vẫn cần CI/runtime evidence.
- Harness hiện yêu cầu rewind 15 giây sau forward-seek/resume để kiểm tra qua cửa sổ segment. Các live report hiện có được tạo trước assertion này và phải chạy lại trước khi dùng làm evidence release.
- `cef-bundle.json` giữ CEF 154.0.34 pin/hash Linux và Windows. Cả hai target còn
  `runtimeAcceptance: unverified`; file này chặn release cho tới khi có evidence.
- Cargo packaging xác thực bytes từng file CEF staged với archive pinned, streaming và chặn symlink/tamper. Windows dùng official CEF bootstrap + DLL Rust + manifest, truyền sandbox context vào CEF. Workflow native acceptance kiểm package direct/nested và installer/updater trên hai OS, không tự đánh dấu live-provider hoặc sandbox effectiveness đã đạt.
- CEF adapter để Chromium sở hữu `Origin` của browser requests; ép Origin provider lên tài nguyên khác origin từng gây `ERR_INVALID_ARGUMENT` và làm HDX không tải được asset thiết yếu. Header của Rust MediaProxy giữ nguyên contract.

## Updater checkpoint — 2026-11-28

`update` và menu Cập nhật đã có download/checksum/stage/switch/restart bằng Rust;
`update --check` chỉ kiểm tra. Giữ provider/data/history/session, không replay lệnh
update và không giữ asset path của bản cũ. Launcher export đúng install/bin metadata.
Local fmt/Clippy/tests và Linux installer pass; test từ managed release cũ xác minh
switch/restart, checksum rejection và rollback sau activation/child lỗi. Unix TTY
dùng exec: rollback khi exec thất bại, không giám sát crash sau exec thành công.
Thông báo background hiện khi menu render lại. Windows stack startup đã được sửa;
Windows executable/installer/update validation phải lấy từ CI của commit mới.

# Handoff — CLI Rust / AnimeVietsub + Anime47

2026-11-27. Scope được người dùng chốt: thực hiện toàn bộ plan bằng đội agent; CLI/AnimeVietsub Rust; yêu cầu mới mở rộng Anime47, vẫn hoãn AnimeHay; xóa standalone desktop/localweb/watch party; **giữ iframe HDX/DU**. Đọc [MAP](MAP.md), [DECISIONS](DECISIONS.md), [RULES](RULES.md). Skill: rust-anything.

## Implementation

- Native app `Cargo.toml` tại root có command API và menu: search/catalog/detail/episodes/servers/resolve/watch, scrape home/schedule/genres/genre/catalog, auth/account, history/settings/domains/doctor/runtime/update. `main` không còn npm CLI entrypoint, TypeScript nghiệp vụ hay Node/npm build path; npm-version giữ phiên bản cũ. Rust Anything recordings và pure reference units tiếp tục lưu tại các thư mục `*-rs/`, `reference/` và `research/` ở root.
- HTTP pool, atomic350ms/host pacing, cache/singleflight, deadlines/body bounds/cancel; native Rust CDP reuse external Chromium. Fresh-default domain fallback xác minh chuyển `.fan`→`.zone`, không cần override.
- AVS parser/iframe classification và ranking gọi Rust trực tiếp. Exact source snapshots dưới src/compat, cargo xtask verify-ports kiểm byte equality với gated harnesses. Production scraper0.27 khớp parser harness.
- Storage JSON/schema, GCM encryption/CBC legacy read, key derivation giữ tương thích qua synthetic TS↔Rust vectors. Atomic writes/private permissions; giữ dữ liệu provider hoãn. History100dedup, chỉ lưu sau player exit0. Metadata deadline/cache/confidence và Discord bounded best-effort worker.
- Player không require dist/storage hoặc TS CLI; private version1session snapshot sống đến khi child thoát, sau đó xóa. HDX/DU giữ iframe/bootstrap/isolation trong native CEF helper. Direct HLS có validated media-proxy protocol, Range/HLS rewrite/no-body handling.
- Player dùng Material Design 3 gọn: app bar48px, semantic neutral/teal roles, trạng thái tải/lỗi và Retry, controls48×48 có tên, visible focus và reduced motion. Đã kiểm adaptive560×360/660×400/1280×720, contrast7.99–14.35; research/player-material3-ui.json. Direct Artplayer dùng DIV container hợp lệ và chấp nhận video không có subtitle.
- Explicit player-dir lỗi không âm thầm dùng asset khác; runtime discovery kiểm execute permission. `runtime install` là command tương thích để kiểm native bundle, không tải runtime riêng. Catalog bounded concurrency, dedup/stop, JSONL, resume cursor và partial output khi lỗi/Ctrl+C (exit130).
- Anime47 catalog dùng `/anime/filter`, trả tổng/trang thật qua `catalog --section latest|trending|upcoming --page N`; menu có danh mục/sắp ra mắt, trang tiếp/trước/đến trang. Runtime giữ synopsis, genres/themes, số tập, ngôn ngữ, type/season/views/airdates/studios và canonical URL; ID `/phim/slug-number` được chấp nhận. Metadata đầy đủ có màn hình cuộn; age classification không còn bị hiểu thành điểm review. Không fetch detail riêng cho từng card.
- Anime47 server discovery gọi `/anime/watch/episode/{episodeId}` bằng phiên CLI đã lưu; `player_type` xác định HLS/direct/iframe. HLS và phụ đề đi qua validated media proxy; HDX/DU vẫn iframe. Provider stream handling được phát triển trước native cutover: các report Electron cũ cho thấy NF/FE từng phát video/audio, phụ đề Việt và seek qua segment, nhưng không chứng minh hiện tại trong CEF.
- Desktop shell, Vue web frontend/local API/watch party và workflow/deps riêng đã xóa; iframe player assets nhúng trong `src/player/assets/` giữ lại. Anime47 Rust dùng API hiện tại `animevui.com/api`, site/login `anime47.best`; AnimeHay tiếp tục hoãn. TypeScript Anime47 giữ làm reference dưới `reference/`. Preexisting ranking work/corpus được bảo toàn.

## Historical CLI / Electron verification

Các dòng playback/package dưới đây mô tả baseline trước native CEF cutover; không
dùng chúng để mở native release gate. Kết quả native hiện hành nằm ở checkpoint trên.

| Kiểm tra | Kết quả |
|---|---|
| Rust Anything AVS parser | gatePASS, diff372/372; evidence avs-parsers-rs/ |
| Rust Anything storage codec | gatePASS, diff313/313; evidence storage-codec-rs/ |
| Existing ranking | gatePASS319/319; không claim port mới hoặc speedup mới từ historical report |
| CLI legacy contract | gatePASS250/250 trước lift; pure Rust library sau lift; recordings giữ nguyên |
| App lift | lifted:true, blocker0; fmt/clippy/tests/replay pass; removed original.rs/NAPI fallback của CLI-contract |
| Original process replay | 5/5, businessfallback0; trycmd chạy recordings trong cargo test |
| npm run check | PASS before source cleanup; after cleanup lint/typecheck/player/context/proxy/policy-build pass |
| npm run check:rust | PASS: source equality, fmt, clippy-Dwarnings,37unit tests,4Anime47 integrations, trycmd5cases,6CLI contracts,10transport tests (browser/live opt-in riêng) |
| Actual Chromium integration | Reuse1launch cho3fetches; local HTTP/cancel/deadline/auth pagination passed |
| Fresh-default live AVS | Coldhome33cards14.284s; search24cards820ms; detail+1204episodes2752ms; DUiframe resolve; full21.03s |
| Synthetic Electron playback | HDX vàDU: nestediframe, video/audio decode, pause/seek/resume,close exit0 |
| Current Material3/synthetic player | 4/4: HDX/DU iframe, direct video không subtitle và authenticated Anime47 iframe; video/audio, pause/seek/resume,close; direct404 hiện error và Retry phát lại; controls nằm trong viewport. research/iframe-player-material3-current.json. Không phải remote Anime47 acceptance |
| Live DU playback | Remoteiframe1920×1080,22decodedframes,17794audioBytes,readyState4,errornull; ~10.9s afterCDP observation start |
| Live HDX | Đã sửa numeric `success: 1`; Dandadan offered HDX và decode video/audio remote trong iframe; research/iframe-player-hdx-current.json |
| Anime47 parsers | Rust Anything gate2357/2357; compat source snapshot khớp harness parsers-rs |
| Chrome adblock | Native CDP request/cosmetic/popup policy; explicit browser acceptance4/4; AVS/Anime47 login previews không nhập credentials. Timings trong research/browser-adblock-smoke.json là từng lượt riêng |
| Current live HDX/DU | Cả hai iframe decode video/audio và time/frame/audio tăng; research/iframe-player-avs-current.json. Một lượt remote, không phải long soak |
| Anime47 Rust watch (historical fixture) | Encrypted session → authenticated API → Electron → protected iframe decode; research/iframe-player-ui-synthetic.json là local fixture trước khi discovery đổi sang stream API |
| Anime47 catalog/metadata | Live API: 7.809phim/326trang, page1/2 khác nhau; upcoming21phim. research/anime47-catalog-current.json; PTY7/7catalog/upcoming/detail-scroll ở research/terminal-ui/catalog-smoke.json |
| Anime47 authenticated stream API | Phiên CLI đã lưu đọc được metadata/episodes/server; One Piece/JoJo FE HLS, Tongari NF/Omamori HLS; manifest/variant/segment/subtitle HTTP probe pass. research/anime47-stream-discovery.json; playback decode kiểm riêng |
| Historical Anime47 watch under Electron | PASS3/3 before native cutover: Tongari2 NF1080p/10subs, One Piece1 FE1080p/5subs, Steel Ball Run1 FE1080p/27subs; video/audio tăng liên tục, phụ đề Việt308/286/644cues; pause/seek/resume/close/history. FE seek+35s qua segment; research/anime47-live-{tongari,one-piece,steel-ball-run}.json. Ba mẫu, không phải native acceptance/long soak/toàn catalog |
| Terminal theme | Palette/logo/cards từ npm2026.11.1; final staged native binary PTY7/7: filter không dấu, provider switch, Unicode paste,42×18resize,NO_COLOR,Ctrl+C; research/terminal-ui/smoke.json |
| Historical runtime installation | Electron45.4.1 installation evidence chỉ là baseline trước native cutover |
| Packaging | Final release build/stage pass; outside-checkout package smoke5/5; packaged player HDX/DU/direct/Anime47 synthetic4/4. Bản đóng gói cũng pass playback thật One Piece/FE và Tongari/NF:1080p, phụ đề tiếng Việt, pause/seek+35s/resume/close/history. research/native-package-smoke.json, research/iframe-player-packaged.json, research/anime47-live-packaged-fe.json, research/anime47-live-packaged-nf.json và archive release/ |

Gate/behavior evidence: [lift checkpoint](research/lift-checkpoint.md), [replay](app-cases/replay-report.md), [implementation audit](research/implementation-audit.md). Live scrape có cả lần timeout trước đó: [live-avs-smoke](research/live-avs-smoke.md). Playback: [synthetic](research/iframe-player-synthetic.json), [liveDU](research/iframe-player-live.json), [HDXattempt](research/iframe-player-live-hdx.json). Runtime: [runtime-install-smoke](research/runtime-install-smoke.json).

## Performance

31original requests rồi31Rust requests trên cùng Chromium1255 và HTML local: exactHTMLhash31/31equal; documentrequests31/side, ancillary0/side. Browser launches31→1. Warm30p50:2572.373→468.808ms (**5.487×**, giảm81.775%);p95:3408.812→736.929ms. Cold3090.687→1276.774ms. [JSON](research/transport-benchmark.json), [methodology](research/transport-performance.md), rawoutput cùng folder.

Đây là browser lifecycle/readiness local, không phải numeric speedup cho mạng/provider thật hoặc media. Original-first sample order và máy desktop4logicalCPU có biến động; không có pairedliveprovider benchmark/longsoak. Parser/codec benchmarks đo boundary riêng; không gộp thành scrape-throughput claim. Historical ranking benchmark không thuộc tối ưu mới.

## Limits / next external acceptance

- HDX và DU đã decode video/audio từ provider thật trong iframe. Anime47 Rust watch đã pass3mẫu remote với phiên CLI đã lưu: Tongari2/NF, One Piece1/FE và Steel Ball Run1/FE, gồm video/audio liên tục1080p, phụ đề Việt, pause/seek/resume/close/history. Đây chưa phải long soak hoặc kiểm mọi phim/server/ngày; HTTP probe và local fixture vẫn là bằng chứng riêng.
- Phiên CLI đang có được sử dụng theo yêu cầu debug của người dùng; token/cookie/signed URL không ghi vào báo cáo. Không nhập credentials mới, không tự động bypass challenge. Account-list acceptance với tài khoản thật chưa được xác nhận riêng.
- Linuxx64 được build/run/package kiểm trực tiếp. Windowsx64 có workflow nhưng chưa chạy trên máy Windows; macOS/ARM ngoài matrixđầu. Tool lift cảnh báo không targettriplekhác; không suy workflow là nghiệm thu.
- CEF/Chromium là native dependency được bundle, vẫn là engine C++ do Rust host điều khiển. Native package chưa được phát hành khi acceptance còn mở. JSON settings/history/session/cache là mutable user data; không embed secrets.
- `autoPlayNext` hiện chuyển tập sau playerexit0; không có completion event phân biệt naturalend/manualclose. `defaultQuality` được giữ lưu trữ tương thích; chọn quality phát qua `watch --quality`, không hứa remoteiframe điều khiển resolution. Theo dõi rõ trong implementation-audit.
- GeneratedPORT_MAP chỉ nhận bridgeableharness +wiredglue, không tự nhận mọi asyncmodule đã viết lại. MAP.md mô tả implementation; không chỉnh generatedfile để bịa portcoverage.

Yêu cầu mới nhất của người dùng cho phép commit/push và hoàn tất GitHub release. Commit/push source đã kiểm tra để chạy Windows CI; chỉ tag/publish khi `cargo xtask verify-release` đạt. Hướng dẫn chạy/build/test/pack trong README và TEST_INFRA. Không sửa recordings hoặc acceptance flags để ép pass.
