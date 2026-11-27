# Kiểm thử Rust CLI và player iframe

`main` chạy nghiệp vụ trong Rust. Node/npm chỉ hỗ trợ lint, build policy và kiểm
tra player Electron iframe; chúng không cung cấp CLI npm.

| Lệnh hoặc suite | Nội dung |
|---|---|
| `npm run check` | ESLint, TypeScript policy check, player payload/context/proxy checks, build policy assets |
| `npm run check:rust` | Rust Anything source snapshot check, rustfmt, clippy với warnings là lỗi, Rust unit/integration/CLI/transport tests |
| `cargo test --manifest-path rust/app/Cargo.toml --test anime47` | Anime47 catalog, metadata, episode/server mapping, iframe auth và token refresh |
| `node scripts/test-native-package.mjs` | Native archive chạy ngoài checkout, player discovery, local-provider parsing và iframe handoff |

Rust Anything harnesses, recordings, differential results và gate evidence nằm
trong `rust/*-rs`. `rust/app/src/compat` chứa các Rust snapshot được gate; lệnh
`node scripts/sync-rust-ports.mjs --check` xác nhận chúng trùng khớp harness.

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

Synthetic Electron tests cover HDX/DU iframe playback, direct ArtPlayer paths,
video/audio, pause, seek, resume and shutdown. They require Electron and a display
server (or `xvfb-run`). Live tests are opt-in and should use isolated data
directories; reports must not contain credentials, cookies or signed media URLs.

## Packaging

`npm run package:rust` creates a native archive containing the Rust binary and
the retained iframe player assets. `scripts/test-native-package.mjs` checks an
archive outside the checkout. Electron and Chromium remain external runtimes.
The release workflow, not a successful local build alone, produces the
platform-specific GitHub Release assets.

## Measurement

The persisted results in `rust/research/` distinguish fixture, local-browser,
provider-live and media-playback measurements. Do not treat a local fixture or
one live sample as a general claim about provider speed or long-duration
playback.
