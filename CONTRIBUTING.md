# Hướng dẫn đóng góp

CLI nghiệp vụ nằm trong Rust tại root (`Cargo.toml`, `src/`, `tests/`). Phiên bản npm cũ được giữ riêng ở
nhánh `npm-version`; `main` không cung cấp npm CLI hay npm package. Native CEF player
giữ iframe để playback HDX/DU.

## Phạm vi thay đổi

- Provider, metadata, scraping, auth và lệnh CLI: sửa trong `src/`.
- HDX/DU iframe và giao diện player: sửa các asset và policy trong `src/player/`.
  Không chuyển hai server này sang luồng direct video. Native host phải
  giữ nguyên origin, cookie, header và frame semantics của provider.
- Rust Anything migration records và gate harnesses nằm tại các thư mục `*-rs/`, `reference/` và `research/` ở root; không sửa
  recordings để ép kết quả khớp.
- Phát triển giao diện Rust mới trong `desktop/`. Giữ gói CLI mặc định độc lập với
  thư viện GUI. Không khôi phục Electron, local website, watch party hoặc TypeScript CLI.
  Chạy thêm các kiểm tra trong [desktop/README.md](desktop/README.md) khi sửa desktop.

## Kiểm tra

Chạy các gate liên quan trước khi gửi thay đổi:

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo xtask verify-ports
```
Các lệnh Cargo chạy rustfmt, clippy và unit/integration tests của Rust; main không có
Node/npm build hoặc runtime dependency.

Với thay đổi playback, chạy thêm các bài kiểm tra player phù hợp trong
[`TEST_INFRA.md`](TEST_INFRA.md). Các kiểm tra live cần bật opt-in và dùng data
directory riêng; không ghi token, cookie hoặc URL có chữ ký vào report.

## Đóng gói phát hành

CLI được build từ Cargo và phát hành qua GitHub Releases. Giữ phiên bản trong
`Cargo.toml` đồng bộ với tag phát hành. Native archive phải chứa hai binary Rust cùng
CEF libraries/resources/locales và các player assets cần cho iframe, không chứa npm
CLI, Electron runtime, desktop app hay local website.
