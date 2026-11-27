# Kiểm thử CLI và trình phát iframe

Hai quality gates bổ sung nhau: `npm run check` kiểm reference TypeScript và player; `npm run check:rust` kiểm app Rust. Test web/standalone desktop/watch party đã xóa cùng những tính năng đó.

| Lệnh/suite | Nội dung |
|---|---|
| npm run check | ESLint0warning, strict typecheck, reference offline suites, standalone policy build, npm package allowlist |
| checks/search-check.mts, parser-check.mts | Search và HTML parser reference fixtures |
| checks/domain-check.mts, storage-check.mts, scraping-check.mts | Domain identity, crypto/settings/history, HTTP errors/pacing/policy |
| checks/player-check.mts | Payload/host/header/localStorage policy |
| checks/player-context-check.mjs | Private session snapshot, legacy crypto independence |
| checks/player-proxy-check.mjs | Range206, forwarded headers, HLS rewriting, redirect rejection |
| npm run check:rust | Gated-source snapshot equality, fmt, clippy-Dwarnings, Rust unit/integration tests |
| rust/app/tests/cli_contract.rs | Actual binary + local provider, JSON/error contracts, isolated storage/auth, fake child context/privacy/history |
| rust/app/tests/transport_contract.rs | Local HTTP coalescing/cache/atomic pacing/body deadlines/cancel, provider AJAX, iframe DTO, pagination |
| npm run test:search-native | Existing optional TypeScript→Rust ranking adapter |
| Rust Anything app replay | Original process recordings: stdout/stderr/exit, business fallback count |

Rust Anything harnesses under `rust/*-rs` retain original recordings, differential results and gate evidence. App uses exact gated Rust source snapshots in `rust/app/src/compat`; `node scripts/sync-rust-ports.mjs --check` rejects drift. After an intentional unit change, record/diff/gate that unit, sync snapshots, and test app again.

## Browser và playback opt-in

```sh
NEKOSTREAM_TEST_BROWSER=1 NEKOSTREAM_CHROMIUM=/path/to/chrome \
cargo test --locked --manifest-path rust/app/Cargo.toml --test transport_contract

node scripts/test-iframe-player.mjs

NEKOSTREAM_TEST_LIVE=1 NEKOSTREAM_CHROMIUM=/path/to/chrome \
cargo test --locked --manifest-path rust/app/Cargo.toml --test transport_contract live_animevietsub_smoke -- --nocapture

NEKOSTREAM_TEST_LIVE_PLAYER=1 NEKOSTREAM_CHROMIUM=/path/to/chrome \
node scripts/test-live-iframe-player.mjs
```

Synthetic Electron test generates VP8/Opus locally and checks HDX/DU iframe and direct Artplayer paths, video/audio decoding, pause, seek, resume and exit. The direct branch also verifies no-subtitle startup, visible media errors and successful Retry; all branches check window controls remain inside the viewport. Requires Electron and DISPLAY or xvfb-run, plus Playwright Chromium to generate media. The AVS live test uses temporary data without account credentials; reports omit signed media URLs/cookies. The separate Anime47 live test below explicitly uses a saved login. A passing synthetic test does not establish remote video availability.

## Hiệu năng

```sh
NEKOSTREAM_BENCH_BROWSER=1 NEKOSTREAM_BENCH_SAMPLES=31 \
NEKOSTREAM_CHROMIUM=/path/to/chrome \
cargo test --locked --manifest-path rust/app/Cargo.toml --test transport_contract browser_reference_benchmark -- --nocapture
```

Compare original Playwright lifecycle and reused native CDP on identical local HTML/browser, isolate data directories, verify document/ancillary requests and output hash. Separate cold from warm samples. This measures browser transport lifecycle, not real network, full catalog or media decoding. See [methodology](rust/research/transport-performance.md) and persisted JSON. Parser baseline/profile and bridge-inclusive parser benchmark are separate measurements.

## Packaging

