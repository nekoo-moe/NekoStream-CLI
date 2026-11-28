# Player policy verification — 2026-11-28

Verified the in-progress checkout rooted at commit `10a94a7ace7729fdb4a50410c1472f1877844c39` on Linux. This report records fresh tool results; it does not establish Windows/Linux real-provider playback acceptance or completion of the Electron replacement.

## RustAnything gates

Ran `mcp__rust_anything__gate` separately for each existing crate, without changing the recordings or production behavior.

| Crate | Gate | Recorded behavior |
| --- | --- | --- |
| `rust/player-policy-rs` | **Passed**, all 14 checks | **1912/1912 match** |
| `rust/player-adblock-rs` | **Passed**, all 14 checks | **1062/1062 match** |

Both gates passed formatting, Clippy without warnings, Cargo tests, lockfile consistency, implementation/size/literal/test-preservation/error-case/panic checks, build, API exports and recorded behavior. The generated bindings contain three unsafe uses per crate, each with a `// SAFETY:` comment; the handwritten wrapper files forbid unsafe code. Gate's test-preservation scan reports zero tests/assertions in those wrapper files. Their Cargo tests also compile the production modules included through `#[path]`.

The policy API exports are `hostnameOf`, `isAnime47ApiUrl`, `hostMatches`, `isProviderHost`, `isStreamHost`, `isPlaybackHost`, `parseMediaProxyUrl` and `parseStreamPayload`. The adblock API exports are `isIntrusiveAdHost` and `isAdUrl`. These wrappers exercise the production `src/player/policy.rs` and `src/player/adblock.rs`; they are developer verification artifacts, not the production playback runtime. No benchmark was run and no speedup is claimed.

## Existing GitHub Actions result

The latest `rust-cli.yml` run for `10a94a7` is [run 46111229668](https://github.com/nekoo-moe/NekoStream-CLI/actions/runs/46111229668), completed on 2026-11-28 with **failure** overall.

- Ubuntu succeeded, including release build, installer/package checks and artifact upload.
- Windows passed source snapshot checking, formatting and Clippy. Its 36 library tests, all four updater binary tests, four Anime47 integration tests and recorded app cases passed. The updater archive fixture therefore did not reproduce its previous stack failure in this run.
- Windows failed `executable_browse_scrape_and_iframe_resolution` in `tests/cli_contract.rs:166`: the CLI reported a runtime request error for `http://127.0.0.1:52205/danh-sach/phim-moi-cap-nhat/`. The other four tests in that executable-contract suite passed. The step exited 101; Windows release build, installer/global-command checks, packaging and artifact upload were skipped.

This result proves neither a Windows release build nor real Windows playback. No release/tag was created by this verification.

## Loopback fixture correction

`Origin` makes its listening socket nonblocking to allow shutdown polling, but previously read accepted sockets synchronously and treated **every** read error as EOF with `unwrap_or(0)`. Winsock's accepted socket inherits the listener's properties, so an accepted socket can report `WouldBlock` before the client has written its request. The fixture could then send a response to an incomplete request and close the connection. This is a concrete portability defect consistent with the Windows-only CI failure. Microsoft's [accept documentation](https://learn.microsoft.com/en-us/windows/win32/api/winsock2/nf-winsock2-accept) describes the inherited properties.

Updated `tests/cli_contract.rs` to explicitly restore blocking mode on each accepted socket, retain the three-second read deadline and surface request-read failures. Request assertions, provider fixtures and production transport remain intact. The listener is bound before its worker starts, so a separate startup sleep is unnecessary. No proxy bypass or retry was added.

A local socket experiment explicitly forced the accepted socket into nonblocking mode, waited for acceptance before sending the HTTP request, and observed the original reader produce `b''`; restoring blocking mode received the complete request. This demonstrates the fixture defect but is not a Windows execution. A Windows CI rerun is still required to confirm the platform result.

## Local root checks

| Command | Observed result |
| --- | --- |
| `cargo test --lib --locked` | Initial run: **53 passed, 1 failed**. `player::state::tests::remote_frames_and_extra_privileges_cannot_control_native_window` found that a close command carrying an extra `shell` field was accepted; reported to the owner of the in-progress state implementation. |
| `cargo clippy --lib --locked -- -D warnings` | **Passed**. |
| `cargo test --test cli_contract --locked` after fixture correction | **7 passed, 0 failed** on Linux. |
| `cargo fmt --check` | Initial run found formatting differences in other agents' in-progress CEF/assets/context/state files. No fixture formatting difference was reported; those production files were not modified by this verification. |

The initial library/fmt results above describe a concurrently edited working tree. Final whole-project checks must be run after the remaining edits settle.
