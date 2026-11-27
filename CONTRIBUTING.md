# Hướng dẫn đóng góp

CLI nghiệp vụ nằm trong Rust tại `rust/app`. Phiên bản npm cũ được giữ riêng ở
nhánh `npm-version`; `main` không cung cấp npm CLI hay npm package. Player
Electron/iframe là ngoại lệ có chủ đích để giữ playback HDX/DU.

## Phạm vi thay đổi

- Provider, metadata, scraping, auth và lệnh CLI: sửa trong `rust/app/src`.
- HDX/DU iframe và giao diện player: sửa các asset player ở thư mục gốc và
  policy trong `player/`. Không chuyển hai server này sang luồng direct video.
- Rust Anything migration records và gate harnesses nằm dưới `rust/`; không sửa
  recordings để ép kết quả khớp.
- Không khôi phục desktop app, local website, watch party hoặc TypeScript CLI.

## Kiểm tra

Chạy các gate liên quan trước khi gửi thay đổi:

```sh
npm run check
npm run check:rust
```

`npm run check` chỉ dùng Node/npm để lint, kiểm tra policy của player iframe và
tạo asset policy cho player; nó không chạy nghiệp vụ CLI. `npm run check:rust`
chạy source snapshot check, rustfmt, clippy và unit/integration tests của Rust.

Với thay đổi playback, chạy thêm các bài kiểm tra player phù hợp trong
[`TEST_INFRA.md`](TEST_INFRA.md). Các kiểm tra live cần bật opt-in và dùng data
directory riêng; không ghi token, cookie hoặc URL có chữ ký vào report.

## Đóng gói phát hành

CLI được build từ Cargo và phát hành qua GitHub Releases. Giữ phiên bản trong
`rust/app/Cargo.toml` đồng bộ với tag phát hành. Native archive phải chứa binary
Rust cùng các player assets cần cho iframe, không chứa npm CLI, desktop app hay
local website.
