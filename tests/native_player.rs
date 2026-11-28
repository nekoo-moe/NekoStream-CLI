//! Opt-in Rust/CEF media acceptance. This never launches Node or Electron.
//!
//! Build the native helper first, then run one case at a time on a desktop:
//! ```text
//! NEKOSTREAM_NATIVE_FIXTURE_MP4=/absolute/90-second-h264-aac.mp4 \
//!   cargo test --test native_player native_fixture_direct -- --ignored --nocapture
//! NEKOSTREAM_NATIVE_FIXTURE_MP4=/absolute/90-second-h264-aac.mp4 \
//!   cargo test --test native_player native_fixture_nested -- --ignored --nocapture
//! NEKOSTREAM_NATIVE_PROVIDER=anime47 NEKOSTREAM_NATIVE_EPISODE=PUBLIC_EPISODE_ID \
//! NEKOSTREAM_NATIVE_SERVER=NF \
//!   cargo test --test native_player native_live_provider -- --ignored --nocapture
//! ```
//! `NEKOSTREAM_PLAYER_PATH` and `NEKOSTREAM_CEF_DIR` can select a packaged helper.
//! `NEKOSTREAM_NATIVE_REPORT` selects a sanitized JSON report; its default is
//! `target/native-player-CASE.json`. Existing provider sessions are read only;
//! resolve/cache, profile, context and cookies use temporary private directories.
//! Never put a signed URL, cookie, token or session JSON in these variables.
//!
//! The fixture serves a caller-supplied MP4 with Range support and a VTT track.
//! Use a >= 75-second H.264/AAC asset; codec provenance must be verified separately.
//! The nested case creates shell -> parent -> cross-site dynamic iframe -> video.
//! `NEKOSTREAM_NATIVE_NO_SANDBOX_DIAGNOSTIC=1` is accepted ONLY for synthetic
//! fixtures, is recorded, and makes the result diagnostic rather than acceptance.
//!
//! Evidence covers decoded/presented frames, decoded audio bytes, advancing time,
//! stable pause, +35-second seek/resume, backward seek/resume, showing active VTT
//! cues and trusted shell close. Counters do not prove speaker output, subtitle
//! pixels, codec bundle provenance, process-tree leak freedom or the release
//! platform matrix. Historical Electron reports are not inputs to this harness.

use futures_util::{SinkExt, StreamExt};
use nekostream::{
    player::context::{PlayerContext, PreparedContext},
    provider::ProviderClient,
    storage::Storage,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    process::Stdio,
    sync::Arc,
    time::Duration,
};
use tokio::{
    io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    process::Child,
    task::JoinHandle,
    time::{Instant, sleep, timeout},
};
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async, tungstenite::Message};

type SafeResult<T> = Result<T, &'static str>;
type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

#[tokio::test]
#[ignore = "requires a desktop, native CEF helper and a local >=75s H264/AAC MP4"]
async fn native_fixture_direct() {
    finish(run_fixture(false).await);
}

#[tokio::test]
#[ignore = "requires a desktop, native CEF helper and a local >=75s H264/AAC MP4"]
async fn native_fixture_nested() {
    finish(run_fixture(true).await);
}

#[tokio::test]
#[ignore = "live network/desktop: freshly resolves an explicit provider episode using saved auth"]
async fn native_live_provider() {
    finish(run_live().await);
}

#[tokio::test]
async fn fixture_transport_contract() {
    let private = tempfile::tempdir().unwrap();
    let media = private.path().join("transport-only.mp4");
    let bytes: Vec<u8> = (0..=255).cycle().take(4096).collect();
    tokio::fs::write(&media, &bytes).await.unwrap();
    let fixture = Fixture::start(media)
        .await
        .unwrap_or_else(|_| panic!("fixture startup failed"));
    let http = reqwest::Client::builder().no_proxy().build().unwrap();
    let endpoint = format!("{}/media.mp4", fixture.first);
    let partial = http
        .get(&endpoint)
        .header("Range", "bytes=1023-2050")
        .send()
        .await
        .unwrap();
    assert_eq!(partial.status(), 206);
    assert_eq!(partial.headers()["content-range"], "bytes 1023-2050/4096");
    assert_eq!(partial.bytes().await.unwrap().as_ref(), &bytes[1023..=2050]);
    let suffix = http
        .get(&endpoint)
        .header("Range", "bytes=-4")
        .send()
        .await
        .unwrap();
    assert_eq!(suffix.status(), 206);
    assert_eq!(suffix.bytes().await.unwrap().as_ref(), &bytes[4092..]);
    let invalid = http
        .get(&endpoint)
        .header("Range", "bytes=4096-")
        .send()
        .await
        .unwrap();
    assert_eq!(invalid.status(), 416);
    assert_eq!(invalid.headers()["content-range"], "bytes */4096");
    let head = http.head(&endpoint).send().await.unwrap();
    assert_eq!(head.status(), 200);
    assert_eq!(head.headers()["content-length"], "4096");
    assert!(head.bytes().await.unwrap().is_empty());
    let captions = http
        .get(format!("{}/captions.vtt", fixture.first))
        .send()
        .await
        .unwrap();
    assert_eq!(captions.headers()["access-control-allow-origin"], "*");
    assert!(captions.text().await.unwrap().starts_with("WEBVTT\n"));
}

fn finish(result: SafeResult<()>) {
    if let Err(category) = result {
        // Only static, locally defined categories reach the test runner.
        panic!(
            "native player acceptance: {category}; inspect the sanitized report and module usage"
        );
    }
}

fn inspect_process_tree(root_pid: Option<u32>) -> ProcessProbe {
    let Some(root_pid) = root_pid else {
        return ProcessProbe::default();
    };
    #[cfg(target_os = "linux")]
    {
        inspect_linux_process_tree(root_pid)
    }
    #[cfg(target_os = "windows")]
    {
        inspect_windows_process_tree(root_pid)
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        let _ = root_pid;
        ProcessProbe::default()
    }
}

#[cfg(target_os = "linux")]
fn inspect_linux_process_tree(root_pid: u32) -> ProcessProbe {
    use std::collections::HashMap;

    struct RawProcess {
        pid: u32,
        parent_pid: u32,
        name: String,
        no_new_privs: Option<bool>,
    }

    let mut processes = HashMap::<u32, RawProcess>::new();
    let Ok(entries) = std::fs::read_dir("/proc") else {
        return ProcessProbe {
            root_pid: Some(root_pid),
            ..ProcessProbe::default()
        };
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(pid) = name.to_str().and_then(|value| value.parse::<u32>().ok()) else {
            continue;
        };
        let stat = entry.path().join("stat");
        let Ok(stat) = std::fs::read_to_string(stat) else {
            continue;
        };
        // `/proc/<pid>/stat` puts the comm field in parentheses and it may
        // contain spaces. The fields after the final ')' are stable here:
        // state, then ppid.
        let Some(close) = stat.rfind(')') else {
            continue;
        };
        let mut fields = stat[close + 1..].split_whitespace();
        let _state = fields.next();
        let Some(parent_pid) = fields.next().and_then(|value| value.parse().ok()) else {
            continue;
        };
        let process_name = stat[..close]
            .split_once('(')
            .map_or_else(|| "unknown".to_owned(), |(_, value)| value.to_owned());
        let no_new_privs = std::fs::read_to_string(entry.path().join("status"))
            .ok()
            .and_then(|status| {
                status.lines().find_map(|line| {
                    line.strip_prefix("NoNewPrivs:")
                        .and_then(|value| value.trim().parse::<u8>().ok())
                        .map(|value| value == 1)
                })
            });
        processes.insert(
            pid,
            RawProcess {
                pid,
                parent_pid,
                name: process_name,
                no_new_privs,
            },
        );
    }
    let root_observed = processes.contains_key(&root_pid);
    let mut descendants = Vec::new();
    let mut frontier = vec![root_pid];
    while let Some(parent_pid) = frontier.pop() {
        for process in processes
            .values()
            .filter(|process| process.parent_pid == parent_pid)
        {
            frontier.push(process.pid);
            descendants.push(ProcessEntry {
                pid: process.pid,
                parent_pid: process.parent_pid,
                name: process.name.clone(),
                no_new_privs: process.no_new_privs,
                token_restricted: None,
                in_job: None,
                integrity_rid: None,
                mitigation_flags: None,
            });
        }
    }
    let no_new_privs_descendant = descendants
        .iter()
        .any(|process| process.no_new_privs == Some(true));
    ProcessProbe {
        root_pid: Some(root_pid),
        root_observed,
        descendant_count: descendants.len(),
        descendants,
        no_new_privs_descendant,
        restricted_token_descendant: false,
        job_descendant: false,
        mitigation_descendant: false,
        // Chromium's Linux sandbox applies PR_SET_NO_NEW_PRIVS to renderer
        // descendants. This is a kernel-observed signal, not a claim that all
        // sandbox policy and process-leak checks are complete.
        platform_sandbox_signal: root_observed && no_new_privs_descendant,
    }
}

