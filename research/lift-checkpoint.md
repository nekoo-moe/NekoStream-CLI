# Rust Anything app lift checkpoint

2026-11-27: `app_lift` returned `lifted: true`, no blockers, after resolving isolated-copy inputs and generated routing signatures. App and cli-contract fmt/clippy/tests/unsafe checks passed. trycmd now runs all5original CLI recordings in Cargo tests; replay5/5, business fallback0.0%. The lift removed original.rs, CLI-contract NAPI binding/build/wire files and JS fallback routing. Production app Cargo dependencies contain no NAPI.

Scope: manually implemented Rust business CLI/AnimeVietsub + gated Rust source snapshots, with gated legacy process-contract crate wired through the tool. Parser/storage/ranking retain their independent reference harnesses and gate proofs. This does not claim every async transport/auth behavior was recordable as a pure Rust Anything unit. Local HTTP/CLI tests provide those checks; external player and live auth require separate acceptance.

Tool warnings about settings.json/history.json/auth-sessions.json/home-cache.json refer to mutable user state read relative to Storage.data_dir, not mandatory packaged source assets. Defaults handle missing files; no user credentials are embedded/shipped. HostLinux was checked; no Windows target triple was available locally. Windows workflow alone is not platform acceptance.

After this checkpoint, final app changes require `check:rust` and replay again; native archive/player smoke and live-video evidence are separate.
