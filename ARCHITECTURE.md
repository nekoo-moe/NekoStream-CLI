# NekoStream CLI — Kiến trúc hệ thống (System Architecture)

Tài liệu này mô tả kiến trúc tổng thể, mô hình phân tầng, nguyên tắc bảo mật và luồng xử lý dữ liệu của NekoStream CLI sau đợt chuẩn hóa và tái cấu trúc (Phases 0–7).

---

## 1. Tổng quan phân tầng (Layered Architecture)

Hệ thống được tổ chức theo kiến trúc phân tầng độc lập (Clean Architecture), tách biệt giữa giao diện dòng lệnh, tầng điều phối provider, hạ tầng scraping và runtime trình phát video.

```mermaid
flowchart TD
    subgraph UI ["CLI Presentation Layer"]
        CLI[index.ts / cli/application.ts]
        Menus[cli/menus/*: Home, Settings, History]
        Flows[cli/flows/*: Anime Flow, Auth Flow, Provider Lists]
        Feedback[cli/feedback.ts: Spinner, Error Reporter]
    end

    subgraph Core ["Domain & Types"]
        Types[provider-types.ts: Discriminated Unions]
        Errors[scrapers/errors.ts: Unified Error Taxonomy]
    end

    subgraph ProviderLayer ["Provider Subsystem"]
        Registry[providers.ts & cli/domain-startup.ts]
        AVS[scrapers/providers/animevietsub/]
        A47[scrapers/providers/anime47/]
        AH[scrapers/providers/animehay.ts (Maintained)]
    end

    subgraph ScrapingInfra ["Shared Scraping Infrastructure"]
        HTTP[scrapers/http-client.ts: Throttle, Timeout, Backoff]
        HTML[scrapers/html-utils.ts: Decode, Absolutize, TimeoutCheck]
        Adblock[scrapers/adblock-policy.ts: Shared Ad Rules]
        Browser[scrapers/interceptor.ts & fingerprint.ts]
    end

    subgraph AuthSubsystem ["Auth & Session Management"]
        AuthTypes[scrapers/auth/auth-types.ts]
        AuthSession[scrapers/auth/auth-session-service.ts]
        BrowserLogin[scrapers/auth/browser-login.ts]
        AVSAuth[scrapers/auth/animevietsub/*]
        A47Auth[scrapers/auth/anime47/*]
        AuthFacade[scrapers/auth-service.ts]
    end

    subgraph PlayerRuntime ["Electron Player Runtime"]
        Launcher[player.ts: Process Spawn & Fallback]
        PlayerMain[player-main.js: Electron Main Process]
        PlayerPolicy[player-policy.ts: Host Isolation & Validation]
        Preload[webview-preload.js: Webview Sandboxing & Injection]
    end

    subgraph StorageLayer ["Persistence & Security"]
        Store[storage.ts: AES-256-GCM Authenticated Encryption]
    end

    CLI --> Menus
    Menus --> Flows
    Flows --> Feedback
    Flows --> Types
    Flows --> Registry
    Registry --> AVS & A47 & AH
    AVS & A47 & AH --> ScrapingInfra
    Flows --> AuthFacade
    AuthFacade --> AuthTypes & AuthSession & BrowserLogin & AVSAuth & A47Auth
    AuthSession --> Store
    Flows --> Launcher
    Launcher --> PlayerMain
    PlayerMain --> PlayerPolicy & Preload
```

---

## 2. Chi tiết từng phân tầng

### 2.1. CLI Presentation Layer (`cli/`)
- **`index.ts`**: Bootstrap tối giản (< 30 dòng), xử lý unhandled rejection, đăng ký tín hiệu ngắt (`SIGINT`) và gọi `runApplication()`.
- **`cli/application.ts`**: Khởi động các runtime background service (Kiểm tra cập nhật `update-check.ts`, kết nối Discord Rich Presence `discord.ts`, domain resolver `domain-startup.ts`), sau đó chuyển quyền điều khiển sang menu chính.
- **`cli/menus/`**: Module hóa từng menu chuyên biệt:
  - `home-menu.ts`: Điều hướng chính, chọn nguồn anime, tìm kiếm, xem danh sách thịnh hành/mới cập nhật.
  - `settings-menu.ts`: Tùy chỉnh domain, Discord RPC, video quality, debug mode.
  - `history-menu.ts`: Quản lý 100 mục lịch sử xem gần nhất, tiếp tục phát tập tiếp theo.
- **`cli/flows/`**: Tách biệt luồng nghiệp vụ tương tác:
  - `anime-flow.ts`: Điều phối luồng chọn anime -> chọn tập -> chọn server -> kích hoạt phát.
  - `auth-flow.ts`: Điều phối quy trình đăng nhập qua trình duyệt, kiểm tra phiên đăng nhập và đồng bộ dữ liệu người dùng.
  - `provider-lists.ts`: Lấy danh sách anime đã lưu / theo dõi từ provider.
