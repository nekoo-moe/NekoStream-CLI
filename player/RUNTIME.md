# Playback runtime

Electron hiện là runtime ngoài tiến trình, được cài bằng `nekostream runtime install` hoặc chọn qua `NEKOSTREAM_ELECTRON_PATH`. Archive CLI chứa binary Rust và assets player, không chứa Electron. Runtime được ghim version trong `src/playback.rs`; player không có auto-updater Electron.

Có thể thay Electron, nhưng phải port player. Code hiện tại dùng session/cookie import, chặn quảng cáo ở tầng request, policy cho request/response headers, custom protocol media streaming, script trong iframe con, IPC/window controls và đọc assets bằng Node. Đổi executable sang WebView khác sẽ không giữ các chức năng này.

## Lựa chọn

| Runtime | Phù hợp với dự án | Việc cần kiểm chứng |
| --- | --- | --- |
| Chrome/Chromium do Rust điều khiển qua CDP | Tận dụng adapter Chromium và adblock native hiện có; giữ cùng họ engine trên Linux/Windows, có thể bỏ dependency Electron riêng. | Port giao diện bỏ Node/Electron APIs, session handoff, media transport và lifecycle cửa sổ; kiểm tra iframe con, fullscreen và stream thật. |
| Wry hoặc Tauri | Rust điều khiển WebView hệ thống; Wry đủ cho một cửa sổ playback, Tauri bổ sung framework app. | Windows dùng WebView2/Chromium, Linux dùng WebKitGTK. Cần tích hợp network policy theo nền tảng và kiểm tra media/iframe trên cả hai engine. |
| CEF | Chromium nhúng với frame, request interception và custom scheme APIs. | Thêm bindings/build/package runtime Chromium; không mặc định giúp giảm dung lượng hoặc thời gian khởi động. |

[Tauri xác nhận WebView2 trên Windows và WebKitGTK trên Linux](https://v2.tauri.app/reference/webview-versions/). [Wry](https://docs.rs/wry/latest/wry/struct.WebViewBuilder.html) cung cấp initialization scripts, custom protocols, IPC, navigation và popup hooks; [WebView API](https://docs.rs/wry/latest/wry/struct.WebView.html) có cookie import. API portable này không có một hook tổng quát tương đương toàn bộ `session.webRequest` của Electron; network policy hiện tại cần thiết kế lại hoặc dùng API engine từng nền tảng.

Chrome hỗ trợ [network rules qua extension](https://developer.chrome.com/docs/extensions/reference/api/declarativeNetRequest) và [content scripts trong các frame phù hợp](https://developer.chrome.com/docs/extensions/develop/concepts/content-scripts). CDP đã có trong CLI nên có thể tiếp tục dùng adblock native thay vì bắt người dùng cài extension. [CEF](https://chromiumembedded.github.io/cef/general_usage) có network/request interception và custom scheme APIs nhưng vẫn là runtime Chromium nhiều tiến trình.

## Hướng triển khai

Ưu tiên thử backend **Chromium CDP do Rust điều khiển**, tận dụng phần browser hiện có và giữ Electron cho đến khi backend mới được kiểm chứng. Nếu mục tiêu chính là WebView hệ thống và cửa sổ native, thử Wry bằng một nhánh riêng; không coi kết quả WebView2 trên Windows là bằng chứng WebKitGTK trên Linux cũng phát được.

1. Tách contract stream/session và lifecycle player khỏi launcher Electron, giữ nguyên URL, headers và phạm vi host được phép nhận thông tin đăng nhập.
2. Port frontend bỏ `require('electron')`, Node filesystem và `<webview>`; giữ **iframe thật cho HDX/DU** cùng provider session. Không thay iframe bằng yêu cầu phải trích luồng trực tiếp.
3. Port media transport, chặn quảng cáo/popup, trạng thái loading/error và window controls. Không dựng lại desktop catalog hoặc website local.
4. Chạy kiểm thử trên Linux và Windows: HDX/DU iframe, Anime47 đã đăng nhập, HLS/MP4, audio, phụ đề, pause/seek/resume, fullscreen, đóng player và lưu history. Bao gồm stream thật ngoài fixture.
5. Đo thời gian mở đến frame video đầu tiên, cold/warm startup và memory trên cùng máy/nguồn; chỉ chuyển mặc định sau khi chức năng và kết quả đo đạt yêu cầu.

Chưa có benchmark giữa các runtime cho dự án này. Bỏ Electron không tự chứng minh playback nhanh hơn: Chrome, CEF và WebView2 vẫn chạy Chromium; thời gian mạng/provider và việc tái sử dụng tiến trình cũng ảnh hưởng kết quả.