#[cfg(target_os = "windows")]
fn inspect_windows_process_tree(root_pid: u32) -> ProcessProbe {
    // Query the process tree and the security properties of each process while
    // CEF is alive. CIM alone exposes parent PIDs but not Chromium's restricted
    // token, job membership or mitigation policy, so the PowerShell probe uses
    // the supported Win32 token/process APIs for those fields.
    const SCRIPT: &str = r#"
Add-Type @'
using System;
using System.Runtime.InteropServices;
public sealed class NativeSandboxProbe {
  [DllImport("kernel32.dll", SetLastError=true)] static extern IntPtr OpenProcess(uint access, bool inherit, uint pid);
  [DllImport("kernel32.dll", SetLastError=true)] static extern bool CloseHandle(IntPtr handle);
  [DllImport("advapi32.dll", SetLastError=true)] static extern bool OpenProcessToken(IntPtr process, uint access, out IntPtr token);
  [DllImport("advapi32.dll", SetLastError=true)] static extern bool GetTokenInformation(IntPtr token, int cls, IntPtr data, int length, out int returned);
  [DllImport("advapi32.dll")] static extern IntPtr GetSidSubAuthorityCount(IntPtr sid);
  [DllImport("advapi32.dll")] static extern IntPtr GetSidSubAuthority(IntPtr sid, uint index);
  [DllImport("kernel32.dll", SetLastError=true)] static extern bool IsProcessInJob(IntPtr process, IntPtr job, out bool result);
  [DllImport("kernel32.dll", SetLastError=true)] static extern bool GetProcessMitigationPolicy(IntPtr process, int policy, IntPtr buffer, int length);

  const uint QueryLimited = 0x1000;
  const uint TokenQuery = 0x0008;
  const int TokenIntegrityLevel = 25;
  const int TokenHasRestrictions = 40;
  const int PolicyDynamicCode = 2;
  const int PolicyStrictHandle = 3;
  const int PolicyExtensionPoint = 6;
  const int PolicyControlFlowGuard = 7;

  static bool? TokenBool(IntPtr token, int cls) {
    IntPtr buffer = Marshal.AllocHGlobal(8);
    try {
      int returned;
      if (!GetTokenInformation(token, cls, buffer, 8, out returned)) return null;
      return Marshal.ReadByte(buffer) != 0;
    } finally { Marshal.FreeHGlobal(buffer); }
  }
  static int? IntegrityRid(IntPtr token) {
    int returned;
    GetTokenInformation(token, TokenIntegrityLevel, IntPtr.Zero, 0, out returned);
    if (returned <= 0) return null;
    IntPtr buffer = Marshal.AllocHGlobal(returned);
    try {
      if (!GetTokenInformation(token, TokenIntegrityLevel, buffer, returned, out returned)) return null;
      IntPtr sid = Marshal.ReadIntPtr(buffer);
      if (sid == IntPtr.Zero) return null;
      IntPtr countPtr = GetSidSubAuthorityCount(sid);
      if (countPtr == IntPtr.Zero) return null;
      byte count = Marshal.ReadByte(countPtr);
      if (count == 0) return null;
      IntPtr ridPtr = GetSidSubAuthority(sid, (uint)(count - 1));
      return ridPtr == IntPtr.Zero ? null : Marshal.ReadInt32(ridPtr);
    } finally { Marshal.FreeHGlobal(buffer); }
  }
  static ulong? Mitigation(IntPtr process, int policy) {
    IntPtr buffer = Marshal.AllocHGlobal(8);
    try {
      if (!GetProcessMitigationPolicy(process, policy, buffer, 8)) return null;
      return unchecked((ulong)Marshal.ReadInt64(buffer));
    } finally { Marshal.FreeHGlobal(buffer); }
  }
  public static object Inspect(uint pid) {
    IntPtr process = OpenProcess(QueryLimited, false, pid);
    if (process == IntPtr.Zero) return null;
    try {
      IntPtr token;
      if (!OpenProcessToken(process, TokenQuery, out token)) return null;
      try {
        bool inJob;
        bool? job = IsProcessInJob(process, IntPtr.Zero, out inJob) ? inJob : (bool?)null;
        ulong flags = 0;
        ulong? value;
        value = Mitigation(process, PolicyDynamicCode); if (value.HasValue) flags |= value.Value;
        value = Mitigation(process, PolicyStrictHandle); if (value.HasValue) flags |= value.Value;
        value = Mitigation(process, PolicyExtensionPoint); if (value.HasValue) flags |= value.Value;
        value = Mitigation(process, PolicyControlFlowGuard); if (value.HasValue) flags |= value.Value;
        return new {
          TokenRestricted = TokenBool(token, TokenHasRestrictions),
          InJob = job,
          IntegrityRid = IntegrityRid(token),
          MitigationFlags = flags
        };
      } finally { CloseHandle(token); }
    } finally { CloseHandle(process); }
  }
}
'@
$records = Get-CimInstance Win32_Process | ForEach-Object {
  [pscustomobject]@{
    ProcessId = $_.ProcessId
    ParentProcessId = $_.ParentProcessId
    Name = $_.Name
    Security = [NativeSandboxProbe]::Inspect([uint32]$_.ProcessId)
  }
}
$records | ConvertTo-Json -Compress -Depth 4
"#;
    let output = std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", SCRIPT])
        .output();
    let Ok(output) = output else {
        return ProcessProbe {
            root_pid: Some(root_pid),
            ..ProcessProbe::default()
        };
    };
    let Ok(value) = serde_json::from_slice::<Value>(&output.stdout) else {
        return ProcessProbe {
            root_pid: Some(root_pid),
            ..ProcessProbe::default()
        };
    };
    let records = value.as_array().cloned().unwrap_or_else(|| vec![value]);
    let mut processes =
        std::collections::HashMap::<u32, (u32, String, Option<SecurityProbe>)>::new();
    for record in records {
        let Some(pid) = record["ProcessId"]
            .as_u64()
            .and_then(|value| u32::try_from(value).ok())
        else {
            continue;
        };
        let Some(parent_pid) = record["ParentProcessId"]
            .as_u64()
            .and_then(|value| u32::try_from(value).ok())
        else {
            continue;
        };
        processes.insert(
            pid,
            (
                parent_pid,
                record["Name"].as_str().unwrap_or("unknown").to_owned(),
                serde_json::from_value(record["Security"].clone()).ok(),
            ),
        );
    }
    let root_observed = processes.contains_key(&root_pid);
    let mut descendants = Vec::new();
    let mut frontier = vec![root_pid];
    while let Some(parent_pid) = frontier.pop() {
        for (&pid, (candidate_parent, name, security)) in &processes {
            if *candidate_parent == parent_pid {
                frontier.push(pid);
                descendants.push(ProcessEntry {
                    pid,
                    parent_pid: *candidate_parent,
                    name: name.clone(),
                    no_new_privs: None,
                    token_restricted: security.as_ref().and_then(|value| value.token_restricted),
                    in_job: security.as_ref().and_then(|value| value.in_job),
                    integrity_rid: security.as_ref().and_then(|value| value.integrity_rid),
                    mitigation_flags: security.as_ref().and_then(|value| value.mitigation_flags),
                });
            }
        }
    }
    let restricted_token_descendant = descendants
        .iter()
        .any(|process| process.token_restricted == Some(true));
    let job_descendant = descendants
        .iter()
        .any(|process| process.in_job == Some(true));
    let mitigation_descendant = descendants
        .iter()
        .any(|process| process.mitigation_flags.is_some_and(|flags| flags != 0));
    ProcessProbe {
        root_pid: Some(root_pid),
        root_observed,
        descendant_count: descendants.len(),
        descendants,
        no_new_privs_descendant: false,
        restricted_token_descendant,
        job_descendant,
        mitigation_descendant,
        // Windows process topology is recorded here. Proving Chromium's
        // restricted token/job policy requires all three observed signals.
        platform_sandbox_signal: root_observed
            && restricted_token_descendant
            && job_descendant
            && mitigation_descendant,
    }
}