- **`cli/feedback.ts`**: Quản lý spinner (tự động ẩn khi có log chẩn đoán), drain input buffer để tránh nuốt phím của prompt tiếp theo.

### 2.2. Domain Models & Error Taxonomy
- **`provider-types.ts`**: Nguồn sự thật duy nhất về định danh provider:
  ```ts
  export const PROVIDER_IDS = ['animevietsub', 'anime47', 'animehay'] as const;
  export type ProviderId = (typeof PROVIDER_IDS)[number];
  ```
  Cùng các discriminated union cho actions (`HomeAction`, `SettingsAction`, `AccountAction`).
- **`scrapers/errors.ts`**: Bảng phân loại lỗi chuẩn hóa:
  - `ProviderUnavailableError`: Provider không thể truy cập (site down, DNS fail, Cloudflare challenge thất bại). Cung cấp bí danh tương thích ngược `SiteDownError` với `Symbol.hasInstance`.
  - `AuthenticationRequiredError`: Truy cập tính năng yêu cầu phiên đăng nhập hợp lệ.
  - `RateLimitedError`: Gặp mã HTTP 429 hoặc bị giới hạn tốc độ yêu cầu.
  - `BlockedRequestError`: Bị chặn bởi tường lửa WAF/DDoS.
  - `StreamNotFoundError`: Không thể trích xuất stream hoặc server video không khả dụng.
  - `StorageError`: Lỗi mã hóa/giải mã hoặc hỏng tệp lưu trữ dữ liệu.

### 2.3. Provider Architecture (`scrapers/providers/`)
Mỗi provider được tổ chức thành cấu trúc module phân rã, không sử dụng god-class:
```text
scrapers/providers/animevietsub/
  ├── parsers/
  │   ├── cards.ts          # Pure parser danh sách anime / search cards
  │   ├── detail.ts         # Pure parser trang chi tiết anime & thông tin metadata
  │   ├── episodes.ts       # Pure parser danh sách tập phim & slug
  │   └── schedule.ts       # Pure parser lịch chiếu anime
  └── streams/
      ├── server-parser.ts  # Trích xuất danh sách server từ watch HTML
      └── extractors.ts     # Trích xuất stream URL (Abyss, DU, API, Playwright)
```
- **Pure Parsers**: Cheerio DOM parsing được tách biệt 100% khỏi network IO, nhận HTML string và trả về typed objects. Toàn bộ parsers này được bảo vệ bởi test suite offline với snapshot fixture thật (`checks/parser-check.mts`).
- **Stream Extractors**: Tách biệt giải mã stream URL từ player iframe, payload API, hoặc headless browser interceptor.

### 2.4. Shared Scraping Infrastructure
- **`scrapers/http-client.ts`**:
  - `sharedHostThrottle`: Quản lý giới hạn tần suất gửi request theo từng hostname (tránh làm quá tải CDN và giảm thiểu nguy cơ bị IP ban).
  - `sharedBlockedHosts`: Bộ nhớ đệm danh sách các host đã bị chặn hoặc die để tránh gửi lại vô ích.
  - `fetchWithTimeout`: Wrapper chuẩn tích hợp abort controller và backoff jittered wait.
- **`scrapers/html-utils.ts`**: Giải mã thực thể HTML (`decodeHtml`), chuẩn hóa URL tuyệt đối (`absolutizeUrl`), nhận diện lỗi mạng/timeout (`isTimeoutLikeError`).
- **`scrapers/adblock-policy.ts`**: Tập hợp duy nhất các fragment host quảng cáo (`AD_HOST_FRAGMENTS`), ad network domains (`AD_NETWORK_HOSTS`), rule CSS ẩn popup/banner (`AD_HIDE_CSS`) dùng chung cho cả crawler lẫn webview player.

### 2.5. Auth Subsystem (`scrapers/auth/`)
Tách rời monolith `auth-service.ts` cũ (1.253 dòng) thành hệ thống module có cấu trúc rõ ràng:
- **`auth-types.ts`**: Kiểu dữ liệu chuẩn cho trạng thái phiên (`ProviderAuthStatus`), mục danh sách (`UserDataItem`), kết quả fetch (`UserDataResult`).
- **`browser-login.ts`**: Tiện ích mở Playwright Chromium tương tác (headful), thiết lập chặn quảng cáo cho login context, trích xuất và chuẩn hóa cookie.
- **`auth-session-service.ts`**: Kiểm tra trạng thái phiên và đăng xuất độc lập với từng provider.
- **`animevietsub/`**:
  - `login.ts`: Quy trình đăng nhập tương tác cho AnimeVietsub.
  - `lists.ts`: Lấy danh sách theo dõi, yêu thích, thông báo từ AnimeVietsub.
  - `parsers.ts`: Trích xuất DOM pure cho các trang tài khoản cá nhân.
