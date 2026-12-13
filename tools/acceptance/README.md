# Actual native package update acceptance

The GitHub acceptance workflows have been removed. This optional local harness
checks two genuine native packages built from different source revisions. Use a
lower Cargo version for the previous package and a higher one for the current
package; never change a manifest to disguise a binary's version.

The Python standard-library harness installs the old package with the actual
installer, outside the checkout and with a new home directory. It checks the
real old CLI's update detection and SHA-256 rejection, then runs its actual
download/apply/restart path to the new CLI. It checks the selected global
launcher, new version, packaged runtime, and provider/data directory.

For previous versions before `2026.12.6`, the harness seeds the legacy settings,
history, and encrypted-session JSON files that the old CLI reads. The current
package must migrate them into `nekostream.db`; Python's standard-library
`sqlite3` verifies settings/history and the opaque session row were preserved,
and checks that all three imported legacy files were removed after migration.
The current package must be at least `2026.12.6` for this migration scenario.
For previous versions `2026.12.6` or newer, the harness seeds the current SQLite
schema and verifies that state survives the update. In either scenario, the
synthetic Anime47 session is deliberately undecryptable and `auth status` must
remain unauthenticated before and after the update. No real account or session
is used.

The updater UI acceptance uses the same SQLite schema and user-state fixtures
for successful, piped, JSON and checksum-failure runs. It reads the settings,
history and opaque session rows back from SQLite after each updater process.

Reports include source commits, versions, archive hashes and booleans. They omit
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
separate artifact directories. Create `acceptance-build.json`
with `schemaVersion`, `version`, `commit`, `target`, and `role`. Run:

```sh
python3 tools/acceptance/native_update.py \
  --previous /absolute/path/previous-artifacts \
  --current /absolute/path/current-artifacts \
  --target linux-x64 \
  --report /absolute/path/native-update-linux-x64.json
```

Use `win32-x64` on Windows. Local runs preserve `cleanMachineVerified: false`; they do not claim
validation on a fresh GitHub-hosted runner.
