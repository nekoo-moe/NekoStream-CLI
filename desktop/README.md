# NekoStream Desktop

[Cài đặt](#cài-đặt) · [Tìm và phát phim](#tìm-và-phát-phim) · [Theo dõi và lịch sử](#theo-dõi-và-lịch-sử) · [Tài khoản và cài đặt](#tài-khoản-và-cài-đặt)

## Cài đặt

Tải **NekoStream Desktop** từ [GitHub Releases](https://github.com/nekoo-moe/NekoStream-CLI/releases?q=desktop-v). Chọn bản có tag `desktop-v` phù hợp hệ điều hành x64.

- **Windows** · Chạy `nekostream-desktop-win32-x64-setup.exe`. Bộ cài đặt ứng dụng và player CEF cho tài khoản hiện tại, tạo lối tắt Start Menu và tùy chọn biểu tượng Desktop. Để gỡ, vào **Settings → Apps → Installed apps**.
- **Linux** · Trong thư mục tải xuống, chạy `sh nekostream-desktop-linux-x64-setup.run`. Mở **NekoStream Desktop** trong menu ứng dụng. Để gỡ, chạy lại lệnh với `--uninstall`. Bộ cài sử dụng `~/.local/share/nekostream-desktop`, không cần sudo.
- **Bản di động** · Giải nén toàn bộ ZIP hoặc tar.gz và giữ `player/` cạnh ứng dụng. Đóng bản di động trước khi chuyển sang bộ cài. Hai bản dùng chung dữ liệu mặc định.

![Khám phá trên Desktop 0.4.0 khi rê chuột lên thẻ phim](../website/public/desktop/explore.webp)

### Bảo trì tự động từ 0.3.0

Trong **Cài đặt → Hệ thống**, có thể tắt riêng từng tính năng.

- **Tự kiểm tra cập nhật** khi mở ứng dụng và mỗi 6 giờ khi đang chạy. Khi có bản mới, chọn **Xem cập nhật** hoặc **Để sau** để ẩn thông báo đó trong phiên hiện tại. Ứng dụng chỉ tải và cài sau khi xác nhận. Nếu mất mạng, ứng dụng thử lại sau 30 phút.
- **Tự dọn dữ liệu tạm** tối đa một lần mỗi 24 giờ sau lần thành công. Dọn hồ sơ trình duyệt tạm đã bỏ lại và cache có thể tạo lại khi dữ liệu vượt 120 MB. Nếu player đang dùng dữ liệu, ứng dụng sẽ thử lại sau. Giữ bản sao lưu cập nhật gần nhất, bỏ qua thư mục lạ, tài khoản, cookie, cài đặt và lịch sử.
- Các tác vụ chạy trong ứng dụng. Khi đóng ứng dụng, chúng dừng cho đến lần mở tiếp theo. Gỡ cài đặt giữ lại dữ liệu dùng chung với CLI.

![Cài đặt hệ thống, cập nhật Desktop và dọn bộ nhớ đệm](../website/public/desktop/system.webp)

## Tìm và phát phim

Lần đầu mở ứng dụng, trang **Khám phá** sử dụng nguồn mặc định của CLI. Dùng **Ctrl+K** để tìm theo tên hoặc nhập `#ID` để mở phim theo mã của nguồn đang chọn. Bấm **Enter** để gửi, **Esc** để quay lại. Trong chi tiết phim, gõ `#ID` vào ô lọc tập để chọn đúng tập đặc biệt. Chọn máy chủ rồi bấm **Phát**.

![Chọn tập và máy chủ trong bảng thông tin phim](../website/public/desktop/detail.webp)

- Khám phá lấy phim thịnh hành và phim mới theo tỷ lệ 2:1. Khi có lịch sử, app lọc phim đã xem khỏi đề xuất và đưa tập gần nhất của từng phim vào Xem tiếp. Chưa lưu vị trí theo giây.
- Thẻ phim dùng poster dọc 5:7, tự điều chỉnh số cột theo chiều rộng cửa sổ. Nếu ảnh khác tỷ lệ, ứng dụng cắt đều quanh tâm để lấp đầy khung. Rê chuột lên thẻ để đọc tên đầy đủ.
- Dữ liệu nằm trong `~/.nekostream-cli/nekostream.db` hoặc thư mục do `NEKOSTREAM_DATA_DIR` chỉ định.
- Desktop nhúng video bằng helper CEF đi kèm. Helper chạy ở tiến trình riêng để giữ sandbox. Giữ thư mục `player/` cạnh executable. Khi chạy từ mã nguồn có thể đặt `NEKOSTREAM_PLAYER_DIR` tới thư mục player được build cùng mã nguồn Desktop. Helper cũ thiếu hỗ trợ nhúng sẽ không phát được. Windows tự tìm bản cài ở `%LOCALAPPDATA%\Programs\NekoStream\releases\v<phiên bản>\player` nếu chưa có cấu hình hoặc player đi kèm.
- Không có CEF vẫn dùng được danh mục và lịch sử. Nút Phát sẽ hiển thị hướng dẫn khi thiếu player. Nếu nguồn yêu cầu xác thực, mở Tài khoản để đăng nhập.

## Theo dõi và lịch sử

Rê chuột hoặc dùng bàn phím để chọn thẻ phim. Nền đầu trang sẽ đổi theo poster đã tải. Bấm thẻ để xem mô tả dưới tên phim. Chọn **Đọc tiếp** nếu mô tả dài. Bấm vùng tối bên ngoài, dấu **×** hoặc **Esc** để quay lại. Khi đang xem, chọn **Quay lại** để về thông tin phim.

Mở chi tiết phim để **Theo dõi**, **Bỏ theo dõi** hoặc chuyển danh sách. Menu **•••** cho phép kiểm tra và xem trước thay đổi. Chọn **Áp dụng** nếu muốn ghi thay đổi lên tài khoản. Khi không tải được danh sách tập, bạn vẫn xem được thông tin và thao tác theo dõi.

| Nguồn | Danh sách trong Thư viện | Khi bấm Theo dõi |
| --- | --- | --- |
| AnimeVietsub | Đang theo dõi, lịch sử tài khoản, thông báo | Thêm vào tủ phim |
| Anime47 | Yêu thích, đang xem, hoàn thành, tạm ngưng, bỏ dở, dự định xem, lịch sử tài khoản, thông báo | Thêm vào Đang xem |
| AnimeHay | Đang theo dõi, lịch sử tài khoản, đang xem, thông báo | Thêm vào Đang theo dõi |
| AnimeTVN | Tủ phim, lịch sử trình duyệt, đang xem, đã xem, chưa xem, thông báo | Thêm vào Chưa xem |

- **Thư viện** đọc danh sách từ nguồn. Chọn trang hoặc bật **Tất cả trang** để tải theo giới hạn của CLI. Những lệnh trỏ đến cùng một danh sách được gộp lại. Lịch sử trình duyệt AnimeTVN dùng được cả khi chưa đăng nhập.
- **Lịch sử** mở lịch sử của nguồn hiện tại trước. Chọn **Trên máy** để xem tối đa 100 phim gần nhất trên máy và lọc theo nguồn. Khi chưa đăng nhập, danh sách đầu tiên trống hoặc tải lỗi, Lịch sử và Thư viện hiển thị riêng mục **Đã xem trên máy** nếu có dữ liệu. Thông báo chỉ hiển thị dữ liệu từ nguồn.
- **Xem tiếp** ưu tiên trang lịch sử đầu tiên của nguồn, sau đó bổ sung phim chưa trùng từ lịch sử máy của cùng nguồn. Nếu nguồn không cung cấp mã tập hoặc tập không còn, hãy chọn tập trong chi tiết phim.
- **Xóa toàn bộ** trong Lịch sử cần xác nhận và áp dụng cho tất cả nguồn trên máy, kể cả khi đang lọc. Dữ liệu tài khoản và lịch sử trình duyệt vẫn được giữ lại.

## Duyệt phim và xuất dữ liệu

**Duyệt phim** có thể loại, lịch chiếu, danh mục và trang nguồn. Chọn **Sắp chiếu** ở các nguồn hỗ trợ. Anime47 chỉ cung cấp lịch chiếu trong thông tin từng phim. Mục **Xuất dữ liệu** lưu JSON hoặc JSONL trong `exports/` thuộc thư mục dữ liệu. Chọn trang bắt đầu, số trang (1–1000) và số yêu cầu đồng thời (1–4). Có thể dừng và tiếp tục từ trang còn thiếu.

Trong chi tiết phim, mở **Thông tin bổ sung** để xem dữ liệu của nguồn hoặc tra cứu qua AniList và Jikan. Sau khi chọn máy chủ, bấm **Xem chất lượng** để kiểm tra loại luồng, số phụ đề và lựa chọn chất lượng khả dụng. Trình phát nhúng quản lý độ phân giải riêng. Với HLS, dùng player được build cùng mã nguồn để áp dụng lựa chọn chất lượng.

## Tài khoản và cài đặt

Trong **Tài khoản**, chọn AnimeVietsub, Anime47, AnimeHay hoặc AnimeTVN để xem hồ sơ của nguồn đó. Tên, ảnh đại diện, ID, ngày tham gia, cấp độ và hạng thành viên hiển thị tùy dữ liệu từng nguồn cung cấp. Đăng nhập qua trình duyệt cần Chrome hoặc Chromium.

- Mở lại **Tài khoản** để kiểm tra thay đổi phiên từ CLI. Chọn **Làm mới** để tải lại hồ sơ từ nguồn. Khi mất mạng, ứng dụng giữ thông tin gần nhất và đánh dấu dữ liệu đã lưu.
- Khi phiên hết hạn, ứng dụng ẩn hồ sơ. Bạn có thể thử lại, đăng nhập lại hoặc xóa phiên. Đăng xuất hoặc xóa phiên đã xác nhận sẽ áp dụng cho cả desktop và CLI trên máy này, chỉ với nguồn đang chọn.
- Đổi nguồn trên thanh trên cùng hoặc trong **Tài khoản** chỉ thay đổi nguồn đang xem. Để chọn nguồn cho lần mở tiếp theo, vào **Cài đặt → Nguồn mặc định**.
- AnimeHay và AnimeTVN hỗ trợ **Đăng nhập bằng tệp mật khẩu** như CLI. Dùng tệp UTF-8 riêng tư chỉ chứa mật khẩu, tối đa 16 KiB. Ứng dụng lưu phiên sau khi đăng nhập thành công.

### Cài đặt dùng chung với CLI

| Vị trí trên desktop | Tác dụng |
| --- | --- |
| Chung → Khởi động | Chọn nguồn mặc định (`defaultProvider`). Trang mở đầu chỉ áp dụng cho desktop. |
| Chung → Phát phim | Chất lượng (`defaultQuality`), tự phát tập tiếp theo (`autoPlayNext`), Discord (`discordRpcEnabled`) và chẩn đoán CEF (`debugMode`). |
| Nguồn phim | Kiểm tra lại tên miền đang dùng. Chỉnh và lưu `providerDomains` riêng từng nguồn. Xóa nội dung ô và bấm **Lưu** để trở về tự động. |
| Hệ thống | Chẩn đoán trình phát và trình duyệt, quét dung lượng, dọn dữ liệu tạm, kiểm tra và cài bản mới của CLI. Chẩn đoán bao gồm kiểm tra gói CEF đi kèm tương ứng với `runtime status` và `runtime install`. Cập nhật CLI giữ nguyên phiên bản desktop. |
| Đặt lại cài đặt | Sau khi xác nhận, khôi phục mặc định của CLI và desktop. Tài khoản và lịch sử được giữ lại. |

![Chọn chất lượng và tự phát trong Cài đặt chung](../website/public/desktop/settings.webp)

Từ 0.4.0, video mở trong cửa sổ Desktop. **F11** bật hoặc tắt toàn màn hình. **Esc** thoát toàn màn hình trước. Bấm **Quay lại** hoặc **Esc** ở chế độ cửa sổ để về trang phim, lưu lịch sử và dừng tự phát. Khi video trực tiếp báo đã hết, ứng dụng có thể phát tiếp theo cài đặt. Trình phát iframe có thể không báo hết tập. Trên Linux cần X11 hoặc XWayland. Với Discord bật, ứng dụng chia sẻ hoạt động và tên phim, tập, nguồn khi xem. Tùy chọn giảm chuyển động và họa tiết chỉ áp dụng cho desktop.

## Tính năng từ mã nguồn Desktop 0.2.0

- **Chi tiết phim** ưu tiên mô tả tiếng Việt. Mở **Thông tin bổ sung** để xem lịch phát, tập hiện có, ngôn ngữ phụ đề, phân loại tuổi, phim liên quan và thông tin sản xuất khi nguồn cung cấp. Lọc bằng `=12` để chọn chính xác tập 12 hoặc `#ID` cho tập đặc biệt.
- **Anime47** hiển thị tất cả danh sách đã lưu. Khi một phim thuộc nhiều danh sách, xem trước và nhấn **Áp dụng** để chuyển về một danh sách hay bỏ theo dõi toàn bộ.
- **Chung → Phát phim** cho nhập chất lượng ưu tiên như `1440p`. Player chỉ chọn được chất lượng mà nguồn hỗ trợ.
- **Nguồn phim → Tên miền cho phiên này** ưu tiên địa chỉ tạm thời cho nguồn đang chọn đến khi mở lại Desktop. Phiên đăng nhập có thể được gửi tới địa chỉ này. Chỉ dùng tên miền tin cậy.
- **Nâng cao → Truy vấn JSON** chạy truy vấn theo nguồn đang chọn. Dùng **Tập phim** để lấy ID hoặc đường dẫn tập, **Máy chủ** để tìm tên hoặc số thứ tự từ 1, rồi **Nguồn phát** để xem kết quả resolve. Chọn **Xuất tệp JSON** để lưu dưới `exports/`. Kết quả rút gọn URL và lọc thông tin phiên nhưng có thể chứa dữ liệu cá nhân.
- **Nâng cao → Thư mục** lưu đường dẫn tuyệt đối cho dữ liệu và player vào cấu hình riêng tại cơ sở dữ liệu mặc định. Mở lại ứng dụng để áp dụng. Thư mục dữ liệu cần có sẵn và cho phép ghi. Không tự sao chép lịch sử hay tài khoản. Để trống để quay về mặc định. Biến môi trường có quyền ưu tiên.
- **Hệ thống → Desktop** tự kiểm tra GitHub khi mở nếu được bật. Bản Desktop dùng tag `desktop-vX.Y.Z`, gồm cả Preview. Chỉ tải gói sau khi bạn xác nhận. Ứng dụng kiểm tra SHA-256, phiên bản và CEF trước khi thay thế gói và mở lại. Giữ gói giải nén trong thư mục riêng có quyền ghi. Nếu cần khôi phục, đóng Desktop rồi chép lại các thành phần từ thư mục `.desktop-backup-*` của lần cài tương ứng. Nút cập nhật CLI hoạt động độc lập.

## Phát hành tự động

Tăng `package.version` trong `desktop/Cargo.toml` theo dạng `X.Y.Z`, chạy `cargo check -p nekostream-desktop` để cập nhật `Cargo.lock` rồi đẩy cả hai tệp lên `main`. Sau khi workflow **Rust CLI** thành công trên Windows và Linux, **Publish Rust CLI release → Publish desktop** tự tạo tag `desktop-vX.Y.Z` tại commit đã build và đăng hai bộ cài và hai gói di động cùng tệp SHA-256 dưới dạng Preview. Phiên bản CLI được xét riêng và giữ vị trí Latest.

Nếu phiên bản đã có tag ở commit khác hoặc thấp hơn bản đã phát hành, Desktop bỏ qua. Để thử lại khi tải gói bị gián đoạn, chạy **Publish Rust CLI release** trên `main` với `run_id` của lần build thành công ban đầu khi các gói vẫn còn trên GitHub Actions.

## Phát triển

Để chạy từ mã nguồn, dùng Rust 1.97 trở lên tại thư mục gốc dự án.

```sh
cargo run --locked -p nekostream-desktop
```

```sh
cargo run --locked -p nekostream-desktop --features demo
cargo fmt --all --check
cargo test --locked -p nekostream-desktop
cargo test --locked -p nekostream-desktop --all-features
# Kiểm thử chỉ đọc với phiên đăng nhập có sẵn trên cả bốn nguồn
cargo test --locked -p nekostream-desktop live_desktop_accounts -- --ignored
# Tải và kiểm tra gói GitHub trong thư mục tạm
cargo test --locked --lib live_desktop_package -- --ignored
cargo test --locked -p nekostream --test desktop_profile
cargo clippy --locked -p nekostream-desktop --all-targets --all-features -- -D warnings
```

Feature `demo` dùng phim minh họa ngoại tuyến, mô phỏng tài khoản, theo dõi, lịch sử và phát phim trong bộ nhớ. Các công cụ cài đặt hệ thống bị tắt. Dùng bản mặc định khi thử nguồn thật. Kiểm tra bằng thư mục dữ liệu riêng, không lưu cookie, URL phát hay token vào báo cáo.

## Kết quả chạy thử ngày 14/12/2026

Bản debug Windows dùng thư mục dữ liệu riêng và player từ bản CLI cùng phiên bản. Đây là kết quả của lần thử với nguồn thật, phạm vi từng hàng được ghi rõ bên dưới.

| Hệ điều hành | Nguồn | Danh mục, ảnh, chọn tập và máy chủ | Đăng nhập thật | Video qua CEF |
| --- | --- | --- | --- | --- |
| Windows x64 | AnimeVietsub | Đạt. Desktop mở đúng tập từ lịch sử CLI. Nguồn đôi khi phản hồi chậm | Chưa chạy | Đạt trên HDX. CLI và desktop đều phát hình 720p của Ao no Hako 2nd Season, tập 01. Chưa xác nhận DU sau khi sửa |
| Windows x64 | AnimeHay | Đạt. Danh mục, ảnh, chọn tập và máy chủ AHS đã kiểm tra | Chưa chạy | Chưa chạy |
| Windows x64 | Anime47, AnimeTVN | Chưa chạy | Chưa chạy | Chưa chạy |
| Linux x64 | Cả bốn nguồn | Chưa chạy | Chưa chạy | Chưa chạy |

Với AnimeVietsub, chọn **HDX** nếu có. Chờ nút ▶ xuất hiện ngay trong Desktop và bấm để phát. Một số trình phát nhúng cần thêm một lượt bấm sau khi vùng video nhận tiêu điểm. Nếu máy chủ báo `Forbidden` hoặc không tải, bấm **Quay lại** rồi thử máy chủ khác. Với video nhúng, desktop không xác nhận được trình phát bên trong đã hiển thị hình. Kiểm thử bằng dữ liệu mô phỏng và kiểm tra gói phát hành được mô tả riêng trong [TEST_INFRA.md](../TEST_INFRA.md).

## Đóng gói thử nghiệm

Build `cargo build --locked --release -p nekostream-desktop` và chuẩn bị player như [CI](../.github/workflows/rust-cli.yml). Trên Windows dùng bootstrap, DLL và manifest, trên Linux dùng helper với feature `cef-player`. Chạy `cargo xtask package --desktop --cef-dir <cef> --cef-archive <archive>`, rồi `cargo xtask check-package --desktop --directory release/nekostream-desktop-<target>` với `win32-x64` hoặc `linux-x64`. Bộ cài CLI không cài desktop.

## Tài nguyên

Thanh trên cùng kết hợp [logo chữ khối của CLI](../src/terminal/view.rs) với [biểu tượng PNG gốc](../src/player/assets/icons/) của NekoStream. [Nunito](https://github.com/google/fonts/tree/main/ofl/nunito) dùng hai độ đậm 600 và 830 theo [OFL](assets/fonts/OFL.txt). Các biểu tượng dùng tập con [Phosphor Regular](https://github.com/phosphor-icons/web) theo [MIT](assets/fonts/Phosphor-LICENSE.txt). Tất cả được nhúng lúc build.
