# AnimeTVN provider

Kiểm tra nguồn trực tiếp ngày 2026-11-30 tại https://animetvn.gay/.
Implementation nằm ở `src/animetvn.rs`, `src/animetvn_parsers.rs` và
`src/animetvn/account.rs`. Không lưu thông tin đăng nhập trong source/fixture.

## Hợp đồng nguồn đã đối chiếu

- Danh mục `/nhom/anime.html?page=N`, bảng xếp hạng `/bang-xep-hang.html`,
  sắp chiếu `/nhom/phim-sap-chieu.html` và tìm kiếm `/tim-kiem/<query>.html`.
- Chi tiết `/thong-tin-phim/f<ID>-<slug>.html`: tên Việt/khác, mô tả HTML/text,
  ảnh, thể loại, studio, mùa/năm, số tập, điểm/số lượt đánh giá, lượt xem,
  lượt theo dõi, rank, thông tin bổ sung và nhạc phim khi nguồn có cung cấp.
- Trang chi tiết chỉ công bố tối đa năm tập mới. Danh sách tập đầy đủ lấy từ
  `.eplist` trên `watchUrl`; giữ ID thật, nhóm dịch, tập lẻ, OVA và trailer.
- `/ajax/getExtraLinks` nhận `epid`; `/ajax/getExtraLink` nhận `id` và opaque
  `link`. Cả hai dùng POST form với cookie/CSRF của cùng phiên Laravel.
  CLI lấy lại token server trước khi resolve; không biến quảng cáo thành stream.
- `/lich-chieu-phim.html` và `/the-loai/<slug>.html`: lịch và thể loại theo nguồn.
  Tại thời điểm kiểm tra, bảy ngày lịch chiếu đều có danh sách phim rỗng.
- `/dang-nhap`: biểu mẫu Laravel username/password/CSRF. Kho phim được tìm từ
  link `.nav-playlist` của tài khoản đã xác thực, không đoán URL người dùng.
- `/ajax/likefilm`, `/ajax/removeFFilm`, `/ajax/watchingFFilm`,
  `/ajax/viewedFFilm`: yêu thích, xóa, đang xem, đã xem. Nhóm `chuaxem` ánh xạ
  `plan_to_watch`, `dangxem` → `watching`, `daxem` → `completed`.
- `/thong-bao` công bố thông báo. Lịch sử `/lich-su` sử dụng cookie
  `animetvn_saved_films1`, JSON các cặp `filmId|episodeId`, mới nhất trước.
  Đây là dữ liệu trình duyệt, không phải đồng bộ lịch sử tài khoản server.

## Phiên và cập nhật dữ liệu

Cookie jar riêng cho từng client; chia sẻ giữa GET bootstrap và POST không
chuyển hướng. Đổi/đăng xuất phiên xóa cookie và cache. Cookie khôi phục tôn trọng
host, path, secure và thời hạn. URL provider phải cùng origin đã cấu hình;
không gửi lại mutation tới redirect target. `follow` và đổi nhóm được tuần tự
hóa, hỗ trợ dry-run/idempotency, đọc lại server ngay cả sau phản hồi bị mất.
Chỉ báo thành công khi trạng thái mới đã được xác nhận.

Phiên được lưu bằng cơ chế mã hóa sẵn có của CLI. Token/cookie/password không
xuất hiện trong output stream công khai hoặc fixture. Cookie lịch sử được lưu
lại sau khi player hoàn tất; dữ liệu local tiếp tục xem vẫn tách theo provider.

## Phạm vi kiểm chứng

Fixture lấy từ cấu trúc HTML công khai đã lược bỏ script/quảng cáo. Test offline
kiểm tra parser, metadata, phân trang, alias, toàn bộ tập, cookie/CSRF, token
server mới, account/status, idempotency, mất phản hồi và giới hạn origin.

Đã đối chiếu trực tiếp đăng nhập, thêm/xóa yêu thích và chuyển nhóm; khôi phục
trạng thái ban đầu của tài khoản thử. Endpoint playback trả server `#4-HYD`
(playhydrax.com) và `#1-TVN`. Tại lần kiểm tra, HYD trả iframe hợp lệ; TVN trả
`success:true` nhưng link rỗng, được xử lý là `stream_not_found`.

## Kiểm chứng bổ sung ngày 2026-11-30

- Đã chạy CLI với nguồn thật: hai trang danh mục khác nhau (32 phim/trang),
  danh mục sắp chiếu, metadata, toàn bộ tập và lịch chiếu bảy ngày.
- Sửa URL tìm kiếm nhiều từ: khoảng trắng trong path phải là `%20`, không phải
  dấu `+` của form encoding. Trước sửa, `Gensou Suikoden` trả rỗng dù phim tồn
  tại. Test live `tests/animetvn_live.rs` xác nhận phim này xuất hiện lại.
- Kho phim trống của website bỏ hẳn `.tbl-auth-list-film`; parser nhận diện
  hàng nội dung chỉ có tiêu đề chính xác. Nội dung lạ vẫn báo lỗi thay vì trả
  một danh sách trống giả. Fixture account dùng cả cấu trúc có bảng và không bảng.
- Sau sửa, hai bài test tài khoản live đều đạt: đọc kho phim/thông báo/lịch sử,
  kiểm tra hết trang và đăng xuất phiên trong bộ nhớ; thêm/xóa theo dõi, chuyển
  qua ba nhóm xem và khôi phục trạng thái ban đầu của phim thử nghiệm.
- Test executable đi qua `watch --episode-id --server`, kiểm tra private
  handoff, iframe, referer, tên tập/server, lịch sử local và cookie lịch sử.
  Player thất bại không ghi thêm lịch sử. Đây là test handoff, không phải bằng
  chứng phát video.

Acceptance native Linux x86_64 dùng episode công khai và server `#4-HYD`,
resolve mới, không dùng tài khoản: **đạt**. Báo cáo
[`native-live-animetvn-hyd.json`](native-live-animetvn-hyd.json) ghi nhận video
854×480, frame giải mã/trình bày và audio bytes tăng, tạm dừng ổn định, tua tiến
35 giây, lùi 15 giây, phát tiếp và đóng player sạch. Preview ban đầu tạm dừng;
harness dùng thao tác Play thông thường trước khi kiểm tra phát. Sandbox bật;
ba renderer quan sát lúc đầu có bằng chứng sandbox.

Không quảng bá track phụ đề rời ở mẫu này; không coi nội dung metadata là phụ
đề. Audio bytes không chứng minh loa vật lý đã phát tiếng. Đây là kiểm chứng
mẫu trên Linux, không đại diện mọi phim/server hoặc chạy dài. Windows chưa có
acceptance cho provider này; TVN trả link rỗng vẫn báo lỗi khả dụng.

Chạy lại kiểm tra nguồn công khai:

```sh
cargo test --test animetvn_live -- --ignored --nocapture
```

Kiểm tra tài khoản dùng `NEKOSTREAM_ANIMETVN_TEST_DATA_DIR` trỏ tới thư mục
đăng nhập riêng; có thể dùng `NEKOSTREAM_ANIMETVN_TEST_SESSION_FILE` trỏ tới
file phiên riêng có trường `cookies` theo schema CLI. Không đưa phiên vào repo.
Test đổi nhóm cần `NEKOSTREAM_ANIMETVN_TEST_FILM` và tự khôi phục membership
ban đầu; chạy tuần tự bằng `--test-threads=1`.
