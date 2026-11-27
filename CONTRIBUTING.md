# Hướng dẫn đóng góp (Contributing Guide)

Cảm ơn bạn đã quan tâm đóng góp cho NekoStream CLI! Dự án luôn hoan nghênh cả hai loại đóng góp:
1. **Mã nguồn (Code)**: Thêm tính năng, tối ưu hóa, sửa lỗi, cập nhật parser provider.
2. **Đánh giá & Phản biện**: Phát hiện lỗi kiến trúc, bảo mật hoặc đóng góp ý kiến cải tiến.

---

## Phạm vi hiện tại

CLI và AnimeVietsub là mục tiêu Rust; xem [kế hoạch](rust/CLI_MIGRATION_PLAN.md)
và [quy tắc iframe](rust/RULES.md). Không khôi phục app desktop/local website/watch party.
Trình phát CLI iframe là runtime được giữ, tách biệt với shell desktop đã xóa.

## 1. Nguyên tắc phát triển (Development Principles)

- **Một scope cho mỗi PR**: Giữ PR nhỏ gọn và tập trung vào một nhiệm vụ cụ thể.
- **Không trộn lẫn formatting và behavior**: Không format hàng loạt file không liên quan trong cùng commit với logic refactor.
- **Tôn trọng Quality Gates**: Lệnh duy nhất quyết định tính hợp lệ của mã nguồn là:
  ```bash
  npm run check
  ```
  Lệnh này thực hiện: ESLint (0 cảnh báo) -> TypeScript typecheck -> 6 test suites offline -> Clean build -> Kiểm tra đóng gói npm (`pack:check`).
- **Test trước hoặc đi kèm logic**: Khi thêm parser mới hoặc sửa parser hiện có, bắt buộc phải có offline fixture test bảo đảm.

---

## 2. Hướng dẫn thêm hoặc sửa đổi Provider

Một Provider trong NekoStream CLI chịu trách nhiệm giao tiếp với nguồn anime (tìm kiếm, chi tiết, danh sách tập, và trích xuất luồng video).

### Quy trình chuẩn:

#### Bước 1: Khai báo định danh Provider
Mở [provider-types.ts](provider-types.ts) và thêm `ProviderId` mới:
```ts
export const PROVIDER_IDS = ['animevietsub', 'anime47', 'animehay', 'your_provider'] as const;
```
Cập nhật nhãn hiển thị và domain mặc định trong `PROVIDER_METADATA`.

#### Bước 2: Tổ chức thư mục module provider
Tạo thư mục `scrapers/providers/<your_provider>/` theo cấu trúc:
```text
scrapers/providers/<your_provider>/
  ├── parsers/
  │   ├── cards.ts       # Parse danh sách anime từ HTML
  │   ├── detail.ts      # Parse trang chi tiết anime & AniList query
  │   └── episodes.ts    # Parse danh sách tập phim & server names
  └── streams/
      └── extractors.ts  # Trích xuất URL stream m3u8 / mp4 / embed iframe
```

**Nguyên tắc Pure Parser**:
- Hàm parser chỉ nhận `html: string` hoặc `json` và trả về Typed Object.
- **Không** thực hiện `fetch` hay network call bên trong module `parsers/`. Điều này giúp parser hoàn toàn deterministic và có thể test offline với fixture.

#### Bước 3: Hiện thực class Provider
Tạo `scrapers/providers/<your_provider>.ts` kế thừa từ `BaseScraper`:
- Sử dụng hạ tầng dùng chung:
  - `sharedHostThrottle` và `fetchWithTimeout` từ `scrapers/http-client.ts`.
  - `decodeHtml` và `absolutizeUrl` từ `scrapers/html-utils.ts`.
  - Bảng lỗi chuẩn hóa từ `scrapers/errors.ts` (`ProviderUnavailableError`, `BlockedRequestError`, `StreamNotFoundError`).
- Đăng ký provider vào `providers.ts`.

#### Bước 4: Thêm Offline Fixture Test
1. Mở [checks/capture-fixtures.mts](checks/capture-fixtures.mts) và thêm route capture HTML thật về thư mục `checks/fixtures/<your_provider>/`.
2. Chạy lấy fixture mẫu (chỉ cần chạy một lần khi viết parser):
   ```bash
   npx tsx checks/capture-fixtures.mts
   ```
3. Mở [checks/parser-check.mts](checks/parser-check.mts) và thêm assertion kiểm tra cấu trúc (id không rỗng, URL tuyệt đối, tập phim sắp tăng).
4. Kiểm tra offline:
   ```bash
   npm test
   ```

#### Bước 5: Cấu hình Player Policy (nếu có host CDN/stream mới)
Nếu video stream phát từ host mới hoặc provider có nhãn mới:
- Cập nhật danh sách nhãn hoặc CDN host trong [player-policy.ts](player-policy.ts) (`PROVIDER_LABELS`, `STREAM_HOSTS`).
- Bổ sung test case tương ứng trong [checks/player-check.mts](checks/player-check.mts).

---

## 3. Quy trình xác thực phiên phát hành (Release Checklist)

Trước khi tag release mới hoặc publish lên npm:

1. **Kiểm tra trạng thái repository**:
   ```bash
   git status
   ```
   Đảm bảo không còn file tạm, không có file dữ liệu runtime (`.data/` hay `~/.nekostream-cli/`) bị vô tình track.

2. **Chạy toàn bộ Quality Gate**:
   ```bash
   npm run check
   ```
   Bảo đảm:
   - ESLint: 0 error, 0 warning.
   - TypeScript: 0 error.
   - 6 test suites pass hoàn toàn.
   - Build TypeScript vào `dist/` sạch sẽ.
   - `pack:check` xác nhận đủ CLI/iframe-player assets và loại trừ desktop/web artifacts.

3. **Smoke Test trải nghiệm người dùng**:
   - Chạy CLI ở môi trường local:
     ```bash
     npm start
     ```
   - Ưu tiên tìm kiếm và xem thử AnimeVietsub; Anime47/AnimeHay đang hoãn cho migration Rust.
   - Chọn tập phim, thử cả HDX và DU bằng iframe trong CLI player, xác nhận frame/audio và quay lại terminal khi đóng player.
   - Kiểm tra menu Lịch sử và Cài đặt.

4. **Cập nhật phiên bản**:
   - Cập nhật số phiên bản trong `package.json` và đồng bộ qua `npm install --package-lock-only`.
   - Tạo commit với message rõ ràng, ví dụ: `release: v2026.4.2`.
   - Tạo git tag và đẩy lên remote.

