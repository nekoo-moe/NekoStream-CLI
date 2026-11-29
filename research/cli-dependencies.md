# Nguồn kỹ thuật cho CLI Rust + iframe runtime

Ngày kiểm tra 2026-11-27. Các crate là ứng viên, chưa pin version hoặc chứng minh
parity dự án. Tài liệu này thay phần lựa chọn kiến trúc trong provider-dependencies.md cũ.

| Ranh giới | Nguồn primary | Khả năng và trap cần kiểm chứng |
| --- | --- | --- |
| Commands | [clap tutorial](https://docs.rs/clap/latest/clap/_derive/_tutorial/) | Subcommands/help/validation; giữ version/exit và dữ liệu JSON, không áp đặt clap help text vào golden reference TS |
| Prompts | [inquire](https://docs.rs/inquire/latest/inquire/) | Select/filter/password; layout khác grid hiện tại, TTY cleanup/signal cần test |
| HTTP pool | [reqwest Client](https://docs.rs/reqwest/latest/reqwest/struct.Client.html), [ClientBuilder](https://docs.rs/reqwest/latest/reqwest/struct.ClientBuilder.html) | Reuse client/connection pool, cookie/redirect/timeout. Không có tương đương TLS/JS challenge với Chromium |
| Concurrency | [Tokio Semaphore](https://docs.rs/tokio/latest/tokio/sync/struct.Semaphore.html) | Bound requests/pages; semaphore không phải rate limiter. Cần reserve time slot per host và cancellation cleanup |
| Cache | [moka future Cache](https://docs.rs/moka/latest/moka/future/struct.Cache.html) | TTL và try_get_with coalescing; key có session/domain revision, không cache signed media URL quá hạn |
| HTML | [scraper](https://docs.rs/scraper/latest/scraper/) | html5ever/CSS selector; Cheerio :has/text/serialization/order phải diff. Trả owned DTO trước async boundary, kiểm tra Send/features của version đã pin |
| JS regex | [fancy-regex](https://docs.rs/fancy-regex/latest/fancy_regex/) | Lookaround/backreference; Unicode JS và runtime backtracking vẫn khác, đặt giới hạn/record traps |
| HLS direct | [m3u8-rs](https://docs.rs/m3u8-rs/latest/m3u8_rs/) | Chỉ dành nhánh direct/custom proxy hiện có, không dùng để thay iframe HDX/DU |
| Crypto | [aes-gcm](https://docs.rs/aes-gcm/latest/aes_gcm/), [cbc](https://docs.rs/cbc/latest/cbc/) | GCM no AAD, nonce/tag layout, CBC PKCS#7 read-only; không chọn API theo trí nhớ version cũ |
| Browser scrape | [chromiumoxide](https://docs.rs/chromiumoxide/latest/chromiumoxide/) | CDP, handler task và Chromium thực; spike cookie/network events/login/redirect. Partial fit với Playwright |
| Browser reference | [Playwright Page](https://playwright.dev/docs/api/class-page) | Dùng làm reference behavior cho evaluate/events/navigation; Page/Context không truyền qua N-API |
| Discord | [discord-rich-presence](https://docs.rs/discord-rich-presence/latest/discord_rich_presence/) | Unix/Windows IPC, cần test reconnect/timeouts, optional background task |

Không chọn QuickJS chỉ vì analyzer đánh dấu computed require: require loader addon
không phải thuật toán cần eval. Nếu phát hiện JS decoding thật sau này, phải nghiên
cứu riêng, không dùng JS engine làm browser/DOM replacement.

Người dùng yêu cầu giữ iframe HDX/DU: Electron/ArtPlayer/HLS.js/Eruda của CLI player
được giữ ngoài Rust business core. Không chọn mpv/Tauri/WebView thay player trong
kế hoạch này. Unknown fit của Electron/Ghostery không được lấp bằng implementation
tự viết rồi tuyên bố parity; Ghostery còn là blocker của browser fallback nếu policy
tương đương chưa được kiểm chứng.

Storage contract kiểm từ `storage.ts`: SHA-256 seed chứa hostname/username như Node,
GCM iv 12 bytes/tag 16 bytes/ciphertext base64, no AAD; CBC legacy 16-byte IV + PKCS#7;
history max 100/newest-first/provider+anime dedup; quyền file 0600. Cross-language
vectors phải dùng identity/cookies synthetic, không chụp session người dùng.

Player contract kiểm từ `player-main.js`: hiện còn require `dist/player-policy`
và `dist/storage`. Đây là dependency cần thay bằng policy/session contract khi CLI
Rust cutover, không phải lý do giữ cả TypeScript app hoặc xóa iframe renderer.
