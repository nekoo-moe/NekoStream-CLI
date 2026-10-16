<div align="center">

# 🐱 NekoStream CLI

**Tìm, duyệt và xem anime Việt — ngay trong terminal.**

[![npm](https://img.shields.io/npm/v/nekostream?color=8b5cf6&label=npm&logo=npm)](https://www.npmjs.com/package/nekostream)
[![node](https://img.shields.io/badge/node-%E2%89%A522.12-3c873a?logo=nodedotjs&logoColor=white)](https://nodejs.org)
[![typescript](https://img.shields.io/badge/TypeScript-strict-3178c6?logo=typescript&logoColor=white)](tsconfig.json)

```
  ╭──────────────────────────────────────────╮
  │  ❯ nekostream                            │
  │                                          │
  │    ▸ Tìm anime                           │
  │      Thịnh hành          Mới cập nhật    │
  │      Lịch sử xem         Tài khoản       │
  │      Cài đặt                             │
  ╰──────────────────────────────────────────╯
```

</div>

---

## Dự án này là gì

một CLI dùng được hằng ngày để xem anime từ các provider Việt Nam: không cần mở trình duyệt, không quảng cáo, không server trung gian.

---

## Cài đặt

```bash
npm install -g nekostream
nekostream
```

Yêu cầu: **Node.js ≥ 22.12**, terminal hỗ trợ màu ANSI (Windows / macOS / Linux).

<details>
<summary><b>Cập nhật &amp; kiểm tra phiên bản</b></summary>

```bash
npm view nekostream version        # phiên bản mới nhất trên npm
npm install -g nekostream@latest   # cập nhật
```

</details>

---

## Tính năng

| | |
| --- | --- |
| 🔍 **Tìm &amp; duyệt** | Tìm theo tên, xem danh sách thịnh hành và mới cập nhật |
| 🎬 **Trình phát tích hợp** | Electron + ArtPlayer, chặn quảng cáo và popup của provider |
| 🌐 **Đa provider** | AnimeVietsub, Anime47 — kèm AnimeHay ở chế độ *duy trì, không đầu tư thêm* |
| 📚 **Lịch sử xem** | Lưu local, tiếp tục xem nhanh, giữ 100 mục gần nhất |
| 👤 **Đăng nhập provider** | Truy cập danh sách cá nhân; session mã hoá AES-256-GCM tại chỗ |
| 🔗 **Metadata AniList** | Bổ sung mô tả, thể loại, điểm — không bắt buộc, lỗi không làm hỏng luồng |
| 🎮 **Discord Rich Presence** | Bật/tắt trong Cài đặt |
| ⚙️ **Domain tuỳ chỉnh** | Đổi domain provider khi domain mặc định bị chặn |

---

## Kiến trúc

```text
nekostream
├── cli/                     Tầng giao diện — menu, flow, theme, feedback
│   ├── menus/               Module độc lập cho từng menu (home, settings, history)
│   └── flows/               Luồng nghiệp vụ: anime-flow, auth-flow, provider-lists
├── scrapers/                Tầng dữ liệu & trích xuất
│   ├── providers/           animevietsub/ · anime47/ · animehay.ts
│   │   ├── <provider>/parsers/    Cheerio DOM parsers thuần túy (testable offline)
│   │   └── <provider>/streams/    Trích xuất luồng video & server parsers
│   ├── auth/                Tầng xác thực & quản lý phiên
│   │   ├── animevietsub/    Đăng nhập & danh sách theo dõi
│   │   ├── anime47/         Đăng nhập JWT & client REST API
│   │   └── auth-session-service.ts  Quản lý trạng thái phiên
│   ├── auth-service.ts      Facade tương thích ngược cho Auth
│   ├── http-client.ts       Throttle theo domain, timeout controller, backoff
│   ├── adblock-policy.ts    Bộ quy tắc chặn quảng cáo, popup và ad network
│   ├── html-utils.ts        Giải mã HTML, chuẩn hóa URL, phân loại timeout
│   └── errors.ts            Bảng mã lỗi chuẩn hóa (ProviderUnavailableError, ...)
├── player-policy.ts         Cô lập host trình phát, kiểm tra payload & ad rules
├── player-main.js           Electron main process phát video
├── webview-preload.js       Preload cho <webview> phát video (sandboxing)
├── storage.ts               Lưu trữ mã hóa AES-256-GCM (settings, history, session)
├── provider-types.ts        Discriminated union — nguồn sự thật về provider
└── checks/                  6 bộ test suites chạy hoàn toàn offline
```

Chi tiết xem tại [ARCHITECTURE.md](ARCHITECTURE.md).

---

## Phát triển

```bash
npm install
npm start          # chạy bản dev
npm run check      # lint → typecheck → test (6 suites) → build → pack:check
```

`npm run check` là cổng kiểm thử duy nhất. Mọi thay đổi phải vượt qua:
1. **ESLint**: 0 cảnh báo (`--max-warnings 0`).
2. **TypeScript**: `tsc --noEmit` chế độ strict.
3. **6 Offline Test Suites**: `search-check`, `parser-check` (HTML fixtures), `domain-check`, `storage-check`, `scraping-check`, `player-check`.
4. **Clean Build**: Xóa và biên dịch sạch vào `dist/`.
5. **Package Check**: Đảm bảo đủ 70 runtime assets trong npm tarball.

<details>
<summary><b>Gỡ lỗi</b></summary>

CLI ẩn log scraper để terminal sạch. Bật khi cần:

```bash
NEKOSTREAM_DEBUG=1 nekostream                      # bash / zsh
$env:NEKOSTREAM_DEBUG="1"; nekostream              # PowerShell
```

Debug của **trình phát** (DOM dump, Eruda console) bật riêng qua `debugMode` trong menu Cài đặt — không đọc từ biến môi trường của shell, để một biến sót lại không thể tự mở công cụ debug bên trong trang phát.

</details>

<details>
<summary><b>Cập nhật fixture test</b></summary>

Fixture là snapshot HTML thật của provider. Khi provider đổi markup:

```bash
npx tsx checks/capture-fixtures.mts
```

Tool này **không** nằm trong `npm test`: nó cần mạng, còn test thì phải offline và deterministic.

</details>

---

## Đóng góp

Repo này hoan nghênh cả hai loại đóng góp:

- **Code** — đọc [CONTRIBUTING.md](CONTRIBUTING.md) và [CLEANUP_PLAN.md](CLEANUP_PLAN.md) trước; PR nhỏ, một scope, giữ `npm run check` xanh.
- **Phản biện đánh giá** — nếu bạn cho rằng [CODE_ASSESSMENT.md](CODE_ASSESSMENT.md) chấm sai hoặc bỏ sót một vấn đề, hãy mở issue. Một case study bị phản biện có giá trị hơn một case study được đồng thuận.

---

## Miễn trừ trách nhiệm

- Dự án **không** lưu trữ, phát tán hoặc sở hữu bất kỳ nội dung video nào.
- NekoStream CLI là client kết nối trực tiếp từ máy người dùng đến provider — **không có server trung gian**.
- Dự án không thu thập dữ liệu cá nhân. Toàn bộ lịch sử và session nằm trong `~/.nekostream-cli/` trên máy bạn.
- Vui lòng sử dụng có trách nhiệm và tuân thủ điều khoản của từng provider.

> [!CAUTION]
> ### TUYÊN BỐ MIỄN TRỪ TRÁCH NHIỆM PHÁP LÝ (DISCLAIMER)
>
> 1. **Sử dụng với rủi ro tự chịu (As-Is):** Mã nguồn này được cung cấp theo nguyên trạng "như hiện có" mà không có bất kỳ sự đảm bảo nào, dù là rõ ràng hay ngầm định, bao gồm nhưng không giới hạn ở các bảo đảm về khả năng thương mại hoặc tính phù hợp cho một mục đích cụ thể.
> 2. **Giới hạn trách nhiệm:** Trong mọi trường hợp, **NekoTech** cũng như các thành viên phát triển không chịu trách nhiệm pháp lý đối với bất kỳ khiếu nại, thiệt hại hoặc tổn thất nào (bao gồm tổn thất dữ liệu, lỗ hổng bảo mật, hoặc thiệt hại về tài chính) phát sinh từ hoặc có liên quan đến việc sử dụng, sửa đổi, hoặc phân phối mã nguồn này.
> 3. **Không hỗ trợ pháp lý:** Việc bạn sử dụng lại mã nguồn để vận hành các dịch vụ công cộng hoặc thương mại tự chịu hoàn toàn trách nhiệm trước pháp luật hiện hành. NekoTech không có nghĩa vụ bảo vệ, can thiệp hoặc chịu trách nhiệm thay cho bất kỳ hành vi vi phạm bản quyền hay pháp lý nào từ phía bên thứ ba.

<div align="center">

</div>
