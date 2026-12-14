# Quyết định migration CLI

Ngày 2026-11-27. Phân biệt yêu cầu người dùng với lựa chọn kỹ thuật đề xuất;
người dùng sau đó đã yêu cầu triển khai toàn bộ plan và gọi đội agent làm song song.

## ADR-001: CLI Rust, AnimeVietsub trước
Status: yêu cầu người dùng.
Context: CLI, desktop shell và website đang dùng chung provider TypeScript.
Decision: lập kế hoạch chuyển toàn bộ nghiệp vụ CLI sang Rust; AnimeVietsub là
provider hoạt động của bản Rust đầu, Anime47/AnimeHay hoãn.
Consequences: không lấy port ba provider làm prerequisite; giữ dữ liệu hai provider
hoãn, trả lỗi rõ nếu gọi chúng từ CLI Rust, không fallback Node ngầm.

## ADR-002: Xóa app desktop và local website ngay
Status: yêu cầu người dùng, cleanup đã thực hiện.
Decision: xóa shell Electron desktop, Vue/web server/watch party và build/release
riêng của chúng. CLI video player là runtime playback riêng được giữ.
Consequences: Rust CLI mở terminal; không còn endpoint web hoặc menu mở desktop.

## ADR-003: Giữ iframe HDX/DU
Status: yêu cầu bổ sung trực tiếp của người dùng.
Context: HDX/DU extractor trả iframe; renderer/preload xử lý môi trường browser.
Decision: giữ nguyên iframe cho cả hai server và giữ player runtime tương ứng.
Consequences: hủy đề xuất chuyển HDX/DU sang direct stream/mpv; Rust CLI vẫn có
runtime Electron ngoài tiến trình. Không tuyên bố single self-contained binary.

## ADR-004: Contract-first, Rust Anything theo unit
Status: triển khai theo yêu cầu tiếp tục toàn bộ plan (2026-11-27).
Decision: characterize HTML/DTO/effects và process outputs, bridge pure boundaries,
diff/bench/gate, wire dần front door. Reuse ranking crate/corpus đã có.
Consequences: chưa port unit mới trong lượt lập kế hoạch; không gọi một port done
khi chỉ cargo test hoặc compile thành công. Không sửa recordings để ép match.

## ADR-005: Tối ưu transport và browser, đo end-to-end
Status: triển khai theo yêu cầu tiếp tục toàn bộ plan (2026-11-27).
Decision: reuse clients/browser, bounded scheduling/cache/singleflight, giữ pacing
350ms/host lúc so sánh, bỏ waits cố định chỉ khi điều kiện ready đủ chứng minh.
Consequences: không hứa speedup từ đổi ngôn ngữ; đặt baseline network/playback W0.

## ADR-006: Storage compatible, player có contract độc lập
Status: triển khai theo yêu cầu tiếp tục toàn bộ plan (2026-11-27).
Decision: Rust giữ JSON/GCM/CBC legacy/key derivation, phiên và dữ liệu cũ. Khi cutover
loại require dist/storage và dist/player-policy của player bằng snapshot/policy DTO
có version, vẫn giữ iframe rendering và isolation.
Consequences: phải test TS↔Rust với synthetic vectors; player không kéo cả TS CLI
vào artifact cuối. Không thay hệ khóa hoặc xóa session hai provider hoãn.

## ADR-007: Distribution và phạm vi pure Rust
Status: lựa chọn triển khai trong phạm vi đã được yêu cầu.
Decision: Linux x64 trước, Windows x64 tiếp; giữ external iframe runtime. Pin
MSRV/crates sau W0; macOS/ARM ngoài matrix đầu. Lift chỉ áp dụng phạm vi business
CLI+AVS đã được chứng minh, không khai cả repo/player JS đã chuyển Rust.
Consequences: browser/runtime/assets là yêu cầu cài đặt được công bố; release
smoke ngoài checkout và không cần Node CLI/npm runtime cho terminal nghiệp vụ.


