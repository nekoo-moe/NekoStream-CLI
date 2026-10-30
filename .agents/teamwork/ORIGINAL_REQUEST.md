# Original User Request

## Approved Task Prompt — 2026-10-30T05:20:57Z

Kiểm tra và tối ưu hóa toàn bộ hệ thống animation trên cả Web app và Desktop app / Player của NekoStream-CLI dưới dạng showcase trình diễn chất lượng chuyển động và độ thẩm mỹ cao cấp theo chuẩn Material Design 3.

Integrity mode: development

Reference material: `.agents/skills/material-3/SKILL.md`

## Requirements

### R1. Chuẩn hóa Animation và Motion Tokens theo Material Design 3
Rà soát và tối ưu toàn bộ các hiệu ứng chuyển động, transition, micro-interactions trên cả giao diện Web (`web/`) và Desktop app / Player (`player.html`, `isolate.css`). Áp dụng nhất quán hệ thống motion tokens của Material Design 3, bao gồm các đường cong gia tốc (Emphasized: `cubic-bezier(0.2, 0, 0, 1)`, Emphasized decelerate: `cubic-bezier(0.05, 0.7, 0.1, 1)`, Emphasized accelerate: `cubic-bezier(0.3, 0, 0.8, 0.15)`, Standard curves) và thang đo thời lượng tương ứng (200ms - 500ms).

### R2. Tối ưu hiệu năng chuyển động đạt chuẩn 60fps mượt mà
Loại bỏ hiện tượng giật lag (jank) và tối ưu hóa hiệu năng render cho mọi hiệu ứng chuyển động. Ưu tiên sử dụng các thuộc tính tăng tốc phần cứng (`transform`, `opacity`), tránh kích hoạt reflow và repaint không cần thiết trong quá trình tương tác giao diện và phát video.

### R3. Hỗ trợ giảm chuyển động (Accessibility / Reduced Motion)
Tôn trọng tùy chọn hệ thống của người dùng bằng cách tích hợp truy vấn `@media (prefers-reduced-motion: reduce)`, đảm bảo các hiệu ứng chuyển động phức tạp được giản lược hoặc tắt đi một cách tự nhiên mà không phá vỡ bố cục giao diện.

## Acceptance Criteria

### MD3 Motion Tokens
- [ ] Tất cả các hiệu ứng chuyển động và transition trên Web app và Desktop app / Player sử dụng đúng thông số easing curves và duration chuẩn của Material Design 3 (Emphasized, Emphasized decelerate, Emphasized accelerate, Standard).
- [ ] Không còn các animation sử dụng timing function tùy tiện, không chuẩn hoặc chuyển động tuyến tính (linear) thiếu tự nhiên trên các thành phần tương tác (nút bấm, dialog, menu, controls, thanh tìm kiếm).

### Motion Performance
- [ ] Các chuyển động tương tác chính sử dụng thuộc tính compositor (`transform`, `opacity`), không gây giật lag (jank) hoặc giảm khung hình dưới 60fps trong điều kiện hiển thị thông thường.
- [ ] Dự án build và chạy kiểm tra thành công (`npm run build` ở thư mục gốc và thư mục `web/`) mà không phát sinh lỗi hoặc cảnh báo gãy vỡ giao diện.

### Accessibility & Reduced Motion
- [ ] Toàn bộ các bộ quy tắc animation đều hỗ trợ `@media (prefers-reduced-motion: reduce)`, tự động vô hiệu hóa hoặc chuyển sang hiệu ứng đơn giản khi người dùng bật chế độ giảm chuyển động trên hệ điều hành.
