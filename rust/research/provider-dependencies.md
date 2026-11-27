> **Đã thay thế (2026-11-27):** tài liệu lịch sử trước khi chốt CLI-only, hoãn Anime47/AnimeHay và giữ iframe HDX/DU. Dùng [kế hoạch CLI mới](../CLI_MIGRATION_PLAN.md). Các chỉ dẫn giữ desktop/web hoặc port ba provider bên dưới không còn áp dụng.

# Nguồn kỹ thuật cho migration provider

Ngày kiểm tra: 2026-11-27. Đây là danh sách ứng viên và giới hạn tương thích;
chưa phải quyết định đã được duyệt hoặc bằng chứng tương đương với implementation hiện tại.

| Ranh giới | Nguồn chính thức đã đọc | Hướng đề xuất / việc còn phải chứng minh |
| --- | --- | --- |
| Node ↔ Rust | [napi-rs async fn](https://napi.rs/docs/concepts/async-fn) | Giữ API Promise; async/tokio_rt cung cấp runtime Tokio. Tách parsing CPU khỏi event loop; không dùng async `&mut self` trên object JS dùng chung. Spike bridge trước khi đưa HTTP stateful vào port. |
| HTML/CSS | [scraper](https://docs.rs/scraper/latest/scraper/) | Có parse HTML và CSS selector trên html5ever/selectors. Chỉ là ứng viên thay Cheerio: phải diff selector thực tế, text/entity, HTML lỗi và thứ tự DOM. |
| HTTP | [reqwest](https://docs.rs/reqwest/latest/reqwest/) | Async client dùng Tokio; có redirect, cookies, proxy, TLS. Dùng client tái sử dụng; cấu hình và trace phải giữ đúng hành vi hiện tại. Không suy ra tương đương TLS/browser từ hỗ trợ HTTP. |
| Browser hiện tại | [Playwright Page](https://playwright.dev/docs/api/class-page) | Driver có Page, events, navigation và evaluate. Giữ trong host adapter khi chuyển nghiệp vụ sang Rust; không đưa Page/Context qua FFI. |
| Browser Rust ứng viên | [chromiumoxide](https://docs.rs/chromiumoxide/latest/chromiumoxide/) | Điều khiển Chromium qua CDP. Chưa chứng minh tương đương Playwright/Ghostery của repo; cần spike riêng nếu muốn bỏ driver Node. |
| Regex đặc biệt | [fancy-regex](https://docs.rs/fancy-regex/latest/fancy_regex/) | Có lookaround/backreference; vẫn cần đối chiếu ngữ nghĩa JavaScript và giới hạn chi phí backtracking. Không thay mọi regex một cách máy móc. |
| HLS | [m3u8-rs](https://docs.rs/m3u8-rs/latest/m3u8_rs/) | Parser playlist ứng viên; implementation hiện tại có semantics riêng nên phải thử bằng corpus trước khi chọn. |
| Electron packaging | [Electron ASAR](https://www.electronjs.org/docs/latest/tutorial/asar-archives) | Native loading dùng process.dlopen có yêu cầu đường dẫn thật/extra unpacking. Cần kiểm chứng .node trong artifact cài đặt và portable, cùng app.asar.unpacked nếu dùng. |

Nguồn nội bộ: `provider-migration-analysis.json`, `../PORT_MAP.md`,
`../../electron-builder.json`, `../../tsconfig.json`, các file nguồn được liệt kê trong kế hoạch.
Các version Cargo/MSRV sẽ được pin và kiểm tra trên target tại P0; không dùng `latest` làm chính sách release.