#[cfg(target_os = "windows")]
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct SecurityProbe {
    token_restricted: Option<bool>,
    in_job: Option<bool>,
    integrity_rid: Option<u32>,
    mitigation_flags: Option<u64>,
}

#[derive(Clone, Copy)]
enum Case {
    Direct,
    Nested,
    Live,
}

impl Case {
    fn name(self) -> &'static str {
        match self {
            Self::Direct => "fixture-direct",
            Self::Nested => "fixture-nested",
            Self::Live => "live-provider",
        }
    }
    fn synthetic(self) -> bool {
        !matches!(self, Self::Live)
    }
}

#[derive(Default, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Media {
    index: usize,
    time: f64,
    duration: Option<f64>,
    width: u32,
    height: u32,
    ready_state: u32,
    paused: bool,
    seeking: bool,
    decoded_frames: u64,
    presented_frames: u64,
    audio_bytes: u64,
    audio_counter_available: bool,
    text_tracks: u32,
    cues: u32,
    active_cues: u32,
    showing_tracks: u32,
    depth: u32,
    cross_origin_parent: bool,
    media_error_code: Option<u32>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct DocumentObservation {
    shell: bool,
    #[serde(default)]
    security_verification: bool,
    #[serde(default)]
    media: Vec<Media>,
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct Checks {
    initial_play_requested: bool,
    decoded_video_and_audio: bool,
    pause_stable: bool,
    seek_forward_35_seconds: bool,
    forward_seek_preserved_pause: bool,
    resume_after_forward_seek: bool,
    seek_backward: bool,
    backward_seek_at_least_10_seconds: bool,
    backward_seek_preserved_pause: bool,
    resume_after_backward_seek: bool,
    subtitles_required: bool,
    subtitle_track_and_cues: bool,
    subtitle_showing_active_cue: bool,
    nested_frame_observed: bool,
    iframe_video_observed: bool,
    trusted_shell_close_requested: bool,
    clean_exit: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Report {
    schema_version: u32,
    case: &'static str,
    runtime: &'static str,
    platform: &'static str,
    architecture: &'static str,
    synthetic: bool,
    provider: Option<&'static str>,
    server: Option<&'static str>,
    fresh_stream_resolved: bool,
    source_type: Option<&'static str>,
    advertised_subtitle_tracks: usize,
    session_read_only: bool,
    sandbox_requested: bool,
    sandbox_disable_diagnostic: bool,
    fixture_local_network_checks_disabled: bool,
    sandbox_effectiveness_verified: bool,
    provider_security_verification_observed: bool,
    passed: bool,
    failure: Option<&'static str>,
    elapsed_ms: u64,
    contexts_observed: usize,
    target_sessions_observed: usize,
    process_probe: ProcessProbe,
    checks: Checks,
    initial: Option<Media>,
    playing: Option<Media>,
    paused_start: Option<Media>,
    paused_end: Option<Media>,
    forward_seek: Option<Media>,
    forward_resumed: Option<Media>,
    backward_seek: Option<Media>,
    /// Observed wall-clock media-time delta from the resumed forward position
    /// to the completed backward seek. This is the release assertion's
    /// auditable rewind distance; HTMLMediaElement does not expose HLS segment
    /// boundaries, so the >=10s window is the portable cross-segment proxy.
    backward_seek_seconds: Option<f64>,
    backward_resumed: Option<Media>,
    subtitle_observation: Option<Media>,
    evidence_limits: [&'static str; 5],
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct ProcessProbe {
    root_pid: Option<u32>,
    root_observed: bool,
    descendant_count: usize,
    descendants: Vec<ProcessEntry>,
    no_new_privs_descendant: bool,
    restricted_token_descendant: bool,
    job_descendant: bool,
    mitigation_descendant: bool,
    platform_sandbox_signal: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ProcessEntry {
    pid: u32,
    parent_pid: u32,
    name: String,
    no_new_privs: Option<bool>,
    token_restricted: Option<bool>,
    in_job: Option<bool>,
    integrity_rid: Option<u32>,
    mitigation_flags: Option<u64>,
}

impl Report {
    fn new(case: Case, diagnostic: bool) -> Self {
        Self {
            schema_version: 2,
            case: case.name(),
            runtime: "rust-cef",
            platform: std::env::consts::OS,
            architecture: std::env::consts::ARCH,
            synthetic: case.synthetic(),
            provider: None,
            server: None,
            fresh_stream_resolved: false,
            source_type: None,
            advertised_subtitle_tracks: 0,
            session_read_only: true,
            sandbox_requested: !diagnostic,
            sandbox_disable_diagnostic: diagnostic,
            fixture_local_network_checks_disabled: case.synthetic(),
            sandbox_effectiveness_verified: false,
            provider_security_verification_observed: false,
            passed: false,
            failure: None,
            elapsed_ms: 0,
            contexts_observed: 0,
            target_sessions_observed: 0,
            process_probe: ProcessProbe::default(),
            checks: Checks::default(),
            initial: None,
            playing: None,
            paused_start: None,
            paused_end: None,
            forward_seek: None,
            forward_resumed: None,
            backward_seek: None,
            backward_seek_seconds: None,
            backward_resumed: None,
            subtitle_observation: None,
            evidence_limits: [
                "decoded audio bytes do not prove physical speaker output",
                "showing active cues do not prove subtitle pixels",
                "codec bundle provenance must be verified separately",
                "sandbox effectiveness and process-tree leaks need native verification",
                "one run does not complete the Linux/Windows release acceptance matrix",
            ],
        }
    }
}

async fn run_fixture(nested: bool) -> SafeResult<()> {
    let case = if nested { Case::Nested } else { Case::Direct };
    let diagnostic =
        std::env::var("NEKOSTREAM_NATIVE_NO_SANDBOX_DIAGNOSTIC").is_ok_and(|value| value == "1");
    let mut report = Report::new(case, diagnostic);
    let started = Instant::now();
    let result = async {
        let media = std::env::var_os("NEKOSTREAM_NATIVE_FIXTURE_MP4")
            .map(PathBuf::from)
            .ok_or("fixture_media_path_required")?;
        if !media.is_file() {
            return Err("fixture_media_not_a_file");
        }
        let fixture = Fixture::start(media).await?;
        let isolated = tempfile::tempdir().map_err(|_| "private_directory_failed")?;
        let source = if nested {
            json!({"url":format!("{}/outer", fixture.first),"type":"iframe","provider":"animevietsub"})
        } else {
            json!({"url":format!("{}/media.mp4",fixture.first),"type":"mp4","provider":"anime47",
                "subtitles":[{"file":format!("{}/captions.vtt",fixture.first),"language":"vi","default":true}]})
        };
        let context = PlayerContext::new(&source, None, isolated.path(), false)
            .map_err(|_| "fixture_context_invalid")?;
        exercise(case, diagnostic, &context, true, &mut report).await
    }
    .await;
    save_report(case, started, result, &mut report)
}

async fn run_live() -> SafeResult<()> {
    let case = Case::Live;
    let mut report = Report::new(case, false);
    let started = Instant::now();
    let result = async {
        if std::env::var("NEKOSTREAM_NATIVE_NO_SANDBOX_DIAGNOSTIC").is_ok_and(|value| value == "1")
        {
            return Err("live_acceptance_must_request_sandbox");
        }
        let provider = match std::env::var("NEKOSTREAM_NATIVE_PROVIDER").as_deref() {
            Ok("anime47") => "anime47",
            Ok("animevietsub") => "animevietsub",
            _ => return Err("provider_must_be_anime47_or_animevietsub"),
        };
        let server = match std::env::var("NEKOSTREAM_NATIVE_SERVER")
            .map(|s| s.to_ascii_uppercase())
            .as_deref()
        {
            Ok("NF") => "NF",
            Ok("FE") => "FE",
            Ok("HDX") => "HDX",
            Ok("DU") => "DU",
            _ => return Err("server_must_be_nf_fe_hdx_or_du"),
        };
        report.provider = Some(provider);
        report.server = Some(server);
        let episode = std::env::var("NEKOSTREAM_NATIVE_EPISODE")
            .map_err(|_| "public_episode_reference_required")?;
        let source_data = std::env::var_os("NEKOSTREAM_DATA_DIR")
            .map(PathBuf::from)
            .or_else(|| {
                std::env::var_os("HOME")
                    .or_else(|| std::env::var_os("USERPROFILE"))
                    .map(|home| PathBuf::from(home).join(".nekostream-cli"))
            })
            .ok_or("saved_data_directory_required")?;
        let store = Storage::new(source_data);
        // The browser/profile is isolated, but provider domain discovery must
        // still use the caller's verified origin. Read only the public cache
        // entry; auth/session files remain owned by Storage and are never
        // copied into the temporary provider directory.
        let mut settings = store.settings();
        if let Ok(bytes) = std::fs::read(store.data_dir().join("domain-cache.json"))
            && let Ok(cache) = serde_json::from_slice::<Value>(&bytes)
            && let Some(base) = cache[provider]["baseUrl"].as_str()
        {
            settings["providerDomains"][provider] = Value::String(base.to_owned());
        }
        let isolated = tempfile::tempdir().map_err(|_| "private_directory_failed")?;
        let client = ProviderClient::new(
            provider,
            settings,
            store.auth_session(provider),
            isolated.path().to_owned(),
        )
        .map_err(|_| "provider_client_failed")?;
        let operation = async {
            let servers = timeout(Duration::from_secs(90), client.servers(&episode))
                .await
                .map_err(|_| "server_resolution_timed_out")?
                .map_err(|_| "server_resolution_failed")?;
            let selected = servers
                .as_array()
                .and_then(|items| {
                    items.iter().find(|entry| {
                        entry["name"]
                            .as_str()
                            .is_some_and(|name| name.to_ascii_uppercase().starts_with(server))
                    })
                })
                .ok_or("requested_server_unavailable")?;
            let mut stream = timeout(Duration::from_secs(90), client.resolve(selected))
                .await
                .map_err(|_| "stream_resolution_timed_out")?
                .map_err(|_| "stream_resolution_failed")?;
            report.fresh_stream_resolved = true;
            stream["serverName"] = selected["name"].clone();
            if matches!(server, "HDX" | "DU") && stream["type"] != "iframe" {
                return Err("iframe_server_did_not_resolve_as_iframe");
            }
            let subtitles_required = stream["subtitles"]
                .as_array()
                .is_some_and(|tracks| !tracks.is_empty())
                || std::env::var("NEKOSTREAM_NATIVE_REQUIRE_SUBTITLES")
                    .is_ok_and(|value| value == "1");
            let context = PlayerContext::new(
                &stream,
                store.auth_session(provider),
                isolated.path(),
                false,
            )
            .map_err(|_| "live_context_invalid")?;
            exercise(case, false, &context, subtitles_required, &mut report).await
        }
        .await;
        client.shutdown().await;
        operation
    }
    .await;
    save_report(case, started, result, &mut report)
}

fn save_report(
    case: Case,
    started: Instant,
    result: SafeResult<()>,
    report: &mut Report,
) -> SafeResult<()> {
    let result = result.and({
        if report.sandbox_disable_diagnostic {
            Err("sandbox_disabled_fixture_diagnostic_not_acceptance")
        } else {
            Ok(())
        }
    });
    report.elapsed_ms = started.elapsed().as_millis().min(u64::MAX as u128) as u64;
    report.failure = result.err();
    report.passed = result.is_ok() && !report.sandbox_disable_diagnostic;
    let path = std::env::var_os("NEKOSTREAM_NATIVE_REPORT")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join(format!("target/native-player-{}.json", case.name()))
        });
    if let Some(parent) = path.parent().filter(|path| !path.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent).map_err(|_| "report_directory_failed")?;
    }
    let file = std::fs::File::create(path).map_err(|_| "report_write_failed")?;
    serde_json::to_writer_pretty(file, report).map_err(|_| "report_write_failed")?;
    result
}

async fn exercise(
    case: Case,
    diagnostic: bool,
    context: &PlayerContext,
    subtitles_required: bool,
    report: &mut Report,
) -> SafeResult<()> {
    report.checks.subtitles_required = subtitles_required;
    report.source_type = match context.stream["type"].as_str() {
        Some("iframe") => Some("iframe"),
        Some("hls") => Some("hls"),
        Some("mp4") => Some("mp4"),
        Some(_) => Some("other"),
        None => None,
    };
    report.advertised_subtitle_tracks = context.stream["subtitles"].as_array().map_or(0, Vec::len);
    let handoff = PreparedContext::new(context).map_err(|_| "private_handoff_failed")?;
    let port_reservation = TcpListener::bind("127.0.0.1:0")
        .await
        .map_err(|_| "debug_port_reservation_failed")?;
    let port = port_reservation
        .local_addr()
        .map_err(|_| "debug_port_reservation_failed")?
        .port();
    let helper = std::env::var_os("NEKOSTREAM_PLAYER_PATH")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(if cfg!(windows) {
                "target/debug/nekostream-player.exe"
            } else {
                "target/debug/nekostream-player"
            })
        });
    let mut command = tokio::process::Command::new(helper);
    command
        .arg("--context-file")
        .arg(handoff.path())
        .arg(format!("--remote-debugging-port={port}"))
        .arg("--remote-debugging-address=127.0.0.1")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    if let Some(bundle) = std::env::var_os("NEKOSTREAM_CEF_DIR") {
        command.arg("--cef-dir").arg(bundle);
    }
    if case.synthetic() {
        // Chromium's local-network permission UI is unavailable in Alloy. Only
        // the synthetic loopback fixture needs this; live providers keep checks.
        command.arg("--disable-features=LocalNetworkAccessChecks");
    }
    if diagnostic {
        command.arg("--no-sandbox");
    }
    drop(port_reservation);
    let mut child = command.spawn().map_err(|_| "native_helper_launch_failed")?;
    let connection = Cdp::connect(port, &mut child).await;
    let mut cdp = match connection {
        Ok(cdp) => cdp,
        Err(error) => {
            let _ = child.kill().await;
            let _ = child.wait().await;
            return Err(error);
        }
    };
    // Capture the actual CEF process topology while the browser and renderer
    // processes are alive. The probe is observational only; provider and
    // release gates still require the platform-specific acceptance matrix.
    sleep(Duration::from_millis(250)).await;
    report.process_probe = inspect_process_tree(child.id());
    report.sandbox_effectiveness_verified = report.process_probe.platform_sandbox_signal;
    let result = observe(
        case,
        context.stream["type"] == "iframe",
        subtitles_required,
        &mut cdp,
        report,
    )
    .await;
    report.contexts_observed = cdp.contexts_seen;
    report.target_sessions_observed = cdp.sessions_seen.len();
    // Close is exercised even when a media assertion fails.
    report.checks.trusted_shell_close_requested = cdp.close_shell().await.is_ok();
    if report.checks.trusted_shell_close_requested {
        report.checks.clean_exit = timeout(Duration::from_secs(12), child.wait())
            .await
            .ok()
            .and_then(Result::ok)
            .is_some_and(|status| status.success());
    }
    if !report.checks.clean_exit {
        let _ = child.kill().await;
        let _ = child.wait().await;
    }
    result?;
    if !report.checks.trusted_shell_close_requested {
        return Err("trusted_shell_close_unavailable");
    }
    if !report.checks.clean_exit {
        return Err("native_helper_did_not_exit_cleanly");
    }
    Ok(())
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct Context {
    session: String,
    id: u64,
}

struct Selection {
    context: Context,
    index: usize,
}

struct Cdp {
    socket: Socket,
    next_id: u64,
    contexts: HashSet<Context>,
    sessions_seen: HashSet<String>,
    contexts_seen: usize,
    shell: Option<Context>,
}

impl Cdp {
    async fn connect(port: u16, child: &mut Child) -> SafeResult<Self> {
        let http = reqwest::Client::builder()
            .no_proxy()
            .timeout(Duration::from_secs(2))
            .build()
            .map_err(|_| "debug_client_failed")?;
        let deadline = Instant::now() + Duration::from_secs(25);
        let (endpoint, browser_endpoint) = loop {
            if child
                .try_wait()
                .map_err(|_| "native_helper_status_failed")?
                .is_some()
            {
                return Err("native_helper_exited_before_debug_ready");
            }
            if Instant::now() >= deadline {
                return Err("native_debug_endpoint_timed_out");
            }
            let version = http
                .get(format!("http://127.0.0.1:{port}/json/version"))
                .send()
                .await;
            if let Ok(response) = version
                && let Ok(value) = response.json::<Value>().await
                && let Some(endpoint) = value["webSocketDebuggerUrl"].as_str()
            {
                break (endpoint.to_owned(), true);
            }
            let pages = http
                .get(format!("http://127.0.0.1:{port}/json/list"))
                .send()
                .await;
            if let Ok(response) = pages
                && let Ok(value) = response.json::<Value>().await
                && let Some(endpoint) = value.as_array().and_then(|items| {
                    items
                        .iter()
                        .find(|item| {
                            item["type"] == "page"
                                && item["url"]
                                    .as_str()
                                    .is_some_and(|url| url.starts_with("nekostream-app://player"))
                        })
                        .and_then(|item| item["webSocketDebuggerUrl"].as_str())
                })
            {
                break (endpoint.to_owned(), false);
            }
            sleep(Duration::from_millis(200)).await;
        };
        // A compromised endpoint cannot make this local harness connect remotely.
        let url = url::Url::parse(&endpoint).map_err(|_| "debug_endpoint_invalid")?;
        if url.scheme() != "ws"
            || !matches!(url.host_str(), Some("127.0.0.1" | "localhost" | "[::1]"))
            || url.port() != Some(port)
        {
            return Err("debug_endpoint_not_private_loopback");
        }
        let (socket, _) = timeout(Duration::from_secs(5), connect_async(endpoint))
            .await
            .map_err(|_| "debug_socket_timed_out")?
            .map_err(|_| "debug_socket_failed")?;
        let mut cdp = Self {
            socket,
            next_id: 0,
            contexts: HashSet::new(),
            sessions_seen: HashSet::new(),
            contexts_seen: 0,
            shell: None,
        };
        let _ = cdp
            .command("Target.setDiscoverTargets", json!({"discover":true}), "")
            .await;
        cdp.command(
            "Target.setAutoAttach",
            json!({"autoAttach":true,"waitForDebuggerOnStart":false,"flatten":true}),
            "",
        )
        .await?;
        if browser_endpoint {
            let targets = cdp.command("Target.getTargets", json!({}), "").await?;
            if let Some(targets) = targets["targetInfos"].as_array() {
                for target in targets {
                    if matches!(target["type"].as_str(), Some("page" | "iframe")) {
                        let _ = cdp
                            .command(
                                "Target.attachToTarget",
                                json!({"targetId":target["targetId"],"flatten":true}),
                                "",
                            )
                            .await;
                    }
                }
            }
        } else {
            cdp.command("Runtime.enable", json!({}), "").await?;
            cdp.sessions_seen.insert(String::new());
        }
        Ok(cdp)
    }

    async fn send(&mut self, method: &str, params: Value, session: &str) -> SafeResult<u64> {
        self.next_id += 1;
        let mut packet = json!({"id":self.next_id,"method":method,"params":params});
        if !session.is_empty() {
            packet["sessionId"] = json!(session);
        }
        self.socket
            .send(Message::Text(packet.to_string().into()))
            .await
            .map_err(|_| "debug_send_failed")?;
        Ok(self.next_id)
    }

    async fn command(&mut self, method: &str, params: Value, session: &str) -> SafeResult<Value> {
        let id = self.send(method, params, session).await?;
        let deadline = Instant::now() + Duration::from_secs(8);
        loop {
            let message = timeout(
                deadline.saturating_duration_since(Instant::now()),
                self.socket.next(),
            )
            .await
            .map_err(|_| "debug_command_timed_out")?
            .ok_or("debug_socket_closed")?
            .map_err(|_| "debug_receive_failed")?;
            let Message::Text(text) = message else {
                continue;
            };
            let packet: Value = serde_json::from_str(&text).map_err(|_| "debug_invalid_json")?;
            if packet["id"].as_u64() == Some(id) {
                if packet.get("error").is_some() {
                    return Err("debug_command_rejected");
                }
                return Ok(packet["result"].clone());
            }
            self.event(&packet).await?;
        }
    }

    async fn event(&mut self, packet: &Value) -> SafeResult<()> {
        let session = packet["sessionId"].as_str().unwrap_or("");
        match packet["method"].as_str().unwrap_or("") {
            "Target.attachedToTarget" => {
                if let Some(child) = packet["params"]["sessionId"].as_str()
                    && self.sessions_seen.insert(child.to_owned())
                {
                    // Each OOPIF owns a separate Runtime domain. Auto-attach is
                    // recursive, so grandchildren are observed as well.
                    self.send("Runtime.enable", json!({}), child).await?;
                    self.send(
                        "Target.setAutoAttach",
                        json!({"autoAttach":true,"waitForDebuggerOnStart":false,"flatten":true}),
                        child,
                    )
                    .await?;
                    self.send("Runtime.runIfWaitingForDebugger", json!({}), child)
                        .await?;
                }
            }
            "Runtime.executionContextCreated" => {
                let context = &packet["params"]["context"];
                if context["auxData"]["isDefault"] == true
                    && let Some(id) = context["id"].as_u64()
                    && self.contexts.insert(Context {
                        session: session.to_owned(),
                        id,
                    })
                {
                    self.contexts_seen += 1;
                }
            }
            "Runtime.executionContextDestroyed" => {
                if let Some(id) = packet["params"]["executionContextId"].as_u64() {
                    self.contexts.remove(&Context {
                        session: session.to_owned(),
                        id,
                    });
                }
            }
            "Runtime.executionContextsCleared" => {
                self.contexts.retain(|context| context.session != session)
            }
            "Target.detachedFromTarget" => {
                if let Some(detached) = packet["params"]["sessionId"].as_str() {
                    self.contexts.retain(|context| context.session != detached);
                }
            }
            _ => {}
        }
        Ok(())
    }

    async fn evaluate(&mut self, context: &Context, expression: String) -> SafeResult<Value> {
        let result = self
            .command(
                "Runtime.evaluate",
                json!({
                    "expression":expression,"contextId":context.id,"returnByValue":true,
                    "awaitPromise":true,"userGesture":true,"silent":true,
                }),
                &context.session,
            )
            .await?;
        if result.get("exceptionDetails").is_some() {
            return Err("debug_evaluation_failed");
        }
        Ok(result["result"]["value"].clone())
    }

    async fn documents(&mut self) -> SafeResult<Vec<(Context, DocumentObservation)>> {
        // Drain queued context/target events, including events arriving after the
        // previous command response, before taking an execution-context snapshot.
        self.command("Target.getTargets", json!({}), "").await?;
        let mut documents = Vec::new();
        for context in self.contexts.iter().cloned().collect::<Vec<_>>() {
            // Navigating/removed frames are expected; their raw exceptions are
            // intentionally discarded, including remote error descriptions.
            if let Ok(value) = self.evaluate(&context, OBSERVE.to_owned()).await
                && let Ok(observation) = serde_json::from_value::<DocumentObservation>(value)
            {
                if observation.shell {
                    self.shell = Some(context.clone());
                }
                documents.push((context, observation));
            }
        }
        Ok(documents)
    }

    async fn sample(&mut self, selected: &Selection) -> SafeResult<Media> {
        let value = self.evaluate(&selected.context, OBSERVE.to_owned()).await?;
        let observation: DocumentObservation =
            serde_json::from_value(value).map_err(|_| "media_observation_invalid")?;
        observation
            .media
            .into_iter()
            .find(|media| media.index == selected.index)
            .ok_or("selected_video_disappeared")
    }

    async fn control(&mut self, selected: &Selection, body: &str) -> SafeResult<Value> {
        self.evaluate(&selected.context, format!(
            "(async()=>{{const v=document.querySelectorAll('video')[{}];if(!v)return null;{} }})()",
            selected.index, body,
        )).await
    }

    async fn close_shell(&mut self) -> SafeResult<()> {
        let _ = self.documents().await;
        let shell = self.shell.clone().ok_or("trusted_shell_not_found")?;
        let verified = self.evaluate(&shell, "location.protocol==='nekostream-app:'&&location.hostname==='player'&&self===top&&typeof window.__nekoSend==='function'".to_owned()).await?;
        if verified != true {
            return Err("trusted_shell_bridge_not_found");
        }
        // The process may terminate before a Runtime response; socket send and
        // the subsequent native exit are the close request/acknowledgement.
        self.send("Runtime.evaluate", json!({"contextId":shell.id,"expression":"window.__nekoSend(JSON.stringify({command:'close'}))","silent":true}), &shell.session).await?;
        Ok(())
    }
}

const OBSERVE: &str = r#"(() => {
  const integer = value => Number.isFinite(value) && value >= 0 ? Math.floor(value) : 0;
  let depth = 0, frame = window;
  while (frame !== frame.top && depth < 20) { depth++; frame = frame.parent; }
  let crossOriginParent = false;
  try { if (parent !== self) void parent.document; } catch { crossOriginParent = true; }
  const counters = window.__nekoAcceptanceFrames ||= new WeakMap();
  return {shell:location.protocol==='nekostream-app:'&&location.hostname==='player'&&self===top,
    securityVerification:document.title==='Just a moment...'&&/Performing security verification|Verifying you are human|Enable JavaScript and cookies to continue/i.test((document.body?.innerText||'').slice(0,4096)),
    media:[...document.querySelectorAll('video')].map((v,index) => {
      if (!counters.has(v)) {
        const counter = {presented:0}; counters.set(v,counter);
        if (typeof v.requestVideoFrameCallback === 'function') {
          const observe = (_now,meta) => {
            counter.presented = Math.max(counter.presented+1,integer(meta.presentedFrames));
            if (v.isConnected) v.requestVideoFrameCallback(observe);
          };
          v.requestVideoFrameCallback(observe);
        }
      }
      const tracks = [...v.textTracks].filter(t=>t.kind==='subtitles'||t.kind==='captions');
      return {index,time:Number.isFinite(v.currentTime)?v.currentTime:0,
        duration:Number.isFinite(v.duration)?v.duration:null,width:v.videoWidth,height:v.videoHeight,
        readyState:v.readyState,paused:v.paused,seeking:v.seeking,
        decodedFrames:integer(v.webkitDecodedFrameCount),presentedFrames:counters.get(v).presented,
        audioBytes:integer(v.webkitAudioDecodedByteCount),
        audioCounterAvailable:typeof v.webkitAudioDecodedByteCount==='number',
        textTracks:tracks.length,cues:tracks.reduce((n,t)=>n+(t.cues?.length||0),0),
        activeCues:tracks.reduce((n,t)=>n+(t.mode==='showing'?(t.activeCues?.length||0):0),0),
        showingTracks:tracks.filter(t=>t.mode==='showing').length,depth,crossOriginParent,
        mediaErrorCode:v.error?.code??null};
    })};
})()"#;

