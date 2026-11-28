# Kiểm thử Rust CLI và player iframe

`main` chạy nghiệp vụ trong Rust. Node/npm chỉ hỗ trợ lint, build policy và kiểm
tra player Electron iframe; chúng không cung cấp CLI npm.

| Lệnh hoặc suite | Nội dung |
|---|---|
| `npm run check --prefix player` | ESLint, TypeScript policy check, player payload/context/proxy checks, build policy assets |
| `cargo fmt --check; cargo clippy --locked --all-targets -- -D warnings; cargo test --locked` | rustfmt, clippy với warnings là lỗi, Rust unit/integration/CLI/transport tests |
| `cargo test --test anime47` | Anime47 catalog, metadata, episode/server mapping, iframe auth và token refresh |
| `node scripts/test-native-package.mjs` | Native archive chạy ngoài checkout, player discovery, local-provider parsing và iframe handoff |

Rust Anything harnesses, recordings, differential results và gate evidence nằm
trong `rust/*-rs`. `src/compat` chứa các Rust snapshot được gate; lệnh
`node scripts/sync-rust-ports.mjs --check` xác nhận chúng trùng khớp harness.

## Browser và playback opt-in

```sh
NEKOSTREAM_TEST_BROWSER=1 NEKOSTREAM_CHROMIUM=/path/to/chrome \
cargo test --locked --test transport_contract

node player/scripts/test-iframe-player.mjs

NEKOSTREAM_TEST_LIVE=1 NEKOSTREAM_CHROMIUM=/path/to/chrome \
cargo test --locked --test transport_contract live_animevietsub_smoke -- --nocapture

NEKOSTREAM_TEST_LIVE_PLAYER=1 NEKOSTREAM_CHROMIUM=/path/to/chrome \
node player/scripts/test-live-iframe-player.mjs
```

Synthetic Electron tests cover HDX/DU iframe playback, direct ArtPlayer paths,
video/audio, pause, seek, resume and shutdown. They require Electron and a display
server (or `xvfb-run`). Live tests are opt-in and should use isolated data
directories; reports must not contain credentials, cookies or signed media URLs.

## Packaging

`node scripts/package-rust.mjs` creates a native archive containing the Rust binary and
the retained iframe player assets. `scripts/test-native-package.mjs` checks an
archive outside the checkout. Electron and Chromium remain external runtimes.
The release workflow, not a successful local build alone, produces the
platform-specific GitHub Release assets.

## Measurement

The persisted results in `rust/research/` distinguish fixture, local-browser,
provider-live and media-playback measurements. Do not treat a local fixture or
one live sample as a general claim about provider speed or long-duration
playback.

`node scripts/test-linux-installer.mjs` kiểm cài mới và nâng cấp global command bằng release server local; `node scripts/sync-rust-ports.mjs --check` xác minh snapshot Rust khớp các harness migration.

Trên Windows CI, `node scripts/test-windows-installer.mjs` dùng binary release thật và ZIP local để kiểm cài mới/nâng cấp, global command, đường dẫn Unicode và tải gh đã đăng nhập; User PATH được khôi phục sau test.