## ADR-008: Native Rust CLI và phiên bản npm riêng
Status: triển khai sau yêu cầu tách hai phiên bản (2026-11-28).
Decision: `main` cung cấp Rust CLI được build bằng Cargo; npm CLI và nghiệp vụ
TypeScript nằm trên `npm-version`. Node/npm trong `main` chỉ hỗ trợ kiểm tra và
đóng gói player assets. Native archive chứa Rust binary cùng assets iframe.
Consequences: Chromium/Electron vẫn external runtimes có chủ ý; Rust Anything
reference/gate materials giữ lịch sử migration mà không tạo CLI Node fallback.

## ADR-009: Input tự chứa cho app lift
Status: implemented (2026-11-27).
Context: Rust Anything app_lift chỉ copy app và các wired crates; path includes tới các harness khác không được copy, dù app local build pass.
Decision: exact source snapshots của gated parser/ranking/codec nằm tại app/src/compat, script sync/check ngăn drift. Giữ nguyên harness/corpus của port cũ, không đổi recorded outputs. Test fixtures app cũng tự chứa.
Consequences: không có NAPI hoặc JS bridge trong production business app; cần sync sau khi thay unit và chạy lại gate/app tests. Player remains external.

## ADR-010: Bỏ Electron, giữ iframe
Status: yêu cầu trực tiếp của người dùng (2026-11-28); supersedes phần giữ Electron
của ADR-003/007/008, không thay đổi contract iframe.
Context: người dùng không muốn cài thêm Electron runtime và yêu cầu đưa toàn bộ
stream host sang Rust; cả AnimeVietsub và Anime47 phải phát phim tốt.
Decision: chuyển window/session/network/media/adblock/lifecycle sang Rust; release
cuối không cài/chạy/fallback Electron hoặc Node. HDX/DU giữ iframe thật, parent
bootstrap và nested cross-origin frames. Không ép direct extraction/mpv.
Consequences: build thành công chưa đủ; bắt buộc live decode/audio/seek/subtitle
acceptance trên Linux và Windows. Cửa sổ playback không trở thành desktop catalog
hoặc local website. Application host Rust vẫn dùng engine web để chạy iframe.

## ADR-011: Rust CEF host phải qua feasibility gate
Status: lựa chọn kỹ thuật trong kế hoạch (2026-11-28); chưa xác nhận runtime pass.
Context: người dùng cho phép thêm Rust crates phù hợp, không giới hạn số package.
Wry còn gap response handling/bindings trên Linux. CEF Rust bindings có resource
handler cho original-URL responses và incremental reads, gần contract Electron hơn;
engine CEF/Chromium native vẫn không phải Rust.
Decision: ưu tiên crate `cef` + matching codec-enabled CEF bundle, Rust host dùng
CEF Views và helper tại root package. Không yêu cầu user cài Electron/Node/CEF thủ
công sau installer. Tách native engine khỏi CLI commands; engine loop ở main thread.
Dùng thêm adblock/HLS/IPC/streaming/diagnostics crates phù hợp. P0 chứng minh codec,
origin/headers/session/streaming và playback HDX/DU + NF/FE trên hai OS, rồi mới
freeze backend và port từng unit bằng Rust Anything.
Consequences: không giả định CEF OnResourceResponse sửa được headers (read-only);
phải kiểm ResourceHandler và async transport. Thiếu codec-enabled bundle hoặc
iframe compatibility thì blocked, không publish/dùng Electron ngầm. DOM/HLS assets
và bundled C++ engine được khai rõ. Root Cargo project và nhánh npm-version giữ nguyên.
Chi tiết, nguồn và matrix: [PLAYER_MIGRATION_PLAN](PLAYER_MIGRATION_PLAN.md).

## ADR-012 · Giao diện desktop Rust riêng

Ngày 14/12/2026. Yêu cầu mới thay phần giới hạn phạm vi desktop của ADR-002.
Dùng `desktop/` làm package Cargo riêng, tái sử dụng thư viện Rust ở root,
SQLite và tiến trình player CEF. CLI vẫn là đích mặc định. Không khôi phục
Electron, ứng dụng web cục bộ hoặc thiết kế desktop cũ. Ứng dụng mới dùng
logo NekoStream trong assets, màu và chuyển động lấy cảm hứng từ osu!lazer,
bố cục Khám phá dựa trên hai ảnh Roblox. Bản thử nghiệm có artifact riêng.
Xem [hướng dẫn desktop](desktop/README.md).
