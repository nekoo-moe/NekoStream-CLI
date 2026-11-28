# Thuật ngữ chung

| Trong code hiện tại | Ý nghĩa | Tên Rust đề xuất |
| --- | --- | --- |
| ProviderId | nguồn dữ liệu; bản Rust đầu chỉ activate AVS | ProviderId / ProviderAvailability |
| AnimeSearchResult | card tìm kiếm/home/genre | AnimeCard |
| AnimeDetail | chi tiết, metadata tùy chọn | AnimeDetail |
| Episode | id, animeId, number, dataHash, href | Episode |
| VideoServer | server label + embedUrl/params + source/type | VideoServer |
| StreamInfo | iframe hoặc direct/proxy payload | PlaybackSource |
| iframe HDX/DU | URL trang player phải chạy trong browser | PlaybackSource::Iframe |
| nekostream-media://proxy | custom protocol của CLI player | PlaybackSource::ProxiedMedia |
| launchPlayer | mở tiến trình playback riêng và chờ đóng | IframePlayerLauncher |
| desktop app | shell duyệt catalog bằng Vue, đã xóa | ngoài phạm vi, không thay thế |
| local website | web UI/API/watch party đã xóa | ngoài phạm vi, không thay thế |
| browser fallback | Chromium cho scraping/login, khác runtime xem phim | BrowserTransport |
| session | cookie/token/provider identity và expiry | AuthSession / SessionRevision |
| sharedHostThrottle | pacing per origin | OriginScheduler |
| manual domain override | lựa chọn người dùng luôn thắng probe | DomainOverride |
| reference | implementation TS để record/diff/rollback trong migration | ReferenceHarness |
| business fallback | lệnh/nghiệp vụ còn giao cho TS | FallbackMetrics |
| Rust player host | window/session/policy/media/lifecycle thay Electron | player::{window,context,policy,media,state} |
| CEF adapter | tích hợp browser/context/resource callbacks qua Rust bindings | player::cef::{network,frames,context} |
| DOM adapter | browser script tối thiểu cho iframe/video, không có Node hoặc quyền host tổng quát | embedded player assets |
| P0 feasibility | phát thật và network/codec/ABI trên hai OS trước khi chốt backend | Rust player acceptance gate |
