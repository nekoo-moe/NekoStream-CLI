# Kiểm chứng các luồng AnimeHay — 2026-11-30

Kiểm tra trên các chỉnh sửa đang có tại checkout `main`, nền commit `15a678c`.
Dùng binary debug build từ source hiện tại, domain `https://animehay17.site`,
data directory riêng và tài khoản mẫu do maintainer cung cấp. Không lưu email,
mật khẩu, cookie, token hoặc signed player URL vào báo cáo/fixture.

## Các luồng đã kiểm tra trực tiếp

| Luồng | Kết quả |
| --- | --- |
| Domain discovery | Tìm và xác minh được domain 17; override hoạt động. |
| Search | One Piece có 33 kết quả. Tìm `đảo hải tặc` từng trả rỗng; sau sửa trả One Piece và One Piece Film: Gold. |
| Catalog | Latest và score: trang 1/2 có 30 phim khác nhau; trang cuối 163 có 3 phim và hết trang. |
| Thể loại | 57 thể loại; trang 1/2 của Anime khác nhau, trang vượt giới hạn rỗng. |
| Lịch chiếu | 7 ngày, 225 mục tại thời điểm kiểm tra. |
| Detail | Slug, numeric ID và URL cùng trỏ về canonical detail; `--enrich` thành công và giữ metadata nguồn; ID không tồn tại trả exit 4. |
| Episodes | One Piece có 1.223 ID, gồm 21 tập lẻ và 22 special. |
| Server/resolve | AHS và HY ở tập đầu, tập 1180, tập 1004.5 và special: đúng iframe, Referer và Origin. |
| Scrape/export | JSON/JSONL lấy 60 phim qua 2 trang; resume cursor sang trang 3. |
| Đăng nhập | Credential login qua browser adapter thành công; tiến trình CLI mới đọc lại phiên mã hóa được. |
| Theo dõi | Đọc trạng thái, dry-run thêm/bỏ, thêm, bỏ, chạy lặp không đổi trạng thái và đối chiếu danh sách account đều qua. Danh sách ban đầu được khôi phục. |
| Danh sách account | Following/favorites: 1 phim; history: 1 phim; notifications: 1 mục. `--all` khớp trang đầu khi nguồn chỉ có một trang. |
| Trang vượt giới hạn | Following/history/watch feed trả rỗng; notification từng lặp trang cuối, sau sửa trả rỗng. |
| Lịch sử provider | Ghi lại đúng tập vốn đã có trong lịch sử; đọc lại đúng movie/episode/label. Chỉ timestamp của mục này được cập nhật. |
| Phiên hết hạn | Cookie hết hạn bị bỏ; status=false và account yêu cầu đăng nhập lại. Phiên gốc trong thư mục kiểm tra không bị sửa. |
| Đăng xuất | Bản sao phiên ở thư mục riêng được xóa; tiến trình mới status=false; account exit 3, stdout rỗng, stderr JSON `auth_required`. |
| Terminal account | Đã mở menu theo dõi và thông báo bằng PTY. Nội dung và điều hướng hiển thị được. |

## Các lỗi đã sửa

1. Search dùng canonical title để lọc kết quả, vô tình bỏ các phim mà nguồn khớp
   theo tên khác. Giữ thứ tự shared ranking, nối các kết quả nguồn còn lại,
   khử trùng và giới hạn 48. Không thay shared ranking implementation.
2. Notification `--page` vượt trang cuối lặp lại dữ liệu trang trước. Trả trang
   rỗng, đồng thời kiểm tra payload thiếu `items` và cursor bị kẹt/lặp.
3. Feed account không phân trang có thể lặp dữ liệu khi yêu cầu trang 2. Trang
   vượt giới hạn trả rỗng; nguồn trả sai trang trong giới hạn bị báo lỗi.
4. Menu account AnimeHay chỉ mở trang đầu. Bổ sung trang tiếp/trước/đến trang,
   gồm điều hướng notification theo cursor. Mẫu live chỉ có một trang; các
   trường hợp nhiều trang được xác minh bằng fixture.

Regression nằm trong `tests/animehay.rs` và `tests/animehay_search.rs`.
Fixture CLI xác nhận auto-next theo thứ tự 1 → 1.5 → 2 → SP 1, private session
handoff, lịch sử local sau mỗi tập và đủ bốn request `save_history` có xác thực.
Các kiểm tra account live tái sử dụng phiên mã hóa nằm trong
`tests/animehay_live.rs`; mặc định ignore, không chứa thông tin đăng nhập.

## Giới hạn đã xác định

`watching`/`continue-watching` trả danh sách rỗng từ provider với tài khoản mẫu.
Trang `/lich-su` của nguồn đọc `continue_watching` và trường `progress_pct`;
watch page và các provider script đã khảo sát chỉ ghi `save_history` cùng guest
localStorage, không thấy luồng ghi playback progress. CLI cũng chỉ ghi lịch sử
tập, chưa gửi vị trí hoặc phần trăm xem. Vì vậy đã kiểm chứng đọc feed này và
trạng thái rỗng, chưa thể khẳng định CLI đồng bộ tiến độ xem dở.

`upcoming` không được AnimeHay công bố và CLI trả usage exit 2. Rating, comment,
report-error và xóa lịch sử account không phải tính năng CLI hiện tại; không
thực hiện các thao tác đó. Google OAuth không được kiểm bằng tài khoản mẫu.

Không chạy lại native playback hoặc matrix Windows trong lần kiểm tra này.
Server resolution và handoff fixture không thay thế bằng chứng decode video/audio;
các báo cáo native trước đó vẫn được giữ riêng.

## Chạy lại account live

Đăng nhập vào data directory riêng bằng `auth login --email ... --password-file ...`,
rồi chạy:

```sh
NEKOSTREAM_ANIMEHAY_TEST_DATA_DIR=/absolute/path/to/isolated-data \
  cargo test --locked --test animehay_live -- --ignored --test-threads=1
```

Test history ghi lại tập vốn có và cập nhật timestamp. Test logout chỉ tác động
bản sao session tạm; test hết hạn chỉ thay session trong bộ nhớ. Có thể chọn
origin bằng `NEKOSTREAM_ANIMEHAY_TEST_BASE_URL` khi provider đổi domain.

## Kết quả kiểm tra tự động

- `cargo test --locked`: toàn bộ suite mặc định qua (131 test ở lần chạy toàn bộ;
  8 test opt-in được ignore). Sau khi thêm regression auto-next, suite
  `cargo test --locked --test animehay` qua 12/12; tổng số test mặc định hiện là 132.
- `cargo test --locked --test animehay_search`: 2/2 qua trong lần chạy toàn bộ.
- `cargo test --locked --test animehay_live -- --ignored --test-threads=1`: 3/3 qua
  với tài khoản mẫu, gồm account reads/expiry, persisted CLI logout và history roundtrip.
- `cargo clippy --locked --all-targets -- -D warnings`: qua sau các thay đổi cuối.
- `cargo fmt --check`, `git diff --check`: qua.
- `cargo run --locked --quiet --bin xtask -- verify-ports`: các source snapshot
  vẫn khớp byte với gated units.

Thông tin đăng nhập và browser profile tạm được xóa khỏi máy sau kiểm tra.
Các thay đổi được giữ trong checkout chính để maintainer review; không commit/push
hoặc phát hành trong tác vụ kiểm tra này.
