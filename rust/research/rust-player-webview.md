# Khả thi: bỏ Electron bằng player host Rust

Ngày kiểm tra: 2026-11-28. Đây là nghiên cứu thiết kế, chưa phải kết quả thử playback bằng WebView mới.

Cập nhật sau khi người dùng xác nhận được bổ sung Rust packages tự do: ưu tiên spike **CEF được bundle cùng ứng dụng qua crate `cef`**. Phần đánh giá Wry dưới đây được giữ làm bằng chứng lựa chọn; [đánh giá CEF và dependencies bổ sung](#cập-nhật-khuyến-nghị-cef-và-rust-packages) thay thế khuyến nghị Wry ban đầu.

Hướng nghiên cứu ban đầu là **Tao + Wry**, chạy WebView2 trên Windows và WebKitGTK trên Linux. Các phần Wry dưới đây mô tả đánh giá ứng viên này; target hiện hành là CEF ở phần cập nhật. Với cả hai hướng, Rust sở hữu cửa sổ, lifecycle, policy, session và media transport; browser engine vẫn native, JavaScript của provider/iframe vẫn chạy trong engine. Không gọi toàn bộ browser engine là Rust.

## So sánh và điểm chưa được chứng minh

| Hướng | Điểm phù hợp | Hạn chế liên quan trực tiếp |
| --- | --- | --- |
| Tao + Wry | Host Rust và WebView hệ thống; Wry có cookie APIs, initialization scripts trong subframe, IPC, popup/navigation hooks và custom protocol. | Hai engine cần hai adapter network. Portable Wry không thay thế toàn bộ Electron `session.webRequest`. |
| Rust điều khiển Chromium qua CDP | Tận dụng adapter scraper/adblock đang có và engine Chromium trên hai hệ điều hành. | Vẫn cần browser executable ngoài. Không phải hướng mặc định cho playback theo mục tiêu WebView hệ thống; chỉ là phương án thiết kế khác nếu người dùng đổi yêu cầu. |
| CEF | Chromium nhúng với frame APIs, interception, scheme handler và response filtering. | Phải đóng gói/duy trì runtime Chromium và bindings. Codec build là vấn đề riêng; không có bằng chứng giảm startup/memory. |

[Tauri xác nhận phân chia engine](https://v2.tauri.app/reference/webview-versions/). Các hook và giới hạn nền tảng được công bố trong [Wry builder](https://docs.rs/wry/latest/wry/struct.WebViewBuilder.html), [WebView APIs](https://docs.rs/wry/latest/wry/struct.WebView.html) và [CEF network layer](https://chromiumembedded.github.io/cef/general_usage#network-layer). Đây là năng lực API, không chứng minh HDX/DU hay Anime47 phát được trong host mới.

## Wry: network và iframe thật

Player Electron hiện sửa request headers, hủy quảng cáo, gỡ CSP/X-Frame-Options theo host allowlist, import cookies và chạy script trong iframe con khác origin. Cần chứng minh contract này trước khi port toàn bộ UI.

**Windows:** dùng native WebView2 adapter qua handle Wry, thiết lập interception trước navigation. [WebResourceRequested](https://learn.microsoft.com/en-us/microsoft-edge/webview2/how-to/webresourcerequested) cho phép sửa request hoặc trả response do host tạo; `WebResourceResponseReceived` phục vụ quan sát, không phải hook sửa response tại thời điểm browser chờ. Với iframe, dùng [filter có request source kinds](https://learn.microsoft.com/en-us/dotnet/api/microsoft.web.webview2.core.corewebview2.addwebresourcerequestedfilter), vì tài liệu đánh dấu overload hai tham số không hoạt động đúng cho iframe. Test phải xác nhận cả frame con, redirect và worker cần thiết, không chỉ document đầu tiên.

**Linux:** WebKit [send-request API 4.1](https://webkitgtk.org/reference/webkit2gtk-web-extension/2.42.4/signal.WebPage.send-request.html) cho phép sửa URI/request headers hoặc hủy resource trong WebProcess extension. [UserContentFilterStore](https://webkitgtk.org/reference/webkit2gtk/stable/class.UserContentFilterStore.html) cung cấp compiled content-blocking rules. Chúng có thể phục vụ adblock/request policy, nhưng chưa thay thế response-header interception.

**Blocker cần giải quyết:** [URIResponse:http-headers là read-only](https://webkitgtk.org/reference/webkit2gtk/2.37.1/property.URIResponse.http-headers.html). Không có bằng chứng từ các API trên rằng có thể sửa CSP/X-Frame-Options của response HTTPS trước khi WebKit áp dụng chúng. Không giả định sửa `SoupMessageHeaders` từ một response getter sẽ thay đổi policy engine. Spike phải chứng minh HDX/DU thật không cần thao tác đó, hoặc tìm được API/transport được hỗ trợ giữ đúng origin, Referer, cookie và nested iframe. Đổi toàn bộ remote page thành URL proxy rồi coi origin/session là tương đương không đạt yêu cầu.

Nếu blocker này còn tồn tại, ghi backend **blocked** và giữ thiết kế chưa chốt. Không âm thầm dùng Electron/Chrome, tắt bảo mật toàn engine, tạo MITM TLS hay tự viết C ABI chưa được hỗ trợ để tuyên bố đã hoàn thành.

## API/ABI của Linux extension

[Wry 0.58.2 manifest](https://github.com/tauri-apps/wry/blob/wry-v0.58.2/Cargo.toml) dùng `gtk 0.19`, `webkit2gtk 3`, `soup3 0.9`; Windows dùng `webview2-com 0.39`. Cần pin Tao tương thích GTK và xác nhận Cargo resolution trên cả hai OS. Số major crate Rust không phải số API của thư viện C.

API WebKitGTK **4.1** (GTK3/libsoup3, hướng Wry đang dùng) và [API **6.0** WebProcessExtension](https://webkitgtk.org/reference/webkitgtk-web-process-extension/stable/signal.WebPage.send-request.html) thuộc các namespace/ABI khác nhau. Không dùng tên, header hoặc symbol của 6.0 để giả định extension 4.1 hoạt động.

Crate [webkit2gtk-webextension 0.16.0](https://crates.io/crates/webkit2gtk-webextension) trỏ đến [repository đã archive](https://github.com/gtk-rs/webkit2gtk-webextension-rs); dependency metadata của phiên bản này dùng gtk/glib 0.16 và sys dùng soup3-sys 0.4. Không coi đây là binding tương thích sẵn với host Wry hiện tại. Spike phải xác minh cách build/load Rust `cdylib` riêng, đúng pkg-config library/symbol, callback lifetime, sandbox path và user-message handoff. Nếu thiếu binding phù hợp, ghi dependency gap; không giấu bằng bespoke FFI.

## Media transport và codec

Port proxy từ `player/player-proxy.cjs` sang Rust, giữ GET/HEAD, Range/If-Range, redirect allowlist, Referer/Origin, MIME, playlist/subtitle URI rewriting, cancellation và error behavior. Chỉ bỏ PNG prefix của Anime47 FE khi xác minh PNG/IEND và MPEG-TS packet alignment trên CDN cho phép; ảnh PNG bình thường và media khác phải giữ nguyên. Đây là xử lý transport, không thay iframe HDX/DU bằng direct-media extraction.

Wry custom-protocol responder nhận response có body `Cow<'static, [u8]>`/`Vec<u8>`, không phải một async stream generic. [Ví dụ streaming chính thức](https://github.com/tauri-apps/wry/blob/wry-v0.58.2/examples/streaming.rs) dùng bounded Range response và đọc body vào vector; nhánh không có Range đọc toàn bộ file. Vì thế không chuyển nguyên MP4 lớn hoặc response dài vô hạn vào `Vec`. Spike phải chứng minh bounded buffering/backpressure/cancellation và native stream adapter phù hợp từng nền tảng. Không gọi handler asynchronous là bằng chứng có streaming body.

[WebKitGTK dùng GStreamer cho video, MSE và các tính năng media](https://docs.webkit.org/Ports/WebKitGTK%20and%20WPE%20WebKit/Multimedia.html). Máy Linux cần engine và plugin/decoder thực tế phù hợp; Wry compile thành công không chứng minh H.264/AAC hoạt động. [Hls.isSupported](https://hlsjs.video-dev.org/api-docs/hls.js.hls.issupported) kiểm tra MSE và baseline codec; vẫn phải decode mẫu thật, có video lẫn audio. CEF mặc định không bật codec proprietary theo [hướng dẫn build của Google](https://support.google.com/webdesigner/answer/10043691), nên CEF cũng không bỏ được gate codec. Ghi lại version engine, GStreamer/plugins/decoder hoặc WebView2 Runtime và GPU cho mỗi kết quả.

## Wry: spike nếu thử ứng viên này

1. Tạo hidden player entry của chính binary Rust, dispatch **trước Tokio runtime**; child process chạy Tao/GTK event loop ở main thread. [Wry yêu cầu event loop và GTK integration](https://docs.rs/wry/latest/wry/); Linux Wayland dùng GTK path phù hợp thay vì suy từ ví dụ X11.
2. Truyền versioned stream/session qua private context file; import cookies và khôi phục localStorage/sessionStorage trước provider SPA. Test bearer chỉ đến đúng Anime47/API origin, không đến ad/stream host ngoài phạm vi.
3. Chứng minh request/response policy bằng fixture nhiều origin có redirect, popup, nested iframe, auth và content security headers; bật real backend interception trong test. Rust Anything ghi/diff/gate các pure policy/proxy units với fixture gốc, không thay recording để che khác biệt.
4. Trên **cả Linux và Windows**, phát AVS HDX và DU trong iframe thật; Anime47 FE (PNG-wrapped TS) và NF theo stream API thật. Chứng minh video dimensions/frame progress, audio, phụ đề, pause/seek/resume, fullscreen, đóng player và lưu history. Fixture phát được không thay thế các mẫu provider thật này.
5. Đo cold/warm time-to-first-frame và memory trên cùng workload; không tuyên bố tăng tốc chỉ vì bỏ Electron. Nếu network/codec/ABI gate chưa đạt, thiết kế còn mở và backend bị chặn; không chuyển mặc định hoặc xóa runtime cũ rồi báo playback đã pass.

Đây là các gate nếu triển khai Wry; chúng chưa pass và không thay thế target CEF bên dưới. Việc gỡ Electron diễn ra sau kết quả kiểm chứng cụ thể; app Rust không chứa local catalog website hay desktop catalog trở lại.

## Cập nhật khuyến nghị: CEF và Rust packages

**Ưu tiên CEF được bundle qua `cef` của `tauri-apps/cef-rs`.** Mục tiêu quan trọng là giữ engine Chromium, iframe và network control thống nhất giữa Linux/Windows, đồng thời bỏ Node/Electron và bước người dùng phải cài một runtime playback riêng. Wry vẫn hữu ích nếu sau này ưu tiên WebView hệ thống nhỏ hơn, nhưng hiện có dependency gap và response-policy blocker riêng trên Linux. Không cần viết browser wrapper hoặc protocol implementation từ đầu để tránh thêm crates.

[`cef-rs`](https://github.com/tauri-apps/cef-rs) là repository thực của bindings; [`cef`](https://docs.rs/cef/latest/cef/) là crate công khai, đang có phiên bản `158.0.0+158.0.6` tại thời điểm khảo sát. Đây là Rust application host bọc CEF/Chromium C++, không phải browser engine được viết lại bằng Rust. CEF upstream có API lâu năm; bindings vẫn cần pin version và kiểm thử của chính dự án, không suy từ tuổi của CEF thành mọi wrapper đều an toàn hoặc playback đã đạt.

### API phù hợp hơn với player

| Nhu cầu | API/thiết kế đề xuất |
| --- | --- |
| Chặn request, sửa auth/Referer theo allowlist | `ResourceRequestHandler::on_before_resource_load`; xử lý cả request không có browser/frame như worker. |
| Trả response có headers do host chọn, giữ request URL | `GetResourceHandler` trả `ResourceHandler`; đặt status/MIME/headers trong `GetResponseHeaders`. Chỉ intercept các host/resource thật sự cần policy. |
| Media theo chunk, Range và hủy | `ResourceHandler::Open/Read/Skip/Cancel`, bounded queue, continuation callback; không buffer toàn MP4. |
| PNG-wrapped TS và playlist | Rust transport/filter xử lý theo contract đã ghi; response-filter chỉ sửa body, không tự sửa MIME/header. |
| Script/session trong iframe | Frame API và render-context lifecycle; scope theo origin trước khi khôi phục storage hoặc expose IPC. |
| Cookie và provider profile | RequestContext riêng của CLI/player, CookieManager callbacks; không nhập profile cá nhân của Chrome. |
| UI cửa sổ | Bắt đầu với CEF Views theo ví dụ upstream; chỉ thêm Tao nếu yêu cầu windowing cụ thể cần nó. Không tự xây off-screen GPU compositing cho spike đầu. |

Chi tiết quan trọng: [`OnResourceResponse` và `GetResourceResponseFilter` cũng không cho sửa response headers](https://raw.githubusercontent.com/chromiumembedded/cef/master/include/cef_resource_request_handler.h). Vì thế không chuyển máy móc Electron `onHeadersReceived` sang callback này. [`ResourceHandler`](https://raw.githubusercontent.com/chromiumembedded/cef/master/include/cef_resource_handler.h) mới là điểm trả response thay thế với header/body do host kiểm soát, kể cả request URL HTTP(S) gốc; đây là API được hỗ trợ để thử origin-preserving transport thay cho đổi iframe URL sang một origin proxy.

Transport thay thế phải chứng minh cookie, referrer, redirect và initiator vẫn đúng. [`urlrequest_create`](https://docs.rs/cef/latest/cef/fn.urlrequest_create.html) nhận RequestContext; [`Frame::CreateURLRequest`](https://raw.githubusercontent.com/chromiumembedded/cef/master/include/cef_frame.h) giữ association với frame. Request nội bộ này cũng có thể bị interception, nên cần identity/cờ nội bộ đáng tin cậy để tránh vòng lặp, không dùng một HTTP header do remote page có thể tự giả làm quyền bỏ policy. [CEF URLRequest](https://raw.githubusercontent.com/chromiumembedded/cef/master/include/cef_urlrequest.h) có ràng buộc truy cập trên thread đã tạo nó. Nếu dùng `reqwest` sẵn có thay CEF networking cho media, phải nối cookie/headers cần thiết một cách có chủ đích; không giả định hai cookie store tự đồng bộ.

### Dùng wrappers, giữ đúng callback lifetime

Dùng public `cef` wrappers và `wrap_*` macros trước, không thao tác `cef-dll-sys` trực tiếp khi bindings đã cung cấp API. [Ví dụ `cefsimple`](https://github.com/tauri-apps/cef-rs/blob/dev/examples/cefsimple/src/shared/simple_app.rs) thể hiện cách tạo App, browser/window delegates bằng macros. Tách pure policy/proxy/session logic khỏi host adapter để Rust Anything gate độc lập với GUI.

Wrappers dùng reference counting và che phần lớn FFI, nhưng ứng dụng vẫn phải tôn trọng CEF UI/IO/render thread, frame validity và shutdown order. Clone callback trước khi async task giữ nó; không đưa reference mượn từ callback vào future sống lâu hơn callback. Thực hiện continuation đúng một lần, giải phóng request khi cancel/đóng cửa sổ và đưa thao tác CEF trở lại đúng task runner. API có `Send/Sync` không thay thế quy tắc thread của browser engine. Không biến `unsafe` hoặc callback thủ công thành mục tiêu; thiếu wrapper thực sự phải được ghi nhận và đánh giá riêng.

### Packaging và codec là gate đầu tiên

[`cef-rs` cung cấp `bundle-cef-app`](https://raw.githubusercontent.com/tauri-apps/cef-rs/master/README.md), build/download CEF theo version và các helper cho Linux/Windows; Windows sandbox có bootstrap/cdylib layout riêng. Release cần chứa binary/player cùng CEF libraries, resources, locales, subprocess/sandbox files và license notices mà tool bundle yêu cầu. Người dùng tải một native archive, cài/cập nhật toàn bộ bundle qua updater, không chạy `runtime install electron` hay npm. CI phải thử bundle trên máy sạch, không dựa vào `CEF_PATH`, `LD_LIBRARY_PATH` hay CEF đã cài ở máy dev.

Chi phí thực là download/build cache và archive lớn hơn Wry; đổi lại engine version và tính năng nhất quán hơn giữa hai OS. Pin bindings + CEF binary ABI cùng nhau, dùng bundle tooling thay vì tự chọn một vài DLL. Đo kích thước thực để xác định updater download/extraction limits và retention; vẫn giữ giới hạn hữu hạn, không bỏ kiểm tra SHA-256 hoặc sandbox để làm build chạy.

**CEF mặc định không chứng minh H.264/AAC sẵn sàng.** [Hướng dẫn Google về build CEF](https://support.google.com/webdesigner/answer/10043691) nêu default build không bật proprietary codecs và chỉ ra cấu hình build codec; đó là khác biệt kỹ thuật cần giải quyết trước khi chọn binary artifact phát hành. Chốt một nguồn/build CEF có decoder cần thiết và cấu hình phân phối phù hợp, rồi decode H.264/AAC + HLS bằng artifact chính xác sẽ ship trên cả OS. Không lấy Chrome/Electron trên máy để chứng minh CEF. Nếu không có artifact phù hợp, **gate codec bị chặn**, không âm thầm fallback browser khác. CEF loại bỏ dependency Electron/Node nhưng vẫn cần browser engine native và system libraries của Linux/Windows.

### Rust packages nên dùng

| Package | Quyết định và phạm vi |
| --- | --- |
| [`cef`](https://docs.rs/cef/latest/cef/) | Backend spike ưu tiên, dùng wrappers/bundle tooling; pin theo CEF ABI. |
| [`adblock`](https://docs.rs/adblock/latest/adblock/) | Ưu tiên engine network/cosmetic filtering của Brave thay bộ match/filter parser tự viết. Giữ provider probe/challenge exceptions rõ ràng và test anti-adblock; filter engine không tự hook vào browser hoặc bảo đảm provider chơi được. |
| [`m3u8-rs`](https://docs.rs/m3u8-rs/latest/m3u8_rs/) | Lựa chọn đầu cho parsing/writing master/media playlists thay regex parser mới. Gate URI rewriting cho key/map/variant/audio/subtitle, byte-range, unknown tags và query signatures; không giả định serialize roundtrip giữ mọi extension. |
| [`hls_m3u8`](https://docs.rs/hls_m3u8/latest/hls_m3u8/) | Ứng viên thay thế có model/parser/generator typed; không cài cả hai mặc định. So bằng fixture provider trước khi đổi parser đã chọn. |
| [`interprocess`](https://docs.rs/interprocess/latest/interprocess/) | Dùng nếu CLI↔player cần kênh điều khiển hai chiều, Unix socket/Windows named pipe và Tokio support. Không dựng TCP local API chỉ để báo pause/progress; CEF đã có IPC browser↔renderer riêng. Private context file hiện tại đủ cho handoff một lần. |
| [`tracing`](https://docs.rs/tracing/latest/tracing/) | Thêm spans cho launch, resolve, manifest, first frame, decoder/error và cancel; log ra stderr/file opt-in, không để token/cookie/signed URL vào log. |
| [`self-replace`](https://docs.rs/self-replace/latest/self_replace/) | Hữu ích nếu phải thay một executable đang chạy, nhất là Windows. Không giải quyết atomic update binary + toàn bộ CEF libraries/resources; giữ versioned release directories và switch launcher cho bundle hiện tại. Không dùng chỉ để giảm vài dòng code. |

### Thứ tự triển khai được đề xuất lại

1. **CEF bundle/codec spike:** dùng ví dụ Rust upstream để mở native window và decode test video/audio bằng chính artifact Linux/Windows đã bundle. Main process xử lý CEF subprocess entry trước Tokio; helper không rơi vào menu CLI hoặc update checker. Xác minh sandbox, DLL/library discovery và close/restart ở máy sạch.
2. **Network/frame spike:** allowlisted original-URL ResourceHandler trả headers có kiểm soát; nested iframe fixture nhiều origin, cookies/storage trước SPA, popups, redirect và cancel. Chứng minh không có vòng lặp internal URLRequest hoặc leak credentials.
3. **Rust Anything migration:** record/diff/gate lần lượt policy, context validation, playlist/proxy, PNG-TS normalization; tận dụng crates nêu trên. Giữ dữ liệu ghi gốc và benchmark bằng workload tương đương, không dùng test GUI thay thế gate pure units.
4. **Playback acceptance:** AVS HDX/DU iframe thật và Anime47 FE/NF thật trên cả Linux/Windows, audio/subtitle/seek/resume/fullscreen/history; các điều kiện playback trong phần spike Wry phía trên tiếp tục áp dụng cho CEF.
5. **Cutover:** chỉ khi đạt acceptance mới bỏ Electron launcher/installer/dependency; updater chuyển cả bundle CEF theo một version. Wry giữ là nghiên cứu dự phòng, không phát sinh một fallback ẩn. UI playback không khôi phục desktop catalog hay website local.

Kết luận cập nhật: **CEF là target ưu tiên với yêu cầu hiện tại**, do network/resource/frame APIs và Chromium đồng nhất sát contract playback hơn Wry/WebKitGTK. Chấp nhận thêm crates và đóng gói engine là lựa chọn phù hợp hơn tự bù API thiếu bằng wrapper C hoặc proxy đổi origin. Kết luận này chọn hướng spike, chưa tuyên bố backend đã phát thành công hay nhanh hơn Electron.
