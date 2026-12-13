# AnimeHay provider — 2026-11-30

## Cập nhật scraper ngày 2026-12-11

Nguồn đã đổi phần thông tin phim sang `ib-*`, nhãn xem trên thẻ phim sang
`.mc__watch-text` và lịch chiếu sang `.sc-day`/`.sc-card__link`. Parser nhận cả
cấu trúc hiện tại và cấu trúc cũ; giữ các ngày đang ẩn, loại chữ của icon khỏi
giờ chiếu, đọc đầy đủ thể loại và các bộ đếm có dấu phân cách hàng nghìn.
Nhãn `Tập SP 1` không bị biến thành tập số 1, và link không có trên nguồn trả
`null`. Trang chi tiết dùng lại DOM đã parse cho tập phim và phim liên quan;
các regex dùng thường xuyên được khởi tạo một lần.

Form đăng nhập hiện tại là `form[data-auth-form=login]`, với thông báo lỗi
`data-auth-alert`/`data-auth-msg`. Browser adapter hỗ trợ form mới cùng form cũ.
Test public không cần tài khoản nằm trong `tests/animehay_live.rs`, tên
`public_catalog_search_detail_episode_servers_and_schedule`; chạy riêng với
`cargo test --locked --test animehay_live public_catalog -- --ignored`.

Source khảo sát: https://animehay17.site/ và https://animehay.tv/.
Tài khoản mẫu được dùng theo yêu cầu maintainer. Không lưu email, mật khẩu,
cookie hoặc session trong tài liệu/fixture. Phiên CLI dùng data directory riêng.

## Domain và trang dữ liệu

Trang `animehay.tv` ở thời điểm khảo sát quảng bá domain 15/16; domain 17 được
maintainer chỉ định vẫn trả website hoạt động. Không dùng chuỗi `NEW_DOMAIN`
trong script checker vì nó vẫn trỏ tới domain 09. Parse các anchor HTTPS trên
checker, chỉ nhận host mang label `animehay` + số, sau đó xác minh HTML provider.
Domain cache và override dùng chung cơ chế `Domains` của CLI.

| Tính năng | Contract quan sát được |
| --- | --- |
| Search | `GET /tim-kiem/?keyword=...`, `/tim-kiem/trang-N.html?keyword=...`; tìm nhanh `POST /api` action `live_search` |
| Catalog | `/loc-phim/`, `/loc-phim/W1tdLFtdLFtdLFtdXQ==/trang-N.html`; `.mc`, `.sp-meta__count`, `.ah-pag__summary` |
| Filter | Query `cates[]`, `years[]`, `eps[]`, `status[]`, `sort`; CLI dùng catalog/genre có sẵn |
| Top rated | `/loc-phim/?sort=score`; `/xep-hang` hiện trả home nên không coi là trending |
| Detail | `/thong-tin-phim/{slug}-{movieId}.html`, `.aim-hero`, `#aim-desc-content` |
| Episodes | Tất cả `.aim-ep-btn` trên detail hoặc `.wp-ep` trên watch, gồm tập trong các nhóm đang ẩn |
| Genres | Đọc `GENRES` từ cấu hình JSON trên `/loc-phim/`; trang đầu dùng `/loc-phim/?cates%5B0%5D={genreId}`, trang sau dùng `/loc-phim/trang-N.html?cates%5B0%5D={genreId}`. ID số trong slug cũ vẫn dùng được. |
| Schedule | `/lich-phat-song`, `.schedule-col`, `.schedule-item`, `.air-time` |

Metadata lấy theo đúng nội dung nguồn: title, tên khác/synonyms, ảnh, mô tả text
và HTML, năm, trạng thái, thể loại có URL/ID, điểm, số lượt đánh giá, tổng số tập
khi biết, số tập đang có, tập mới nhất, URL xem, comment count, phim tương tự và
trạng thái theo dõi. Nguồn có thể trả `?? Tập`, khi đó không dùng số tập hiện có
để bịa tổng số tập. Studio/licensor không có trong trang đã khảo sát.

Link `/loc-phim/trang-N.html` trên chính website trả trang 1. Router chỉ phân
trang filter đúng khi có payload base64 của `[[],[],[],[]]` trong path. CLI dùng
route đó và đối chiếu currentPage từ HTML; không gắn số trang theo request khi
upstream trả một trang khác. `trending` trên AnimeHay dùng sort `score`, đồng thời
trả `sourceSort: "score"`; menu hiển thị “Điểm cao nhất”.