fn advancing(before: &Media, after: &Media) -> bool {
    !after.paused
        && after.ready_state >= 2
        && after.width > 0
        && after.height > 0
        && after.media_error_code.is_none()
        && after.time > before.time + 0.8
        && (after.decoded_frames > before.decoded_frames + 1
            || after.presented_frames > before.presented_frames + 1)
        && after.audio_counter_available
        && after.audio_bytes > before.audio_bytes
}

async fn observe(
    case: Case,
    source_is_iframe: bool,
    subtitles_required: bool,
    cdp: &mut Cdp,
    report: &mut Report,
) -> SafeResult<()> {
    let deadline = Instant::now() + Duration::from_secs(75);
    let (selected, initial) = loop {
        let mut candidates = Vec::new();
        for (context, document) in cdp.documents().await? {
            report.provider_security_verification_observed |= document.security_verification;
            for media in document.media {
                if media.ready_state >= 2
                    && media.width > 0
                    && media.height > 0
                    && media.media_error_code.is_none()
                {
                    candidates.push((
                        Selection {
                            context: context.clone(),
                            index: media.index,
                        },
                        media,
                    ));
                }
            }
        }
        candidates.sort_by_key(|(_, media)| {
            (
                media.audio_bytes,
                media.decoded_frames,
                media.presented_frames,
            )
        });
        if let Some(candidate) = candidates.pop() {
            break candidate;
        }
        if Instant::now() >= deadline {
            return Err(if report.provider_security_verification_observed {
                "provider_security_verification_required"
            } else {
                "no_decodable_video_in_any_frame"
            });
        }
        sleep(Duration::from_millis(250)).await;
    };
    report.checks.nested_frame_observed = initial.depth >= 3 && initial.cross_origin_parent;
    report.checks.iframe_video_observed = initial.depth > 0 && initial.cross_origin_parent;
    report.initial = Some(initial.clone());
    if source_is_iframe && !report.checks.iframe_video_observed {
        return Err("iframe_source_video_not_observed_inside_iframe");
    }
    if matches!(case, Case::Nested) && !report.checks.nested_frame_observed {
        return Err("nested_cross_origin_video_not_observed");
    }
    // Iframe players may deliberately load a paused preview even when Chromium
    // allows autoplay. Exercise the normal user play action before measuring;
    // Runtime.evaluate supplies a user gesture, as for seek/resume below. This
    // does not manufacture media data or waive the decode/time/audio checks.
    if initial.paused {
        report.checks.initial_play_requested = true;
        if cdp
            .control(
                &selected,
                "try{await v.play();return true;}catch{return false;}",
            )
            .await?
            != true
        {
            return Err("initial_user_play_rejected");
        }
    }
    let playing = wait_advancing(cdp, &selected, &initial).await?;
    report.checks.decoded_video_and_audio = advancing(&initial, &playing);
    report.playing = Some(playing);

    cdp.control(&selected, "v.pause();return true;").await?;
    sleep(Duration::from_millis(300)).await;
    let paused_start = cdp.sample(&selected).await?;
    sleep(Duration::from_millis(1500)).await;
    let paused_end = cdp.sample(&selected).await?;
    report.checks.pause_stable = paused_start.paused
        && paused_end.paused
        && (paused_end.time - paused_start.time).abs() <= 0.15;
    report.paused_start = Some(paused_start);
    report.paused_end = Some(paused_end.clone());
    if !report.checks.pause_stable {
        return Err("pause_time_did_not_remain_stable");
    }
    let target = paused_end.time + 35.;
    if paused_end
        .duration
        .is_some_and(|duration| target + 3. >= duration)
    {
        return Err("source_too_short_for_forward_35_second_seek");
    }
    let forward_seek = seek(cdp, &selected, target).await?;
    report.checks.seek_forward_35_seconds = (forward_seek.time - paused_end.time - 35.).abs() <= 1.;
    report.forward_seek = Some(forward_seek.clone());
    if !report.checks.seek_forward_35_seconds {
        return Err("forward_35_second_seek_failed");
    }
    report.checks.forward_seek_preserved_pause = forward_seek.paused;
    if !report.checks.forward_seek_preserved_pause {
        return Err("forward_seek_did_not_preserve_pause");
    }
    cdp.control(
        &selected,
        "try{await v.play();return true;}catch{return false;}",
    )
    .await?;
    let forward_resumed = wait_advancing(cdp, &selected, &forward_seek).await?;
    report.checks.resume_after_forward_seek = true;
    let forward_resumed_time = forward_resumed.time;
    report.forward_resumed = Some(forward_resumed);

    cdp.control(&selected, "v.pause();return true;").await?;
    // Exercise a real backward seek after the forward seek/resume path. A
    // one-second rewind often stays in the same HLS segment and can therefore
    // pass without proving that the media pipeline can seek across segments.
    // The fixture and live acceptance sources are at least 75 seconds long,
    // so fifteen seconds gives us a meaningful cross-segment rewind while
    // leaving room for the target to remain above the start of the stream.
    let backward_target = (forward_resumed_time - 15.).max(0.);
    if forward_resumed_time - backward_target < 10. {
        return Err("source_too_short_for_backward_seek_window");
    }
    let backward = seek(cdp, &selected, backward_target).await?;
    let backward_seek_seconds = forward_resumed_time - backward.time;
    report.backward_seek_seconds = Some(backward_seek_seconds);
    report.checks.seek_backward = (backward.time - backward_target).abs() <= 1.;
    report.backward_seek = Some(backward.clone());
    if !report.checks.seek_backward {
        return Err("backward_seek_failed");
    }
    report.checks.backward_seek_at_least_10_seconds = backward_seek_seconds >= 10.;
    if !report.checks.backward_seek_at_least_10_seconds {
        return Err("backward_seek_less_than_10_seconds");
    }
    report.checks.backward_seek_preserved_pause = backward.paused;
    if !report.checks.backward_seek_preserved_pause {
        return Err("backward_seek_did_not_preserve_pause");
    }
    cdp.control(
        &selected,
        "try{await v.play();return true;}catch{return false;}",
    )
    .await?;
    let backward_resumed = wait_advancing(cdp, &selected, &backward).await?;
    report.checks.resume_after_backward_seek = true;
    report.backward_resumed = Some(backward_resumed);

    subtitles(cdp, &selected, subtitles_required, report).await
}