- **`anime47/`**:
  - `login.ts`: Quy trình đăng nhập tương tác kèm bắt token JWT từ API Anime47.
  - `client.ts`: Header building, API endpoint resolver, authenticated HTTP client.
  - `lists.ts`: Lấy danh sách đang xem, bookmark, lịch sử từ Anime47 REST API.
  - `stream-interceptor.ts`: Headless Playwright interceptor phục vụ luồng trích xuất video yêu cầu cookie/JWPlayer.
- **`auth-service.ts`**: Mặt tiền facade mỏng (< 50 dòng) re-export toàn bộ hàm công khai, bảo đảm 100% tương thích ngược với CLI và các module gọi ngoài.

### 2.6. Electron Player Security & Policies (`player-policy.ts` & `player-main.js`)
- **Tách biệt Policy**:
  - `player-policy.ts`: Module độc lập, có thể test offline, không phụ thuộc vào runtime Electron.
  - Cung cấp:
    - Hostname exact & suffix matching (`hostMatches`).
    - Phân vùng host: `isProviderHost`, `isStreamHost`, `isPlaybackHost`.
    - Payload sanitization & schema validation (`parseStreamPayload`).
    - Adblock filter rules.
- **Runtime Sandboxing**:
  - Renderer webview chỉ được phép tải các URL thỏa mãn `isPlaybackHost(url)`.
  - Toàn bộ request mạng bên trong player được kiểm tra qua `isAdUrl` để drop kết nối quảng cáo, popup và tracker.
  - Trạng thái `debugMode` là opt-in: `dom-dump.html` và Eruda developer console chỉ được ghi và tiêm vào khi người dùng chủ động bật trong menu Cài đặt.

### 2.7. Storage & Security Architecture (`storage.ts`)
- **Mã hóa có xác thực (Authenticated Encryption)**:
  - Toàn bộ session tài khoản người dùng được mã hóa bằng thuật toán **AES-256-GCM**.
  - Mỗi bản mã chứa IV ngẫu nhiên (12 bytes), Auth Tag xác thực tính toàn vẹn (16 bytes), và ciphertext.
  - **Chống tấn công hạ cấp (Downgrade attack prevention)**: Tuyệt đối từ chối tiền tố `plain:` không hợp lệ và phát hiện mọi sửa đổi trái phép trên ciphertext.
- **Vị trí lưu trữ độc lập**:
  - Dữ liệu runtime lưu trữ tại thư mục home người dùng (`~/.nekostream-cli/`), hoàn toàn tách rời khỏi mã nguồn repo và npm package.
  - Bao gồm: `settings.json`, `history.json`, `auth-sessions.json`.

---

## 3. Hệ thống kiểm thử & Chất lượng (Quality Gates)

Codebase được bảo vệ bởi cổng kiểm thử duy nhất:
```bash
npm run check
```
Bao gồm:
1. **ESLint**: Kiểm tra style, quy chuẩn biến và không cho phép bất kỳ warning nào (`--max-warnings 0`).
2. **TypeScript**: `tsc --noEmit` kiểm tra type safety nghiêm ngặt (strict mode).
3. **6 Offline Test Suites**:
   - `checks/search-check.mts`: Kiểm tra thuật toán xếp hạng, tìm kiếm và deduplicate kết quả.
   - `checks/parser-check.mts`: Kiểm tra độ tương thích cấu trúc của tất cả parser HTML fixture, mock mạng hoàn toàn để đảm bảo test 100% offline.
   - `checks/domain-check.mts`: Kiểm tra domain resolver, thứ tự ưu tiên domain, cache resilience và fallback.
   - `checks/storage-check.mts`: Kiểm tra mã hóa AES-256-GCM, phát hiện giả mạo dữ liệu và từ chối hạ cấp ciphertext.
   - `checks/scraping-check.mts`: Kiểm tra error taxonomy, decoding HTML, adblock policies, throttle và backoff.
   - `checks/player-check.mts`: Kiểm tra phân giải host, cô lập môi trường phát, xác thực payload và adblock rules.
4. **Clean Build**: Xóa artifact cũ trong `dist/` và biên dịch TypeScript sạch sẽ.
5. **Package Check (`npm run pack:check`)**: Kiểm tra tarball npm đảm bảo không lọt file rác, artifact dev, hay thiếu hụt các asset runtime thiết yếu (như `webview-preload.js`, `isolate.js`, `player.html`).

