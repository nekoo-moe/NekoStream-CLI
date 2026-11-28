//! Committed, digest-bound acceptance required before native publication.
use super::{BundlePin, Result};
use serde::Deserialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    path::{Component, Path},
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Index {
    schema_version: u32,
    release_version: String,
    targets: BTreeMap<String, Evidence>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Evidence {
    playback: Playback,
    update: Update,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Playback {
    tested_commit: String,
    workflow_run: String,
    reports: BTreeMap<String, ReportRef>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Update {
    tested_commit: String,
    workflow_run: String,
    report: ReportRef,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ReportRef {
    path: String,
    sha256: String,
}

fn require(condition: bool, message: &str) -> Result<()> {
    if condition {
        Ok(())
    } else {
        Err(format!("native acceptance evidence: {message}").into())
    }
}
fn hex(value: &str, count: usize) -> bool {
    value.len() == count && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}
fn provenance(commit: &str, run: &str) -> Result<()> {
    let suffix = run.strip_prefix("https://github.com/nekoo-moe/NekoStream-CLI/actions/runs/");
    require(
        hex(commit, 40)
            && suffix.is_some_and(|id| !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit())),
        "expected an immutable source commit and repository Actions run URL",
    )
}
fn read_report(root: &Path, reference: &ReportRef) -> Result<Value> {
    let relative = Path::new(&reference.path);
    require(
        reference.path.starts_with("rust/research/native-release/")
            && relative
                .components()
                .all(|part| matches!(part, Component::Normal(_)))
            && reference.path.ends_with(".json")
            && hex(&reference.sha256, 64),
        "report path or SHA-256 is invalid",
    )?;
    let path = root.join(relative);
    // Check every component: an otherwise safe-looking path must not leave the
    // repository through a symlinked report directory.
    let mut cursor = root.to_path_buf();
    for part in relative.components() {
        cursor.push(part);
        require(
            !fs::symlink_metadata(&cursor)?.file_type().is_symlink(),
            "report path contains a symlink",
        )?;
    }
    let metadata = fs::metadata(&path)?;
    require(
        metadata.is_file() && metadata.len() <= 4 * 1024 * 1024,
        "report is not a bounded regular file",
    )?;
    let bytes = fs::read(path)?;
    require(
        format!("{:x}", Sha256::digest(&bytes)) == reference.sha256.to_ascii_lowercase(),
        "report SHA-256 mismatch",
    )?;
    // PowerShell artifact files can contain a UTF-8 BOM.
    Ok(serde_json::from_slice(
        bytes.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(&bytes),
    )?)
}
fn flags(value: &Value, names: &[&str]) -> bool {
    names.iter().all(|name| value[*name] == true)
}
fn number(value: &Value, name: &str) -> Option<f64> {
    value[name].as_f64().filter(|value| value.is_finite())
}
fn positive(value: &Value, name: &str) -> bool {
    number(value, name).is_some_and(|v| v > 0.)
}
fn authenticated_hls(report: &Value) -> bool {
    report["sourceType"] == "hls"
        && report["authenticatedSessionUsed"] == true
        && positive(report, "advertisedSubtitleTracks")
}
fn delta(before: &Value, after: &Value, name: &str) -> Option<f64> {
    Some(number(after, name)? - number(before, name)?)
}
fn advancing(before: &Value, after: &Value) -> bool {
    after["paused"] == false
        && after["seeking"] == false
        && after["readyState"].as_u64().is_some_and(|v| v >= 2)
        && positive(after, "width")
        && positive(after, "height")
        && after.get("mediaErrorCode").is_some_and(Value::is_null)
        && after["audioCounterAvailable"] == true
        && delta(before, after, "time").is_some_and(|v| v > 0.8)
        && delta(before, after, "audioBytes").is_some_and(|v| v > 0.)
        && (delta(before, after, "decodedFrames").is_some_and(|v| v > 1.)
            || delta(before, after, "presentedFrames").is_some_and(|v| v > 1.))
}
fn differing(child: &Value, root: &Value, field: &str) -> bool {
    child[field]
        .as_str()
        .zip(root[field].as_str())
        .is_some_and(|(child, parent)| !child.is_empty() && !parent.is_empty() && child != parent)
}
fn renderer_sandboxed(renderer: &Value, root: &Value, target: &str) -> bool {
    if target == "linux-x64" {
        renderer["noNewPrivs"] == true
            && renderer["seccompMode"] == 2
            && renderer["effectiveCapabilities"] == 0
            && renderer["seccompFilters"]
                .as_u64()
                .zip(root["seccompFilters"].as_u64())
                .is_some_and(|(child, parent)| child > parent)
            && differing(renderer, root, "pidNamespace")
            && differing(renderer, root, "networkNamespace")
    } else {
        renderer["tokenRestricted"] == true
            && renderer["inJob"] == true
            && renderer["integrityRid"]
                .as_u64()
                .zip(root["integrityRid"].as_u64())
                .is_some_and(|(child, parent)| child <= 4096 && child < parent)
            && renderer["mitigationFlags"].as_u64().is_some_and(|v| v != 0)
    }
}
fn sandbox_sample(probe: &Value, target: &str, allow_empty: bool) -> bool {
    if probe["rootObserved"] != true || !probe["root"].is_object() {
        return false;
    }
    let Some(descendants) = probe["descendants"].as_array() else {
        return false;
    };
    let renderers: Vec<_> = descendants
        .iter()
        .filter(|process| process["renderer"] == true)
        .collect();
    // The initial sample's descendants may include later observations merged
    // for exit tracking. Their renderer properties must still all be valid.
    (allow_empty || !renderers.is_empty())
        && renderers
            .iter()
            .all(|renderer| renderer_sandboxed(renderer, &probe["root"], target))
}
fn playback(
    report: &Value,
    target: &str,
    case: &str,
    provider: Option<(&str, &str)>,
) -> Result<()> {
    let platform = if target == "linux-x64" {
        "linux"
    } else {
        "windows"
    };
    require(
        report["schemaVersion"]
            .as_u64()
            .is_some_and(|version| version >= 2)
            && report["platform"] == platform
            && report["architecture"] == "x86_64"
            && report["runtime"] == "rust-cef"
            && report["case"] == case
            && flags(
                report,
                &["passed", "sandboxRequested", "sandboxEffectivenessVerified"],
            )
            && report["sandboxDisableDiagnostic"] == false
            && report.get("failure").is_some_and(Value::is_null),
        "playback report identity, runtime or acceptance status is invalid",
    )?;
    let checks = &report["checks"];
    require(
        flags(
            checks,
            &[
                "decodedVideoAndAudio",
                "pauseStable",
                "seekForward35Seconds",
                "forwardSeekPreservedPause",
                "resumeAfterForwardSeek",
                "seekBackward",
                "backwardSeekAtLeast10Seconds",
                "backwardSeekPreservedPause",
                "resumeAfterBackwardSeek",
                "trustedShellCloseRequested",
                "cleanExit",
            ],
        ),
        "pause/seek/resume or trusted close assertions did not pass",
    )?;
    require(
        advancing(&report["initial"], &report["playing"])
            && advancing(&report["forwardSeek"], &report["forwardResumed"])
            && advancing(&report["backwardSeek"], &report["backwardResumed"]),
        "media counters do not prove decoded audio/video and advancing time after each resume",
    )?;
    require(
        report["pausedStart"]["paused"] == true
            && report["pausedEnd"]["paused"] == true
            && delta(&report["pausedStart"], &report["pausedEnd"], "time")
                .is_some_and(|v| v.abs() <= 0.15)
            && report["forwardSeek"]["paused"] == true
            && report["backwardSeek"]["paused"] == true
            && delta(&report["pausedEnd"], &report["forwardSeek"], "time")
                .is_some_and(|v| (v - 35.).abs() <= 1.)
            && delta(&report["backwardSeek"], &report["forwardResumed"], "time")
                .is_some_and(|v| v >= 10.)
            && number(report, "backwardSeekSeconds").is_some_and(|v| v >= 10.),
        "observed pause stability or seek distance is insufficient",
    )?;
    require(
        sandbox_sample(&report["processProbe"], target, true)
            && sandbox_sample(&report["closingProcessProbe"], target, false)
            && report["processProbe"]["sampledTreeExitVerified"] == true
            && report["processProbe"]["sampledProcessesRemaining"]
                .as_array()
                .is_some_and(Vec::is_empty),
        "renderer sandbox properties or sampled process-tree cleanup are insufficient",
    )?;
    let subtitles = if let Some((provider, server)) = provider {
        require(
            report["synthetic"] == false
                && report["provider"] == provider
                && report["server"] == server
                && report["freshStreamResolved"] == true
                && report["sessionReadOnly"] == true
                && report["fixtureLocalNetworkChecksDisabled"] == false,
            "live provider identity or fresh stream resolution is invalid",
        )?;
        if provider == "animevietsub" {
            require(
                report["sourceType"] == "iframe"
                    && checks["iframeVideoObserved"] == true
                    && report["initial"]["depth"]
                        .as_u64()
                        .is_some_and(|depth| depth > 0)
                    && report["initial"]["crossOriginParent"] == true,
                "HDX/DU must decode inside a real cross-origin iframe",
            )?;
            false
        } else {
            require(
                authenticated_hls(report),
                "Anime47 must resolve an authenticated HLS stream with advertised subtitles",
            )?;
            true
        }
    } else {
        require(
            report["synthetic"] == true && report["fixtureLocalNetworkChecksDisabled"] == true,
            "fixture report must be explicitly synthetic",
        )?;
        if case == "fixture-nested" {
            require(
                checks["nestedFrameObserved"] == true
                    && report["initial"]["depth"]
                        .as_u64()
                        .is_some_and(|depth| depth >= 3)
                    && report["initial"]["crossOriginParent"] == true,
                "nested fixture must observe cross-origin nested media",
            )?;
        }
        true
    };
    if subtitles {
        require(
            flags(
                checks,
                &[
                    "subtitlesRequired",
                    "subtitleTrackAndCues",
                    "subtitleShowingActiveCue",
                ],
            ) && positive(&report["subtitleObservation"], "cues")
                && positive(&report["subtitleObservation"], "activeCues")
                && positive(&report["subtitleObservation"], "showingTracks"),
            "required subtitles were not loaded and shown with an active cue",
        )?;
    }
    Ok(())
}
fn version(value: &Value) -> Option<[u64; 3]> {
    let parts: Vec<_> = value.as_str()?.split('.').collect();
    if parts.len() != 3
        || parts
            .iter()
            .any(|part| part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()))
    {
        return None;
    }
    Some([
        parts[0].parse().ok()?,
        parts[1].parse().ok()?,
        parts[2].parse().ok()?,
    ])
}
fn update(report: &Value, target: &str, commit: &str, release_version: &str) -> Result<()> {
    require(
        report["schemaVersion"] == 1
            && report["target"] == target
            && report["source"] == "actual-native-package-update"
            && report["passed"] == true
            && report["cleanMachineVerified"] == true
            && report["sourceCommits"]["current"] == commit
            && report["versions"]["current"] == release_version
            && version(&report["versions"]["previous"])
                .zip(version(&report["versions"]["current"]))
                .is_some_and(|(old, new)| old < new)
            && report["sourceCommits"]["previous"]
                .as_str()
                .is_some_and(|old| hex(old, 40) && old != commit)
            && report["archiveSha256"]["previous"]
                .as_str()
                .is_some_and(|hash| hex(hash, 64))
            && report["archiveSha256"]["current"]
                .as_str()
                .is_some_and(|hash| hex(hash, 64))
            && report["archiveSha256"]["previous"] != report["archiveSha256"]["current"],
        "clean-runner update must use two distinct actual source versions and packages",
    )?;
    require(
        flags(
            &report["checks"],
            &[
                "installAndWorkingDirectoryOutsideCheckout",
                "isolatedHomeAndNoCefEnvironment",
                "cleanInstallActualPreviousPackage",
                "realVersionIncreaseDetected",
                "badChecksumPreservedSelection",
                "actualUpdaterApplied",
                "actualUpdatedCliRestartedSuccessfully",
                "globalLauncherUsesCurrentVersion",
                "historySessionSettingsBytesPreserved",
                "providerDataAndPackagedRuntimeAvailable",
                "oldReleaseStillAvailable",
            ],
        ),
        "actual installer/updater/state-preservation checks are incomplete",
    )
}

pub(super) fn verify(root: &Path, pin: &BundlePin, release_version: &str) -> Result<()> {
    let index: Index =
        serde_json::from_slice(&fs::read(root.join("rust/native-release-evidence.json"))?)?;
    require(
        index.schema_version == 1
            && index.release_version == release_version
            && index.targets.len() == 2
            && index.targets.contains_key("linux-x64")
            && index.targets.contains_key("win32-x64"),
        "index must cover this release and both native targets",
    )?;
    for (target, evidence) in index.targets {
        provenance(
            &evidence.playback.tested_commit,
            &evidence.playback.workflow_run,
        )?;
        provenance(
            &evidence.update.tested_commit,
            &evidence.update.workflow_run,
        )?;
        let expected = [
            "summary", "codec", "direct", "nested", "hdx", "du", "nf", "fe",
        ];
        require(
            evidence.playback.reports.len() == expected.len()
                && expected
                    .iter()
                    .all(|name| evidence.playback.reports.contains_key(*name)),
            "playback matrix must contain summary, codec, direct/nested, HDX/DU and NF/FE reports",
        )?;
        let reports: BTreeMap<_, _> = evidence
            .playback
            .reports
            .iter()
            .map(|(name, reference)| {
                let report = read_report(root, reference)
                    .map_err(|error| format!("{target}/{name} ({}): {error}", reference.path))?;
                Ok((name.as_str(), report))
            })
            .collect::<Result<_>>()?;
        let summary = &reports["summary"];
        require(
            summary["commit"] == evidence.playback.tested_commit
                && summary["platform"] == target
                && summary["runtime"] == "rust-cef"
                && summary["source"] == "github-actions-native-fixtures"
                && [
                    "packageOutcome",
                    "fixtureGenerationOutcome",
                    "directOutcome",
                    "nestedOutcome",
                    "installerUpdaterOutcome",
                ]
                .iter()
                .all(|field| summary[*field] == "success"),
            "CI summary source, commit or prerequisite outcomes do not match",
        )?;
        let codec = &reports["codec"];
        let target_pin = pin.targets.get(&target).ok_or("missing CEF target pin")?;
        require(
            codec["schemaVersion"] == 1
                && codec["platform"] == target
                && codec["source"] == "packaged-rust-cef-helper"
                && flags(
                    codec,
                    &[
                        "helperPresent",
                        "cefBinaryPresent",
                        "decodedVideoAndAudio",
                        "provesCefDecoder",
                    ],
                )
                && codec["cefArchiveSha256"] == target_pin.sha256
                && codec["cefBinarySha256"]
                    .as_str()
                    .is_some_and(|hash| hex(hash, 64)),
            "packaged codec runtime evidence does not match the pinned CEF archive",
        )?;
        playback(&reports["direct"], &target, "fixture-direct", None)
            .map_err(|error| format!("{target}/direct: {error}"))?;
        playback(&reports["nested"], &target, "fixture-nested", None)
            .map_err(|error| format!("{target}/nested: {error}"))?;
        for (name, provider, server) in [
            ("hdx", "animevietsub", "HDX"),
            ("du", "animevietsub", "DU"),
            ("nf", "anime47", "NF"),
            ("fe", "anime47", "FE"),
        ] {
            playback(
                &reports[name],
                &target,
                "live-provider",
                Some((provider, server)),
            )
            .map_err(|error| format!("{target}/{name}: {error}"))?;
        }
        let update_report = read_report(root, &evidence.update.report).map_err(|error| {
            format!("{target}/update ({}): {error}", evidence.update.report.path)
        })?;
        update(
            &update_report,
            &target,
            &evidence.update.tested_commit,
            release_version,
        )
        .map_err(|error| format!("{target}/update: {error}"))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn missing_evidence_and_incomplete_platform_index_are_rejected() {
        let root = tempfile::tempdir().unwrap();
        let pin = BundlePin::load().unwrap();
        assert!(verify(root.path(), &pin, env!("CARGO_PKG_VERSION")).is_err());
        fs::create_dir(root.path().join("rust")).unwrap();
        fs::write(
            root.path().join("rust/native-release-evidence.json"),
            serde_json::to_vec(
                &json!({"schemaVersion":1,"releaseVersion":env!("CARGO_PKG_VERSION"),"targets":{}}),
            )
            .unwrap(),
        )
        .unwrap();
        assert!(verify(root.path(), &pin, env!("CARGO_PKG_VERSION")).is_err());
    }
    #[test]
    fn digest_and_report_path_prevent_substitution() {
        let root = tempfile::tempdir().unwrap();
        let directory = root.path().join("rust/research/native-release/linux");
        fs::create_dir_all(&directory).unwrap();
        let path = directory.join("report.json");
        fs::write(&path, b"{}").unwrap();
        let reference = ReportRef {
            path: "rust/research/native-release/linux/report.json".into(),
            sha256: format!("{:x}", Sha256::digest(b"{}")),
        };
        assert!(read_report(root.path(), &reference).is_ok());
        fs::write(&path, b"{\"passed\":true}").unwrap();
        assert!(read_report(root.path(), &reference).is_err());
        assert!(
            read_report(
                root.path(),
                &ReportRef {
                    path: "rust/research/native-release/../outside.json".into(),
                    sha256: reference.sha256
                }
            )
            .is_err()
        );
    }
    #[test]
    fn same_version_relabel_and_local_update_are_rejected() {
        let mut report = json!({"schemaVersion":1,"source":"actual-native-package-update","target":"linux-x64","passed":true,"cleanMachineVerified":true,
            "versions":{"previous":"2026.11.2","current":"2026.11.3"},
            "sourceCommits":{"previous":"b".repeat(40),"current":"a".repeat(40)},
            "archiveSha256":{"previous":"c".repeat(64),"current":"d".repeat(64)},
            "checks":{"installAndWorkingDirectoryOutsideCheckout":true,"isolatedHomeAndNoCefEnvironment":true,"cleanInstallActualPreviousPackage":true,"realVersionIncreaseDetected":true,"badChecksumPreservedSelection":true,"actualUpdaterApplied":true,"actualUpdatedCliRestartedSuccessfully":true,"globalLauncherUsesCurrentVersion":true,"historySessionSettingsBytesPreserved":true,"providerDataAndPackagedRuntimeAvailable":true,"oldReleaseStillAvailable":true}});
        assert!(update(&report, "linux-x64", &"a".repeat(40), "2026.11.3").is_ok());
        report["versions"]["previous"] = json!("2026.11.3");
        assert!(update(&report, "linux-x64", &"a".repeat(40), "2026.11.3").is_err());
        report["versions"]["previous"] = json!("2026.11.2");
        report["cleanMachineVerified"] = json!(false);
        assert!(update(&report, "linux-x64", &"a".repeat(40), "2026.11.3").is_err());
        report["cleanMachineVerified"] = json!(true);
        assert!(update(&report, "win32-x64", &"a".repeat(40), "2026.11.3").is_err());
        assert!(update(&report, "linux-x64", &"b".repeat(40), "2026.11.3").is_err());
    }
    #[test]
    fn advancing_video_without_decoded_audio_is_not_playback_evidence() {
        let before = json!({"time":1.,"audioBytes":100,"decodedFrames":30,"presentedFrames":30});
        let mut after = json!({"time":2.,"audioBytes":200,"decodedFrames":60,"presentedFrames":60,"paused":false,"seeking":false,"readyState":4,"width":1920,"height":1080,"mediaErrorCode":null,"audioCounterAvailable":true});
        assert!(advancing(&before, &after));
        after["audioBytes"] = json!(100);
        assert!(!advancing(&before, &after));
        after["audioBytes"] = json!(200);
        after["time"] = json!(1.);
        assert!(!advancing(&before, &after));
    }
    #[test]
    fn anime47_requires_authenticated_hls_and_advertised_subtitles() {
        let mut report = json!({"sourceType":"hls","authenticatedSessionUsed":true,"advertisedSubtitleTracks":2});
        assert!(authenticated_hls(&report));
        report
            .as_object_mut()
            .unwrap()
            .remove("authenticatedSessionUsed");
        assert!(!authenticated_hls(&report));
        report["authenticatedSessionUsed"] = json!(false);
        assert!(!authenticated_hls(&report));
        report["authenticatedSessionUsed"] = json!(true);
        report["sourceType"] = json!("iframe");
        assert!(!authenticated_hls(&report));
        report["sourceType"] = json!("hls");
        report["advertisedSubtitleTracks"] = json!(0);
        assert!(!authenticated_hls(&report));
    }
    #[test]
    fn booleans_cannot_replace_missing_playback_or_renderer_measurements() {
        let report = json!({"schemaVersion":2,"platform":"linux","architecture":"x86_64","runtime":"rust-cef","case":"live-provider","passed":true,"sandboxRequested":true,"sandboxEffectivenessVerified":true,"sandboxDisableDiagnostic":false,"failure":null});
        assert!(
            playback(
                &report,
                "linux-x64",
                "live-provider",
                Some(("anime47", "NF"))
            )
            .is_err()
        );
        let root =
            json!({"seccompFilters":1,"pidNamespace":"pid:[1]","networkNamespace":"net:[2]"});
        let inherited = json!({"noNewPrivs":true,"seccompMode":2,"effectiveCapabilities":0,"seccompFilters":1,"pidNamespace":"pid:[1]","networkNamespace":"net:[2]"});
        assert!(!renderer_sandboxed(&inherited, &root, "linux-x64"));
        let split =
            json!({"tokenRestricted":true,"inJob":false,"integrityRid":4096,"mitigationFlags":1});
        assert!(!renderer_sandboxed(
            &split,
            &json!({"integrityRid":8192}),
            "win32-x64"
        ));
    }
}