async fn wait_advancing(cdp: &mut Cdp, selected: &Selection, before: &Media) -> SafeResult<Media> {
    let deadline = Instant::now() + Duration::from_secs(25);
    loop {
        sleep(Duration::from_millis(250)).await;
        let after = cdp.sample(selected).await?;
        if advancing(before, &after) {
            return Ok(after);
        }
        if Instant::now() >= deadline {
            return Err(if !after.audio_counter_available {
                "decoded_audio_counter_unavailable_cannot_prove_audio"
            } else {
                "video_audio_time_did_not_advance_together"
            });
        }
    }
}

async fn seek(cdp: &mut Cdp, selected: &Selection, target: f64) -> SafeResult<Media> {
    cdp.control(selected, &format!("v.currentTime={target};return true;"))
        .await?;
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        sleep(Duration::from_millis(150)).await;
        let observation = cdp.sample(selected).await?;
        if !observation.seeking
            && observation.ready_state >= 2
            && (observation.time - target).abs() <= 1.
        {
            return Ok(observation);
        }
        if Instant::now() >= deadline {
            return Err("seek_did_not_complete");
        }
    }
}

async fn subtitles(
    cdp: &mut Cdp,
    selected: &Selection,
    required: bool,
    report: &mut Report,
) -> SafeResult<()> {
    let deadline = Instant::now() + Duration::from_secs(if required { 20 } else { 2 });
    let observation = loop {
        cdp.control(selected, "const ts=[...v.textTracks].filter(t=>t.kind==='subtitles'||t.kind==='captions');const t=ts.find(t=>t.language==='vi')||ts[0];if(t)t.mode='showing';return true;").await?;
        let observation = cdp.sample(selected).await?;
        if observation.cues > 0 || Instant::now() >= deadline {
            break observation;
        }
        sleep(Duration::from_millis(200)).await;
    };
    report.checks.subtitle_track_and_cues = observation.text_tracks > 0 && observation.cues > 0;
    report.subtitle_observation = Some(observation.clone());
    if !report.checks.subtitle_track_and_cues {
        return if required {
            Err("required_subtitle_track_or_cues_missing")
        } else {
            Ok(())
        };
    }
    // Return numeric timing only; cue text, labels and source URLs never leave
    // the renderer. A showing active cue is stronger than a track load alone.
    let target = cdp.control(selected, "const t=[...v.textTracks].find(t=>(t.kind==='subtitles'||t.kind==='captions')&&t.mode==='showing'&&t.cues?.length);const c=t&&[...t.cues].find(c=>Number.isFinite(c.startTime)&&Number.isFinite(c.endTime)&&c.endTime-c.startTime>.3&&(!Number.isFinite(v.duration)||c.endTime<v.duration));return c?c.startTime+Math.min(.15,(c.endTime-c.startTime)/2):null;").await?;
    if let Some(target) = target.as_f64() {
        cdp.control(selected, "v.pause();return true;").await?;
        seek(cdp, selected, target).await?;
    }
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let observation = cdp.sample(selected).await?;
        report.checks.subtitle_showing_active_cue =
            observation.showing_tracks > 0 && observation.active_cues > 0;
        report.subtitle_observation = Some(observation);
        if report.checks.subtitle_showing_active_cue {
            return Ok(());
        }
        if Instant::now() >= deadline {
            return if required {
                Err("required_subtitle_has_no_showing_active_cue")
            } else {
                Ok(())
            };
        }
        sleep(Duration::from_millis(100)).await;
    }
}