## Server và player

Watch page khai báo object JavaScript `$wp_servers`. `wpSrv(name)` thay iframe
bằng URL tương ứng; cookie `server_watching` là lựa chọn giao diện, không phải
danh sách nguồn. Parser chỉ đọc literal strings, không chạy JavaScript của nguồn.

Đã quan sát cả AHS và HY trên One Piece, Ao no Hako 2nd Season, Tiên Nghịch và
Phàm Nhân Tu Tiên. Số server phụ thuộc từng episode; không hardcode danh sách hai
server hoặc trả cả watch page thành một server giả.

| Server | Host quan sát | Kiểu |
| --- | --- | --- |
| AHS | `main.vipah06.xyz`, tài nguyên `s4.vipah06.xyz`, `st4.ahay.stream` | Iframe, JW Player |
| HY | `abyss.ahay.stream`, tài nguyên player `iamcdn.net` | Iframe, Abyss/Hydrax |

NekoStream truyền đúng watch-page Referer, provider Origin và user agent cho mỗi
stream; CEF giữ Origin thực tế của browser requests theo policy có sẵn. Không
đưa account cookies/storage cho host player bên ngoài. Không suy diễn một stream
direct/HLS từ tên server. Server mới trong map vẫn xuất hiện trong API `servers`.

## Login và tài khoản

`GET /dang-nhap` render form, `POST /dang-nhap` gửi FormData. Website có login
email/password và Google. Account cookies nằm trên origin đang đăng nhập. Global
lexical `$user` chứa ID/nickname của phiên; không phải mọi phiên đều dùng JWT.
Browser adapter đọc `$user` sau redirect, thu cookie và lưu qua `Storage` mã hóa.
Lỗi tài khoản chưa kích hoạt được trả ngay, không chờ hết timeout.

Các account requests đều là JSON POST tới cùng origin `/api`:

| Action | Request / response |
| --- | --- |
| `data_follow` | `page_now`, `data_follow:"[]"`, `type_load`, `search`; trả `html`, `page`, `pages`, `total` |
| `add_follow`, `del_follow` | `movie_id`; trả chuỗi `success` |
| `data_history` | `page_now`; trả `items`, `page`, `pages`, `total`; account history khác guest localStorage |
| `save_history` | `episode_id`, `movie_id`, `no_ep`; website gọi khi mở watch page |
| `continue_watching` | Trả danh sách progress mà nguồn đang có |
| `load_noti_json` | `id_load_more`; trả `items`, `has_more`, cursor là `notif_id` cuối |

Đọc danh sách không gọi `async_follow` (đồng bộ guest) hoặc `mark_all_read`.
Thay đổi theo dõi dùng trạng thái mong muốn, có dry-run và kiểm tra lại sau update.
Không thêm rating, comment, report-error hoặc thao tác xóa account history vào
luồng chỉ đọc. Current app không có các tính năng đó.

## Kiểm chứng

Fixture parser và integration test nằm tại `tests/animehay.rs` và
`tests/fixtures/animehay/`. Các fixture dùng tài khoản và URL tổng hợp, kiểm cả
server thứ ba, signed query, tập 1.5/SP, phân trang, cookie scope, follow idempotency
và history/notification cursor.

Browser khảo sát đã xác nhận AHS phát 1920×1080, readyState 4, currentTime tăng
trên Ao no Hako 2nd Season tập 1. Đây là browser evidence; native CEF playback
được kiểm riêng bằng harness `native_live_provider`, hỗ trợ provider `animehay`
và server `AHS`/`HY`. Không dùng browser evidence để thay thế native acceptance.

AHS đã pass harness native với video/audio, pause, seek +35 giây, rewind 15 giây,
resume và trusted close trên Linux. Report: `research/animehay-native-ahs.json`.
Lần kiểm HY đầu tiên đã decode video/audio nhưng thất bại ở pause: cosmetic
cleanup thấy provider tạo lại `#overlay` khi pause và gọi `jwplayer().play()`.
Sửa frame adapter để chỉ tự bắt đầu trước lần phát thật đầu tiên; các pause sau
đó giữ nguyên. Fixture nested cũng tạo lại overlay lúc pause để giữ regression.
