# Actual native package update acceptance

Run the **Native package update acceptance** workflow before tagging a release.
For the first native version transition, use previous source `2354590`
(`2026.11.2`) and the committed current source (`2026.11.3`). The workflow
resolves immutable commit IDs and rejects equal or decreasing Cargo versions.
It builds both genuine source versions, including the native helper and pinned
CEF bundle, on Linux and Windows. It never changes a manifest to disguise a
binary's version.

A second, fresh runner for each OS downloads the two complete archives. The
Python standard-library harness installs the old package with the actual
installer, outside the checkout and with a new home directory. It checks the
real old CLI's update detection and SHA-256 rejection, then runs its actual
download/apply/restart path to the new CLI. It checks the selected global
launcher, new version, packaged runtime, provider/data directory, and exact
history/session/settings fixture bytes. No real account or session is used.

`native-update-acceptance-<target>` contains the sanitized JSON report. Reports
include source commits, versions, archive hashes and booleans. They omit
filesystem paths, endpoint URLs, environment values and subprocess output.
Failed runs retain `passed: false` and the checks completed before failure.

The actual-package test does not force a failure between launcher selection and
restart. That rollback path remains independently exercised by
`tests/update.rs` using a controlled failing child, and by the updater's
selection/spawn-failure unit tests. The report keeps
`postSwitchFailureRollbackVerified: false` to preserve that distinction. A
successful actual-package report is update/install evidence, not browser,
codec, sandbox or live-provider playback acceptance.

To reproduce locally after building both source revisions, place each complete
archive, its `.sha256`, `install.sh`, `install.ps1` and a build manifest into
separate artifact directories. The workflow creates `acceptance-build.json`
with `schemaVersion`, `version`, `commit`, `target`, and `role`. Run:

```sh
python3 tools/acceptance/native_update.py \
  --previous /absolute/path/previous-artifacts \
  --current /absolute/path/current-artifacts \
  --target linux-x64 \
  --report /absolute/path/native-update-linux-x64.json
```

Use `win32-x64` on Windows. Local runs preserve `cleanMachineVerified: false`;
only the separate fresh GitHub-hosted acceptance job sets it true after every
check passes.