struct Fixture {
    first: String,
    tasks: Vec<JoinHandle<()>>,
}

impl Drop for Fixture {
    fn drop(&mut self) {
        for task in &self.tasks {
            task.abort();
        }
    }
}

impl Fixture {
    async fn start(media: PathBuf) -> SafeResult<Self> {
        let first = TcpListener::bind("127.0.0.1:0")
            .await
            .map_err(|_| "fixture_bind_failed")?;
        let second = TcpListener::bind("127.0.0.1:0")
            .await
            .map_err(|_| "fixture_bind_failed")?;
        let first_url = format!(
            "http://127.0.0.1:{}",
            first
                .local_addr()
                .map_err(|_| "fixture_bind_failed")?
                .port()
        );
        let second_url = format!(
            "http://localhost:{}",
            second
                .local_addr()
                .map_err(|_| "fixture_bind_failed")?
                .port()
        );
        let routes = Arc::new(FixtureRoutes {
            media,
            first: first_url.clone(),
            second: second_url,
        });
        let mut tasks = Vec::new();
        for listener in [first, second] {
            let routes = routes.clone();
            tasks.push(tokio::spawn(async move {
                let mut requests = tokio::task::JoinSet::new();
                loop {
                    tokio::select! {
                        connection = listener.accept() => {
                            let Ok((stream,_)) = connection else { break; };
                            let routes = routes.clone();
                            requests.spawn(async move { let _ = fixture_request(stream,&routes).await; });
                        }
                        _ = requests.join_next(), if !requests.is_empty() => {}
                    }
                }
            }));
        }
        Ok(Self {
            first: first_url,
            tasks,
        })
    }
}