Build release binary/policy, run `package:rust`, unpack outside checkout and smoke doctor + provider commands/player discovery. Native archive must contain no `dist/`/Node CLI and no local website/desktop artifacts. Electron and Chromium are explicit external runtimes. Local Linux evidence and CI configuration are distinct from actual Windows acceptance.


## Kiểm tra mở rộng Anime47 và UI

- `cargo test --manifest-path rust/app/Cargo.toml --test anime47`: phiên synthetic, metadata đầy đủ, episode URLs, iframe/localStorage/sessionStorage, private-mode exit path và refresh-token persistence.
- `rust-anything gate rust/parsers-rs`: corpus Anime472357cases; không sửa recordings để ép parity. `sync-rust-ports.mjs --check` kiểm snapshot production.
- `xvfb-run -a env NEKOSTREAM_TEST_BROWSER=1 NEKOSTREAM_TEST_BROWSER_HEADED=1 cargo test --manifest-path rust/app/Cargo.toml browser:: -- --nocapture` bật Chrome thật và synthetic headed login. Live preview opt-in riêng bằng `NEKOSTREAM_TEST_BROWSER_LIVE_LOGIN=https://animevietsub.zone/account/login/`; không nhập credentials. Tests mặc định không thực hiện remote login hay đọc phiên người dùng.
- `NEKOSTREAM_TEST_ANIME47_PLAYER=1 node scripts/test-iframe-player.mjs` bật authenticated local Anime47 Rust-watch → Electron decode; đây là local fixture, không chứng minh tài khoản remote Anime47.
- Evidence PTY theme/resize/filter/NO_COLOR: `rust/research/terminal-ui/smoke.json`; ảnh render từ frame ANSI đã capture. Native login screenshot dùng profile cô lập, không nhập credentials.
- API Anime47 hiện private cho detail/episodes khi anonymous; cần `nekostream --provider anime47 auth login` để thử remote playback. Không biến lỗi authentication thành metadata/video giả.

### Anime47 remote playback với phiên đã đăng nhập

```sh
NEKOSTREAM_TEST_ANIME47_LIVE=1 node scripts/test-anime47-live-player.mjs
# Lặp lại với phim/tập cụ thể:
NEKOSTREAM_TEST_ANIME47_LIVE=1 NEKOSTREAM_TEST_QUERY='Tongari Boushi no Atelier' \
NEKOSTREAM_TEST_EPISODE=2 node scripts/test-anime47-live-player.mjs
```

Chỉ chạy opt-in khi được phép dùng tài khoản đã lưu. Script sao chép riêng entry Anime47 còn mã hóa vào data-dir tạm; không sửa phiên, settings hay history gốc. Nó chạy Rust `watch` thật, quan sát frame/audio/time tăng, phụ đề có cue, rồi pause/seek/resume/close và history trong data-dir tạm. Không xuất JWT, cookie hoặc URL media ký số. `NEKOSTREAM_TEST_AUTH_DATA_DIR` chọn thư mục chứa phiên nguồn, `NEKOSTREAM_RUST_BINARY` chọn binary, `NEKOSTREAM_TEST_PLAYER_DIR` chọn assets và `NEKOSTREAM_LIVE_REPORT` chọn report. Cần Electron và xvfb-run trên Linux.

Material 3 player QA: `rust/research/player-material3-ui.json` ghi kiểm tra nhiều kích thước, contrast, target, keyboard focus và reduced motion; screenshot trong `rust/research/player-material3/`.

`node --import tsx checks/player-proxy-check.mjs` kiểm referrer policy của Electron và fixture FE có PNG dài trước MPEG-TS. Chỉ bỏ PNG khi chunk/IEND hợp lệ và tất cả packet TS thẳng hàng; kiểm cả dữ liệu hỏng, ảnh thường, CDN ngoài phạm vi, Range/HEAD, redirect và headers sau biến đổi. Phát thật bằng bản đóng gói đã kiểm trên FE và NF; bằng chứng nằm trong `rust/research/anime47-live-packaged-fe.json` và `anime47-live-packaged-nf.json`.
