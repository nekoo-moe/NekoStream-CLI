# Linux native renderer sandbox and observed process lifecycle

Measured at **2026-11-28T09:32:10+00:00** on Linux x86_64 (kernel `7.0.0-44-generic`).

**Result: passed for this synthetic direct-media debug-helper run.** The fixture exercised native Rust/CEF playback and a trusted player close. Independent OS measurements established effective renderer confinement; all 11 observed descendant identities had disappeared after the harness exited and a 5856 ms settling period.

This report covers one Linux local H.264/AAC fixture. It does not complete real AnimeVietsub, authenticated Anime47, Windows, physical audio output, visible subtitle pixels, or optimized release-package acceptance.

## Measured artifacts and launch

- Harness test: `native_fixture_direct`, invoked directly from its existing compiled Rust integration-test executable with the ignored-test and exact-test options. Cargo and source files were not changed.
- Harness SHA-256: `9d0f38e1824b8d27b2c0607a5b66531ee3ec54823d708cb6213922768df24493`.
- Native debug helper SHA-256: `efac059234d9a8ec2832b8b88547c8aaef3cb1112f6b6ebff5098b3ffc6e610e`. The helper hash was unchanged after measurement.
- CEF bundle: `cef_binary_154.0.34+g14c5a08+chromium-154.0.8037.98_linux64_minimal`.
- Fixture input: a local long H.264/AAC MP4; the media harness served it with Range support and VTT captions.
- `CHROME_DEVEL_SANDBOX` and `NEKOSTREAM_NATIVE_NO_SANDBOX_DIAGNOSTIC` were absent from the launched harness environment.
- No `--no-sandbox` switch was observed anywhere in the owned process tree. Neither identified renderer had a sandbox-disabling switch.
- The synthetic fixture retained its documented `LocalNetworkAccessChecks` exception. This is separate from process sandboxing and is not a live-provider acceptance setting.
- Media report: `target/linux-sandbox-fixture.json`; durable companion measurements: `rust/research/native-linux-sandbox.json`.

## Renderer confinement measured from the operating system

The monitor discovered processes only through child lists belonging to the launched harness, its observed descendants, and their threads. It matched Chromium `SystemInfo.getProcessInfo` OS PIDs to that owned descendant set. This avoids guessing renderer identity from inherited zygote command-line contents. The monitor made 37 successful process-info queries and matched 7 descendant identities. Endpoint requests during startup produced an unavailable-endpoint category; successful later queries supplied renderer identity.

| Measurement | Harness baseline | Renderer process-8 | Renderer process-9 |
| --- | --- | --- | --- |
| Chromium process type | test harness | renderer | renderer |
| Successful renderer role correlations | n/a | 36 | 36 |
| Dominant steady status samples | n/a | 36 | 31 |
| `NoNewPrivs` | 1 | 1 | 1 |
| `Seccomp` | 0 | 2 (filter mode) | 2 (filter mode) |
| `Seccomp_filters` | 0 | 1 | 1 |
| Effective capability mask | zero | zero | zero |
| PID namespace depth | 1 | 3 | 3 |
| User namespace relative to harness | baseline | different | different |
| PID namespace relative to harness | baseline | different | different |
| Network namespace relative to harness | baseline | different | different |
| Mount / IPC / UTS / cgroup namespace | baseline | same | same |

The harness already inherited `NoNewPrivs=1`; that flag alone would be insufficient proof. The additional seccomp filter and separate user, PID and network namespaces supply independent evidence of renderer sandboxing. The monitor read `/proc/<pid>/status` and namespace symlinks repeatedly, recording state changes and sample counts in the JSON. Zero capabilities refers to `CapEff` in the observed renderer status.

Some non-renderer processes retained unsandboxed status, and an observed zygote carried `--no-zygote-sandbox`. Those observations are retained in the JSON. The claim is specifically effective renderer confinement, not universal confinement of the browser, GPU and every utility process. No `--no-sandbox` launch was used.

## Media and trusted-close evidence

The media harness returned exit code **0**, reported `passed=true`, and completed in **7405 ms**. Its successful checks included decoded/presented video and decoded audio bytes, stable pause, forward seek of at least 35 seconds and resume, backward seek and resume, subtitle track/cues and showing active cue, trusted shell-close request, and clean helper exit. The companion report retains the actual media counters.

The process monitor sampled 84 times, targeting 120 ms intervals. It retained PID plus kernel start-time identity privately to prevent PID-reuse confusion, tracked known descendants even after possible reparenting, and checked all observed identities through the settling period. **No observed descendant remained**, including zombies, and no forced cleanup was required. The helper exited following the harness's trusted close rather than a monitoring timeout.

## Reproduction method and limits

1. Use the already compiled `native_player` integration-test executable and the debug helper with the hashes above. Set the fixture MP4 path, helper path, CEF bundle path, and a dedicated sanitized report path through the documented harness environment variables. Unset both sandbox override variables named above.
2. Launch only `native_fixture_direct` with a new process group and no input. Poll the harness and observed descendant thread child lists. Keep process identity, debug port, command-line inspection and CDP process IDs only in memory.
3. Query the owned helper's loopback browser debugging endpoint for `SystemInfo.getProcessInfo`; correlate renderer IDs only when they already belong to the observed descendant tree. Record safe process-role categories and sandbox-switch booleans/categories rather than command lines.
4. For each observed identity, sample `NoNewPrivs`, `Seccomp`, `Seccomp_filters`, `CapEff`, `NSpid` depth, process state and namespace equality relative to the harness. Use repeated non-zombie renderer states for confinement checks.
5. Allow the acceptance harness to request its trusted close. Require a successful fixture report and helper exit, then verify that every observed descendant identity disappears after at least five seconds. Do not replace close with a kill and call it a pass.

The runtime monitor used for this run is `target/linux-sandbox-monitor.py` (a local generated test artifact). The saved JSON and this method description contain no raw command lines, process IDs, debug endpoint identifiers, signed URLs, cookies, tokens, provider session data, environment values or usernames.

Limits: repeated `/proc` sampling can miss a process born and reparented entirely between observations. The leak conclusion therefore applies to all observed descendant identities. These measurements establish active confinement, not an audit of seccomp policy or proof of exploit resistance. The native media report's `sandboxEffectivenessVerified` remains false because the independent OS evidence lives in this companion report. Optimized package equivalence still requires running the packaged helper, and the complete release acceptance matrix remains separate.