struct FixtureRoutes {
    media: PathBuf,
    first: String,
    second: String,
}

async fn fixture_request(mut stream: TcpStream, routes: &FixtureRoutes) -> SafeResult<()> {
    let mut request = Vec::new();
    loop {
        let mut chunk = [0; 2048];
        let count = timeout(Duration::from_secs(5), stream.read(&mut chunk))
            .await
            .map_err(|_| "fixture_request_timeout")?
            .map_err(|_| "fixture_read_failed")?;
        if count == 0 {
            return Ok(());
        }
        request.extend_from_slice(&chunk[..count]);
        if request.windows(4).any(|bytes| bytes == b"\r\n\r\n") {
            break;
        }
        if request.len() > 16 * 1024 {
            return Err("fixture_request_too_large");
        }
    }
    let request = String::from_utf8(request).map_err(|_| "fixture_request_invalid")?;
    let mut lines = request.lines();
    let first_line = lines.next().ok_or("fixture_request_invalid")?;
    let mut parts = first_line.split_whitespace();
    let method = parts.next().ok_or("fixture_request_invalid")?;
    let path = parts.next().ok_or("fixture_request_invalid")?;
    let headers: HashMap<_, _> = lines
        .filter_map(|line| line.split_once(':'))
        .map(|(key, value)| (key.to_ascii_lowercase(), value.trim()))
        .collect();
    if path == "/media.mp4" {
        let mut file = tokio::fs::File::open(&routes.media)
            .await
            .map_err(|_| "fixture_media_open_failed")?;
        let length = file
            .metadata()
            .await
            .map_err(|_| "fixture_media_metadata_failed")?
            .len();
        let range = headers
            .get("range")
            .and_then(|value| parse_range(value, length));
        if headers.contains_key("range") && range.is_none() {
            let response = format!(
                "HTTP/1.1 416 Range Not Satisfiable\r\nContent-Range: bytes */{length}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            );
            stream
                .write_all(response.as_bytes())
                .await
                .map_err(|_| "fixture_write_failed")?;
            return Ok(());
        }
        let (start, end) = range.unwrap_or((0, length.saturating_sub(1)));
        let bytes = if length == 0 { 0 } else { end - start + 1 };
        let range_header = if range.is_some() {
            format!("Content-Range: bytes {start}-{end}/{length}\r\n")
        } else {
            String::new()
        };
        let response = format!(
            "HTTP/1.1 {}\r\nContent-Type: video/mp4\r\nContent-Length: {bytes}\r\nAccept-Ranges: bytes\r\nAccess-Control-Allow-Origin: *\r\n{range_header}Connection: close\r\n\r\n",
            if range.is_some() {
                "206 Partial Content"
            } else {
                "200 OK"
            }
        );
        stream
            .write_all(response.as_bytes())
            .await
            .map_err(|_| "fixture_write_failed")?;
        if method != "HEAD" {
            file.seek(std::io::SeekFrom::Start(start))
                .await
                .map_err(|_| "fixture_media_seek_failed")?;
            let mut limited = file.take(bytes);
            tokio::io::copy(&mut limited, &mut stream)
                .await
                .map_err(|_| "fixture_media_write_failed")?;
        }
        return Ok(());
    }
    let (content_type,body) = match path {
        "/outer" => ("text/html",format!("<!doctype html><iframe allow='autoplay' src='{}/middle'></iframe>",routes.second)),
        "/middle" => ("text/html",format!("<!doctype html><script>setTimeout(()=>{{let f=document.createElement('iframe');f.allow='autoplay';f.src='{}/video';document.body.appendChild(f)}},20)</script>",routes.first)),
        "/video" => ("text/html","<!doctype html><video autoplay controls crossorigin='anonymous' src='/media.mp4'><track kind='subtitles' srclang='vi' label='Fixture' src='/captions.vtt' default></video><script>const v=document.querySelector('video');v.volume=.5;v.play().catch(()=>{})</script>".to_owned()),
        "/captions.vtt" => ("text/vtt","WEBVTT\n\n00:00:00.000 --> 00:10:00.000\nNative fixture subtitle\n".to_owned()),
        _ => ("text/plain","fixture route unavailable".to_owned()),
    };
    let status = if matches!(path, "/outer" | "/middle" | "/video" | "/captions.vtt") {
        "200 OK"
    } else {
        "404 Not Found"
    };
    let response = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}; charset=utf-8\r\nContent-Length: {}\r\nAccess-Control-Allow-Origin: *\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream
        .write_all(response.as_bytes())
        .await
        .map_err(|_| "fixture_write_failed")?;
    if method != "HEAD" {
        stream
            .write_all(body.as_bytes())
            .await
            .map_err(|_| "fixture_write_failed")?;
    }
    Ok(())
}

fn parse_range(value: &str, length: u64) -> Option<(u64, u64)> {
    if length == 0 {
        return None;
    }
    let (start, end) = value.strip_prefix("bytes=")?.split_once('-')?;
    if start.is_empty() {
        let suffix = end.parse::<u64>().ok()?;
        return (suffix > 0).then_some((length.saturating_sub(suffix), length - 1));
    }
    let start = start.parse::<u64>().ok()?;
    let end = if end.is_empty() {
        length - 1
    } else {
        end.parse::<u64>().ok()?.min(length - 1)
    };
    (start < length && start <= end).then_some((start, end))
}
