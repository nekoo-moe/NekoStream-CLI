# Windows native player client

The packaged Windows player uses the sandbox topology supported by CEF 154 and
the pinned `cef-rs` bundler:

```text
player/
  nekostream-player.exe           # verified CEF Release/bootstrap.exe
  nekostream-player.dll           # Rust nekostream_player.dll, renamed
  nekostream-player.exe.manifest
  libcef.dll
  ... CEF resources and locales
```

`bootstrap.exe` initializes the Chromium sandbox before loading the Rust client
DLL. Its `RunWinMain` entry point passes bootstrap-owned sandbox information to
both `cef_execute_process` and `cef_initialize`. The opaque pointer remains owned
by the bootstrap; Rust neither dereferences nor frees it. The old direct Rust
EXE entry refuses to initialize CEF with a null Windows sandbox pointer.

Build on Windows after setting `CEF_PATH` to the pinned distribution:

```powershell
cargo build --release --locked --bin nekostream
cargo build --release --locked -p nekostream-player-windows
cargo xtask package --cef-dir $env:CEF_PATH --cef-archive $env:NEKOSTREAM_CEF_ARCHIVE
```

`cargo xtask package` combines the verified upstream bootstrap with
`target/release/nekostream_player.dll`. Do not launch the DLL directly or replace
the bootstrap with the raw `nekostream-player.exe` Cargo binary.

The native acceptance workflow tests this extracted package using a generated
95-second H.264/AAC fixture and nested cross-origin iframe. Passing those tests
does not establish sandbox effectiveness, live provider playback or release
readiness; `rust/cef-bundle.json` keeps those gates separate.

Primary contracts used by this implementation:

- [CEF 154 sandbox and five-argument bootstrap entry](https://github.com/chromiumembedded/cef/blob/14c5a08/include/cef_sandbox_win.h)
- [CEF 154 application bootstrap example](https://github.com/chromiumembedded/cef/blob/14c5a08/tests/cefsimple/cefsimple_win.cc)
- [Pinned cef-rs Windows bundler](https://github.com/tauri-apps/cef-rs/blob/2861f6991fae3ee31f877891382adcbc9b9f0953/cef/src/build_util/win/mod.rs)
