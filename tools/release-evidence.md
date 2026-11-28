# Native release evidence index

`cargo xtask verify-release` requires both reviewed acceptance flags in
`rust/cef-bundle.json` **and** the digest-bound evidence index below. It reads
reports from the checkout, with no network access. Do not generate passing
reports or edit an observed failure to satisfy this gate.

Create `rust/native-release-evidence.json` only after the actual acceptance jobs
pass. Its complete schema is:

```json
{
  "schemaVersion": 1,
  "releaseVersion": "2026.11.3",
  "targets": {
    "linux-x64": {
      "playback": {
        "testedCommit": "FULL_40_CHARACTER_SOURCE_COMMIT",
        "workflowRun": "https://github.com/nekoo-moe/NekoStream-CLI/actions/runs/RUN_ID",
        "reports": {
          "summary": {"path": "rust/research/native-release/linux/ci-summary.json", "sha256": "SHA256_OF_EXACT_FILE_BYTES"},
          "codec": {"path": "rust/research/native-release/linux/cef-codec-runtime.json", "sha256": "..."},
          "direct": {"path": "rust/research/native-release/linux/fixture-direct.json", "sha256": "..."},
          "nested": {"path": "rust/research/native-release/linux/fixture-nested.json", "sha256": "..."},
          "hdx": {"path": "rust/research/native-release/linux/live-animevietsub-hdx.json", "sha256": "..."},
          "du": {"path": "rust/research/native-release/linux/live-animevietsub-du.json", "sha256": "..."},
          "nf": {"path": "rust/research/native-release/linux/live-anime47-nf.json", "sha256": "..."},
          "fe": {"path": "rust/research/native-release/linux/live-anime47-fe.json", "sha256": "..."}
        }
      },
      "update": {
        "testedCommit": "FULL_40_CHARACTER_CURRENT_SOURCE_COMMIT",
        "workflowRun": "https://github.com/nekoo-moe/NekoStream-CLI/actions/runs/RUN_ID",
        "report": {"path": "rust/research/native-release/linux/native-update-linux-x64.json", "sha256": "..."}
      }
    },
    "win32-x64": {"playback": "SAME_PLAYBACK_OBJECT_FOR_WINDOWS_REPORTS", "update": "SAME_UPDATE_OBJECT_FOR_WINDOWS_REPORT"}
  }
}
```

The abbreviated Windows and digest placeholders above are documentation, not a
valid index. Both targets require all eight playback report keys and a separate
actual-package updater report. Paths must be regular JSON files under
`rust/research/native-release/` without symlinks or traversal. Hash exact artifact
bytes before any reformatting; UTF-8 BOMs are accepted for JSON parsing.

The playback CI summary binds platform/source commit and successful package,
fixture, direct/nested and installer/updater prerequisites. Codec evidence must
identify the pinned CEF archive and actual native decoder. Playback reports must
prove fresh provider identity, HLS or cross-origin iframe source, advancing time,
video and audio counters, stable pause, forward 35-second seek, backward seek at
least 10 seconds, both resumes, required subtitle cues and trusted clean close.
Anime47 reports must also record `authenticatedSessionUsed: true`; a public or
whole-page stream does not establish the authenticated NF/FE contract.
Renderer properties are independently checked on each observed renderer against
the browser baseline. An empty asynchronous startup sample is permitted only
when the closing sample contains verified renderers. Observed process creation
identities must all have exited.

Updater evidence may come from a separate run and source commit. It must identify
this release version, distinct immutable old/current sources and archive hashes,
actual older-version install, update detection, checksum rejection, apply,
successful restart, global launcher, runtime and exact state preservation on a
fresh runner. Controlled restart-failure rollback tests remain separate evidence;
this index does not claim that an actual package was forced to fail after switch.

Digest validation prevents report substitution after review; it is not a digital
signature or proof that manually authored files came from CI. Review the linked
workflow run, artifact provenance and source changes before committing the index.
The index does not claim physical speaker output, subtitle pixels, an independently
reproduced CEF build or long-term reliability of external providers. Publisher
codec flags and checksums, and actual decode acceptance, do not justify changing
`buildFlagsVerifiedByProject` to true.
