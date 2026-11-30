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
//! pixels, codec bundle provenance, processes missed between snapshots or the release
//! platform matrix. Historical Electron reports are not inputs to this harness.
//! Linux CI may set `NEKOSTREAM_NATIVE_PRIVILEGED_PROC_PROBE=1` to permit a
//! bounded, read-only `sudo -n readlink` namespace probe for observed renderers
//! whose setuid sandbox prevents unprivileged /proc namespace reads. The player
//! and test remain unprivileged; failed probes leave sandbox proof unverified.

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
#[ignore = "requires a desktop and a freshly built native CEF helper"]
async fn native_iframe_ui_never_waits_for_load_or_manual_reveal() {
    finish(check_iframe_visibility().await);
}

#[cfg(target_os = "linux")]
#[tokio::test]
#[ignore = "requires X11 + a window manager, wmctrl, Python Xlib and a freshly built native CEF helper"]
async fn native_window_maximize_fullscreen_and_icon() {
    finish(check_native_window_controls().await);
}

#[cfg(target_os = "linux")]
async fn check_native_window_controls() -> SafeResult<()> {
    let private = tempfile::tempdir().map_err(|_| "private_directory_failed")?;
    let fixture = Fixture::start(private.path().join("unused.mp4")).await?;
    for provider in ["animevietsub", "anime47"] {
        let title = format!("NekoStream window fixture {provider}");
        let context = PlayerContext::new(
            &json!({"url":format!("{}/pending-player", fixture.first),
                "type":"iframe","provider":provider,"title":title}),
            None,
            private.path(),
            false,
        )
        .map_err(|_| "fixture_context_invalid")?;
        let handoff = PreparedContext::new(&context).map_err(|_| "private_handoff_failed")?;
        let port = TcpListener::bind("127.0.0.1:0")
            .await
            .map_err(|_| "debug_port_reservation_failed")?;
        let number = port
            .local_addr()
            .map_err(|_| "debug_port_reservation_failed")?
            .port();
        let helper = std::env::var_os("NEKOSTREAM_PLAYER_PATH")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("target/debug/nekostream-player"));
        let mut command = tokio::process::Command::new(helper);
        command
            .arg("--context-file")
            .arg(handoff.path())
            .arg("--profile-dir")
            .arg(private.path().join(provider))
            .arg(format!("--remote-debugging-port={number}"))
            .arg("--remote-debugging-address=127.0.0.1")
            .arg("--disable-features=LocalNetworkAccessChecks")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .kill_on_drop(true);
        if let Some(bundle) = std::env::var_os("NEKOSTREAM_CEF_DIR") {
            command
                .arg("--cef-dir")
                .arg(&bundle)
                .env("LD_LIBRARY_PATH", &bundle);
        }
        drop(port);
        let mut child = command.spawn().map_err(|_| "native_helper_launch_failed")?;
        let mut cdp = Cdp::connect(number, &mut child).await?;
        let deadline = Instant::now() + Duration::from_secs(12);
        let (shell, player) = loop {
            let mut player = None;
            for (context, _) in cdp.documents().await? {
                if cdp
                    .evaluate(&context, "!!document.getElementById('fixture-play')".into())
                    .await
                    .unwrap_or_default()
                    == true
                {
                    player = Some(context);
                }
            }
            if let (Some(shell), Some(player)) = (cdp.shell.clone(), player) {
                break (shell, player);
            }
            if Instant::now() >= deadline {
                return Err("window_fixture_not_ready");
            }
            sleep(Duration::from_millis(100)).await;
        };
        let windows = std::process::Command::new("wmctrl")
            .args(["-lp"])
            .output()
            .map_err(|_| "wmctrl_required")?;
        let listing = String::from_utf8_lossy(&windows.stdout);
        let window = listing
            .lines()
            .find_map(|line| {
                let fields: Vec<_> = line.split_whitespace().collect();
                (line.contains(&title)
                    && fields.get(2).and_then(|pid| pid.parse::<u32>().ok()) == child.id())
                .then(|| fields.first().map(|id| id.to_string()))
                .flatten()
            })
            .ok_or("native_window_not_found")?;
        // Read the actual WM capabilities/icon, not a JS approximation. This
        // fails on v2026.11.5 because its CEF delegate disables resize/maximize.
        native_x11(&window, "inspect")?;
        eprintln!("{provider}: native capabilities and icon present");
        wait_window(
            &mut cdp,
            &shell,
            "!window.__nekoWindowState?.fullscreen && window.__nekoWindowState?.maximized===false",
        )
        .await?;
        if cdp.evaluate(&shell, "(async()=>{const icon=await fetch('icons/neko.svg');return !document.getElementById('fullscreen').hidden && document.getElementById('fullscreen').getAttribute('aria-label')==='Toàn màn hình' && document.querySelector('link[rel=icon]').href.endsWith('icons/neko.svg') && icon.ok && (await icon.text()).includes('<title>NekoStream</title>');})()".into()).await? != true {
            return Err("fullscreen_control_or_favicon_missing");
        }
        eprintln!("{provider}: fullscreen button and favicon present");
        for action in ["maximize", "restore"] {
            native_x11(&window, action)?;
            let expected = if action == "maximize" {
                "true"
            } else {
                "false"
            };
            wait_window(&mut cdp, &shell, &format!("window.__nekoWindowState?.maximized==={expected} && !window.__nekoWindowState.fullscreen")).await?;
        }
        // A real X11 key must reach the browser while its cross-site frame has
        // focus; dispatching a DOM KeyboardEvent would not exercise native CEF.
        cdp.evaluate(
            &player,
            "document.getElementById('fixture-play').focus();true".into(),
        )
        .await?;
        native_x11(&window, "F11")?;
        wait_window(&mut cdp, &shell, "window.__nekoWindowState?.fullscreen && document.getElementById('fullscreen').getAttribute('aria-pressed')==='true'").await?;
        native_x11(&window, "Escape")?;
        wait_window(
            &mut cdp,
            &shell,
            "window.__nekoWindowState?.fullscreen===false",
        )
        .await?;

        eprintln!("{provider}: maximize/restore and native F11/Esc passed");
        // The floating shell button is available even when the iframe never
        // completes loading. Use real CDP pointer routing to click it.
        let point = cdp.evaluate(&shell, "(()=>{const r=document.getElementById('fullscreen').getBoundingClientRect();return {x:r.x+r.width/2,y:r.y+r.height/2};})()".into()).await?;
        for kind in ["mousePressed", "mouseReleased"] {
            cdp.command(
                "Input.dispatchMouseEvent",
                json!({"type":kind,"x":point["x"],"y":point["y"],"button":"left","clickCount":1}),
                &shell.session,
            )
            .await?;
        }
        wait_window(
            &mut cdp,
            &shell,
            "window.__nekoWindowState?.fullscreen===true",
        )
        .await?;
        native_x11(&window, "F11")?;
        wait_window(
            &mut cdp,
            &shell,
            "window.__nekoWindowState?.fullscreen===false",
        )
        .await?;

        eprintln!("{provider}: pointer fullscreen button and F11 exit passed");
        // Provider HTML fullscreen and F11 must share one native window state;
        // Esc must clear the DOM fullscreen element without closing the app.
        cdp.evaluate(
            &player,
            "document.getElementById('fixture-play').requestFullscreen().then(()=>true)".into(),
        )
        .await
        .map_err(|_| "provider_fullscreen_request_failed")?;
        wait_window(
            &mut cdp,
            &shell,
            "window.__nekoWindowState?.fullscreen===true",
        )
        .await?;
        native_x11(&window, "Escape")?;
        wait_window(
            &mut cdp,
            &shell,
            "window.__nekoWindowState?.fullscreen===false",
        )
        .await?;
        wait_window(&mut cdp, &player, "document.fullscreenElement===null").await?;
        native_x11(&window, "maximize")?;
        wait_window(
            &mut cdp,
            &shell,
            "window.__nekoWindowState?.maximized===true",
        )
        .await?;
        native_x11(&window, "F11")?;
        wait_window(
            &mut cdp,
            &shell,
            "window.__nekoWindowState?.fullscreen===true",
        )
        .await?;
        native_x11(&window, "Escape")?;
        wait_window(&mut cdp, &shell, "window.__nekoWindowState?.fullscreen===false && window.__nekoWindowState.maximized===true").await?;
        if child
            .try_wait()
            .map_err(|_| "native_wait_failed")?
            .is_some()
        {
            return Err("escape_closed_fullscreen_player");
        }
        cdp.close_shell().await?;
        if !timeout(Duration::from_secs(10), child.wait())
            .await
            .map_err(|_| "native_close_timed_out")?
            .map_err(|_| "native_wait_failed")?
            .success()
        {
            return Err("native_close_failed");
        }
        eprintln!(
            "{provider}: native resize/maximize/restore, N icon, F11, button/iframe fullscreen, Esc and maximized restore passed"
        );
    }
    Ok(())
}

#[cfg(target_os = "linux")]
async fn wait_window(cdp: &mut Cdp, context: &Context, expression: &str) -> SafeResult<()> {
    let deadline = Instant::now() + Duration::from_secs(6);
    loop {
        if cdp.evaluate(context, expression.into()).await? == true {
            return Ok(());
        }
        if Instant::now() >= deadline {
            eprintln!("window assertion: {expression}");
            return Err("native_window_state_timeout");
        }
        sleep(Duration::from_millis(80)).await;
    }
}

#[cfg(target_os = "linux")]
fn native_x11(window: &str, action: &str) -> SafeResult<()> {
    let script = r#"
import subprocess, sys, time
from Xlib import X, XK, display
from Xlib.ext import xtest
window_id, action = sys.argv[1:]
d = display.Display()
w = d.create_resource_object('window', int(window_id, 16))
if action == 'inspect':
    allowed = w.get_full_property(d.intern_atom('_NET_WM_ALLOWED_ACTIONS'), X.AnyPropertyType)
    names = {d.get_atom_name(int(a)) for a in allowed.value} if allowed else set()
    assert {'_NET_WM_ACTION_RESIZE','_NET_WM_ACTION_MAXIMIZE_HORZ','_NET_WM_ACTION_MAXIMIZE_VERT'}.issubset(names), names
    icon = w.get_full_property(d.intern_atom('_NET_WM_ICON'), X.AnyPropertyType)
    assert icon is not None and len(icon.value) > 1024, 'native icon missing'
elif action in ('maximize','restore'):
    op = 'add' if action == 'maximize' else 'remove'
    subprocess.run(['wmctrl','-ir',window_id,'-b',op+',maximized_vert,maximized_horz'],check=True)
else:
    subprocess.run(['wmctrl','-ia',window_id],check=True)
    time.sleep(.15)
    code = d.keysym_to_keycode(XK.string_to_keysym(action))
    xtest.fake_input(d, X.KeyPress, code)
    xtest.fake_input(d, X.KeyRelease, code)
    d.sync()
d.close()
"#;
    let result = std::process::Command::new("python3")
        .args(["-c", script, window, action])
        .output()
        .map_err(|_| "x11_test_tools_required")?;
    if !result.status.success() {
        eprintln!("X11 {action}: {}", String::from_utf8_lossy(&result.stderr));
        return Err("native_window_capability_or_action_failed");
    }
    Ok(())
}

async fn check_iframe_visibility() -> SafeResult<()> {
    let private = tempfile::tempdir().map_err(|_| "private_directory_failed")?;
    // No media/codec is needed: this reproduces a usable provider UI whose
    // image never finishes loading, plus an unrelated failed nested frame.
    let fixture = Fixture::start(private.path().join("unused.mp4")).await?;
    for provider in ["animevietsub", "anime47"] {
        let context = PlayerContext::new(
            &json!({"url":format!("{}/pending-player", fixture.first),
                "type":"iframe","provider":provider}),
            None,
            private.path(),
            false,
        )
        .map_err(|_| "fixture_context_invalid")?;
        let handoff = PreparedContext::new(&context).map_err(|_| "private_handoff_failed")?;
        let port = TcpListener::bind("127.0.0.1:0")
            .await
            .map_err(|_| "debug_port_reservation_failed")?;
        let number = port
            .local_addr()
            .map_err(|_| "debug_port_reservation_failed")?
            .port();
        let helper = std::env::var_os("NEKOSTREAM_PLAYER_PATH")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("target/debug/nekostream-player"));
        let mut command = tokio::process::Command::new(helper);
        command
            .arg("--context-file")
            .arg(handoff.path())
            .arg("--profile-dir")
            .arg(private.path().join(provider))
            .arg(format!("--remote-debugging-port={number}"))
            .arg("--remote-debugging-address=127.0.0.1")
            .arg("--disable-features=LocalNetworkAccessChecks")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .kill_on_drop(true);
        if let Some(bundle) = std::env::var_os("NEKOSTREAM_CEF_DIR") {
            command.arg("--cef-dir").arg(&bundle);
            #[cfg(target_os = "linux")]
            command.env("LD_LIBRARY_PATH", &bundle);
        }
        drop(port);
        let mut child = command.spawn().map_err(|_| "native_helper_launch_failed")?;
        let mut cdp = Cdp::connect(number, &mut child).await?;
        let deadline = Instant::now() + Duration::from_secs(12);
        let player = loop {
            let mut found = None;
            for (context, _) in cdp.documents().await? {
                if cdp
                    .evaluate(&context, "!!document.getElementById('fixture-play')".into())
                    .await
                    .unwrap_or_default()
                    == true
                {
                    found = Some(context);
                    break;
                }
            }
            if let Some(context) = found {
                break context;
            }
            if Instant::now() >= deadline {
                return Err("provider_ui_not_created");
            }
            sleep(Duration::from_millis(100)).await;
        };
        let shell = cdp.shell.clone().ok_or("trusted_shell_not_found")?;
        let visible = "document.getElementById('feedback').hidden && document.elementFromPoint(innerWidth/2,innerHeight/2)?.tagName==='IFRAME'";
        if cdp.evaluate(&shell, visible.into()).await? != true {
            return Err("provider_ui_covered_before_load");
        }
        // Exercise the real pointer route through the shell and cross-site
        // iframe instead of clicking the button through Runtime.evaluate.
        cdp.command(
            "Input.dispatchMouseEvent",
            json!({"type":"mousePressed","x":100,"y":100,"button":"left","clickCount":1}),
            &shell.session,
        )
        .await?;
        cdp.command(
            "Input.dispatchMouseEvent",
            json!({"type":"mouseReleased","x":100,"y":100,"button":"left","clickCount":1}),
            &shell.session,
        )
        .await?;
        if cdp
            .evaluate(&player, "document.body.dataset.clicked==='yes'".into())
            .await?
            != true
        {
            return Err("provider_ui_not_clickable");
        }
        // The 15s shell deadline must not re-cover an iframe with pending load.
        sleep(Duration::from_secs(16)).await;
        if cdp.evaluate(&shell, visible.into()).await? != true {
            return Err("provider_ui_covered_after_timeout");
        }
        if cdp
            .evaluate(&player, "document.readyState!=='complete'".into())
            .await?
            != true
        {
            return Err("fixture_did_not_hold_iframe_load");
        }
        let nonmodal = "window.__nekoSetState({kind:'error'}); document.elementFromPoint(innerWidth/2,innerHeight/2)?.tagName==='IFRAME'";
        if cdp.evaluate(&shell, nonmodal.into()).await? != true {
            return Err("error_banner_covered_provider_ui");
        }
        cdp.close_shell().await?;
        if !timeout(Duration::from_secs(10), child.wait())
            .await
            .map_err(|_| "native_close_timed_out")?
            .map_err(|_| "native_wait_failed")?
            .success()
        {
            return Err("native_close_failed");
        }
        eprintln!(
            "{provider}: pending iframe visible and clickable before/after timeout; errors remain nonmodal"
        );
    }
    Ok(())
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

fn inspect_process_tree(root_pid: Option<u32>, renderer_pids: &HashSet<u32>) -> ProcessProbe {
    let Some(root_pid) = root_pid else {
        return ProcessProbe::default();
    };
    #[cfg(target_os = "linux")]
    {
        inspect_linux_process_tree(root_pid, renderer_pids)
    }
    #[cfg(target_os = "windows")]
    {
        inspect_windows_process_tree(root_pid, renderer_pids)
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        let _ = (root_pid, renderer_pids);
        ProcessProbe::default()
    }
}

#[cfg(target_os = "linux")]
fn inspect_linux_process_tree(root_pid: u32, renderer_pids: &HashSet<u32>) -> ProcessProbe {
    let mut processes = HashMap::<u32, ProcessEntry>::new();
    let Ok(entries) = std::fs::read_dir("/proc") else {
        return ProcessProbe {
            root_pid: Some(root_pid),
            ..ProcessProbe::default()
        };
    };
    for entry in entries.flatten() {
        let Some(pid) = entry
            .file_name()
            .to_str()
            .and_then(|value| value.parse::<u32>().ok())
        else {
            continue;
        };
        let Ok(stat) = std::fs::read_to_string(entry.path().join("stat")) else {
            continue;
        };
        // comm may contain spaces; ppid is the second field after its final ')'.
        let Some(close) = stat.rfind(')') else {
            continue;
        };
        let Some(parent_pid) = stat[close + 1..]
            .split_whitespace()
            .nth(1)
            .and_then(|value| value.parse().ok())
        else {
            continue;
        };
        let status = std::fs::read_to_string(entry.path().join("status")).unwrap_or_default();
        let field = |name: &str| {
            status
                .lines()
                .find_map(|line| line.strip_prefix(name).map(str::trim))
        };
        // Linux zygote children can retain --type=zygote in argv. Browser
        // SystemInfo.getProcessInfo supplies their actual role without exposing
        // any private handoff paths or provider command-line arguments.
        let renderer = renderer_pids.contains(&pid);
        let namespace = |name: &str| {
            std::fs::read_link(entry.path().join("ns").join(name))
                .ok()
                .map(|value| value.to_string_lossy().into_owned())
        };
        processes.insert(
            pid,
            ProcessEntry {
                pid,
                parent_pid,
                name: stat[..close]
                    .split_once('(')
                    .map_or_else(|| "unknown".to_owned(), |(_, name)| name.to_owned()),
                renderer,
                start_identity: stat[close + 1..]
                    .split_whitespace()
                    .nth(19)
                    .map(str::to_owned),
                no_new_privs: field("NoNewPrivs:")
                    .and_then(|value| value.parse::<u8>().ok())
                    .map(|value| value == 1),
                seccomp_mode: field("Seccomp:").and_then(|value| value.parse().ok()),
                seccomp_filters: field("Seccomp_filters:").and_then(|value| value.parse().ok()),
                effective_capabilities: field("CapEff:")
                    .and_then(|value| u64::from_str_radix(value, 16).ok()),
                pid_namespace: namespace("pid"),
                network_namespace: namespace("net"),
                user_namespace: namespace("user"),
                ..ProcessEntry::default()
            },
        );
    }
    let root = processes.get(&root_pid).cloned();
    let root_observed = root.is_some();
    let mut descendants = Vec::new();
    let mut visited = HashSet::from([root_pid]);
    let mut frontier = vec![root_pid];
    while let Some(parent_pid) = frontier.pop() {
        for process in processes
            .values()
            .filter(|process| process.parent_pid == parent_pid)
        {
            if visited.insert(process.pid) {
                frontier.push(process.pid);
                descendants.push(process.clone());
            }
        }
    }
    if std::env::var("NEKOSTREAM_NATIVE_PRIVILEGED_PROC_PROBE").as_deref() == Ok("1") {
        for process in &mut descendants {
            if process.renderer
                && (process.pid_namespace.is_none() || process.network_namespace.is_none())
            {
                complete_linux_renderer_namespaces(process);
            }
        }
    }
    let renderers: Vec<_> = descendants
        .iter()
        .filter(|process| process.renderer)
        .collect();
    // NNP and seccomp can be inherited from the runner/container. Require a
    // renderer-specific additional filter plus separate PID and network
    // namespaces relative to the browser root, and no effective capabilities.
    let sandboxed_renderer_count = root.as_ref().map_or(0, |root| {
        renderers
            .iter()
            .filter(|renderer| linux_renderer_sandboxed(renderer, root))
            .count()
    });
    ProcessProbe {
        root_pid: Some(root_pid),
        root_observed,
        root,
        descendant_count: descendants.len(),
        renderer_count: renderers.len(),
        sandboxed_renderer_count,
        no_new_privs_descendant: descendants
            .iter()
            .any(|process| process.no_new_privs == Some(true)),
        platform_sandbox_signal: !renderers.is_empty()
            && sandboxed_renderer_count == renderers.len(),
        descendants,
        ..ProcessProbe::default()
    }
}

#[cfg(target_os = "linux")]
fn complete_linux_renderer_namespaces(process: &mut ProcessEntry) {
    // Setuid Chromium marks sandboxed processes non-dumpable, so readlink on
    // their namespace handles can need CAP_SYS_PTRACE even for the same UID.
    // Elevate only this fixed read-only executable, never the helper/test or a
    // shell. PID arguments originate in the observed tree and CDP renderer set.
    let identity_matches = || {
        std::fs::read_to_string(format!("/proc/{}/stat", process.pid))
            .ok()
            .and_then(|stat| {
                let close = stat.rfind(')')?;
                stat[close + 1..]
                    .split_whitespace()
                    .nth(19)
                    .map(str::to_owned)
            })
            .zip(process.start_identity.as_ref())
            .is_some_and(|(actual, expected)| actual == *expected)
    };
    if !identity_matches() {
        return;
    }
    let paths = ["pid", "net", "user"].map(|name| format!("/proc/{}/ns/{name}", process.pid));
    let Ok(output) = std::process::Command::new("/usr/bin/timeout")
        .args(["2s", "/usr/bin/sudo", "-n", "--", "/usr/bin/readlink", "--"])
        .args(paths)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
    else {
        return;
    };
    if !output.status.success() || !identity_matches() {
        return;
    }
    let Ok(namespaces) = std::str::from_utf8(&output.stdout) else {
        return;
    };
    let Some([pid, network, user]) = parse_linux_namespace_probe(namespaces) else {
        return;
    };
    process.pid_namespace = Some(pid);
    process.network_namespace = Some(network);
    process.user_namespace = Some(user);
    process.privileged_namespace_probe = true;
}

#[cfg(any(target_os = "linux", test))]
fn parse_linux_namespace_probe(output: &str) -> Option<[String; 3]> {
    let values: Vec<_> = output.lines().collect();
    if values.len() != 3 {
        return None;
    }
    for (value, kind) in values.iter().zip(["pid", "net", "user"]) {
        let id = value
            .strip_prefix(&format!("{kind}:["))?
            .strip_suffix(']')?;
        if id.is_empty() || !id.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
    }
    Some([values[0].into(), values[1].into(), values[2].into()])
}

#[test]
fn linux_namespace_probe_rejects_partial_or_unexpected_output() {
    assert!(parse_linux_namespace_probe("pid:[1]\nnet:[2]\nuser:[3]\n").is_some());
    for invalid in [
        "pid:[1]\nnet:[2]\n",
        "pid:[1]\nnet:[2]\nuser:[3]\nextra\n",
        "pid:[1]\nuser:[2]\nnet:[3]\n",
        "pid:[1]\nnet:[unknown]\nuser:[3]\n",
        "pid:[1]\nnet:[]\nuser:[3]\n",
    ] {
        assert!(parse_linux_namespace_probe(invalid).is_none());
    }
}

#[cfg(target_os = "windows")]
fn inspect_windows_process_tree(root_pid: u32, renderer_pids: &HashSet<u32>) -> ProcessProbe {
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

  const uint QueryInformation = 0x0400;
  const uint QueryLimited = 0x1000;
  const uint TokenQuery = 0x0008;
  const int TokenIntegrityLevel = 25;
  [DllImport("advapi32.dll", SetLastError=true)] static extern bool IsTokenRestricted(IntPtr token);
  const int PolicyDynamicCode = 2;
  const int PolicyStrictHandle = 3;
  const int PolicyExtensionPoint = 6;
  const int PolicyControlFlowGuard = 7;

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
      return ridPtr == IntPtr.Zero ? (int?)null : Marshal.ReadInt32(ridPtr);
    } finally { Marshal.FreeHGlobal(buffer); }
  }
  static uint? Mitigation(IntPtr process, int policy) {
    // These four PROCESS_MITIGATION_*_POLICY structs contain one DWORD.
    IntPtr buffer = Marshal.AllocHGlobal(4);
    try {
      Marshal.WriteInt32(buffer, 0);
      if (!GetProcessMitigationPolicy(process, policy, buffer, 4)) return null;
      return unchecked((uint)Marshal.ReadInt32(buffer));
    } finally { Marshal.FreeHGlobal(buffer); }
  }
  public static object Inspect(uint pid) {
    IntPtr process = OpenProcess(QueryInformation | QueryLimited, false, pid);
    if (process == IntPtr.Zero) process = OpenProcess(QueryLimited, false, pid);
    if (process == IntPtr.Zero) return null;
    try {
      IntPtr token;
      if (!OpenProcessToken(process, TokenQuery, out token)) return null;
      try {
        bool inJob;
        bool? job = IsProcessInJob(process, IntPtr.Zero, out inJob) ? inJob : (bool?)null;
        uint flags = 0;
        uint? value;
        value = Mitigation(process, PolicyDynamicCode); if (value.HasValue) flags |= value.Value;
        value = Mitigation(process, PolicyStrictHandle); if (value.HasValue) flags |= value.Value;
        value = Mitigation(process, PolicyExtensionPoint); if (value.HasValue) flags |= value.Value;
        value = Mitigation(process, PolicyControlFlowGuard); if (value.HasValue) flags |= value.Value;
        return new {
          TokenRestricted = IsTokenRestricted(token),
          InJob = job,
          IntegrityRid = IntegrityRid(token),
          MitigationFlags = flags
        };
      } finally { CloseHandle(token); }
    } finally { CloseHandle(process); }
  }
}
'@
# Inspect only the requested tree; do not emit any process command line.
$all = @(Get-CimInstance Win32_Process)
$ids = [System.Collections.Generic.HashSet[uint32]]::new()
[void]$ids.Add([uint32]$env:NEKOSTREAM_PROBE_ROOT_PID)
do {
  $added = $false
  foreach ($candidate in $all) {
    if ($ids.Contains([uint32]$candidate.ParentProcessId)) {
      if ($ids.Add([uint32]$candidate.ProcessId)) { $added = $true }
    }
  }
} while ($added)
$records = @($all | Where-Object { $ids.Contains([uint32]$_.ProcessId) } | ForEach-Object {
  [pscustomobject]@{
    ProcessId = $_.ProcessId
    ParentProcessId = $_.ParentProcessId
    Name = $_.Name
    StartIdentity = [string]$_.CreationDate.ToUniversalTime().Ticks
    Security = [NativeSandboxProbe]::Inspect([uint32]$_.ProcessId)
  }
})
ConvertTo-Json -InputObject $records -Compress -Depth 4
"#;
    let output = std::process::Command::new("powershell.exe")
        .env("NEKOSTREAM_PROBE_ROOT_PID", root_pid.to_string())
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
    let mut processes = HashMap::<u32, ProcessEntry>::new();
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
        let security = serde_json::from_value::<SecurityProbe>(record["Security"].clone()).ok();
        processes.insert(
            pid,
            ProcessEntry {
                pid,
                parent_pid,
                name: record["Name"].as_str().unwrap_or("unknown").to_owned(),
                renderer: renderer_pids.contains(&pid),
                start_identity: record["StartIdentity"]
                    .as_str()
                    .filter(|identity| identity.parse::<u64>().is_ok_and(|value| value > 0))
                    .map(str::to_owned),
                token_restricted: security.as_ref().and_then(|value| value.token_restricted),
                in_job: security.as_ref().and_then(|value| value.in_job),
                integrity_rid: security.as_ref().and_then(|value| value.integrity_rid),
                mitigation_flags: security.as_ref().and_then(|value| value.mitigation_flags),
                ..ProcessEntry::default()
            },
        );
    }
    let root = processes.get(&root_pid).cloned();
    let root_observed = root.is_some();
    let descendants = windows_process_tree_descendants(root_pid, &processes);
    let renderers: Vec<_> = descendants
        .iter()
        .filter(|process| process.renderer)
        .collect();
    // Job membership alone can be inherited from a CI runner. Require all
    // properties on each renderer PID, including a restricted low-integrity
    // token strictly below the browser's integrity level.
    let sandboxed_renderer_count = root.as_ref().map_or(0, |root| {
        renderers
            .iter()
            .filter(|renderer| windows_renderer_sandboxed(renderer, root))
            .count()
    });
    ProcessProbe {
        root_pid: Some(root_pid),
        root_observed,
        root,
        descendant_count: descendants.len(),
        renderer_count: renderers.len(),
        sandboxed_renderer_count,
        restricted_token_descendant: descendants
            .iter()
            .any(|process| process.token_restricted == Some(true)),
        job_descendant: descendants
            .iter()
            .any(|process| process.in_job == Some(true)),
        mitigation_descendant: descendants
            .iter()
            .any(|process| process.mitigation_flags.is_some_and(|flags| flags != 0)),
        platform_sandbox_signal: !renderers.is_empty()
            && sandboxed_renderer_count == renderers.len(),
        descendants,
        ..ProcessProbe::default()
    }
}

#[cfg(any(target_os = "windows", test))]
fn windows_process_tree_descendants(
    root_pid: u32,
    processes: &HashMap<u32, ProcessEntry>,
) -> Vec<ProcessEntry> {
    let mut descendants = Vec::new();
    let mut visited = HashSet::from([root_pid]);
    let mut frontier = vec![root_pid];
    while let Some(parent_pid) = frontier.pop() {
        let Some(parent) = processes.get(&parent_pid) else {
            continue;
        };
        for process in processes.values().filter(|process| {
            if process.parent_pid != parent_pid {
                return false;
            }
            // Windows retains the numeric ParentProcessId after a parent exits.
            // That ID can later belong to CEF, so an older process is not its
            // child even when the stored parent PID matches. Unknown identities
            // remain in the sample, where exit verification fails closed.
            let identity =
                |entry: &ProcessEntry| entry.start_identity.as_deref()?.parse::<u64>().ok();
            !identity(process)
                .zip(identity(parent))
                .is_some_and(|(child, parent)| child < parent)
        }) {
            if visited.insert(process.pid) {
                frontier.push(process.pid);
                descendants.push(process.clone());
            }
        }
    }
    descendants
}

// Compare process creation identity as well as PID; a reused PID is not a leak
// from this run. Query failures remain unverified rather than becoming exits.
fn sampled_processes_remaining(sampled: &[&ProcessEntry]) -> SafeResult<Vec<u32>> {
    if sampled.is_empty()
        || sampled
            .iter()
            .any(|process| process.start_identity.is_none())
    {
        return Err("process_creation_identity_unavailable");
    }
    #[cfg(target_os = "linux")]
    {
        let mut remaining = Vec::new();
        for process in sampled {
            let stat = match std::fs::read_to_string(format!("/proc/{}/stat", process.pid)) {
                Ok(stat) => stat,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
                Err(_) => return Err("process_exit_query_failed"),
            };
            let close = stat.rfind(')').ok_or("process_exit_query_failed")?;
            let identity = stat[close + 1..]
                .split_whitespace()
                .nth(19)
                .ok_or("process_exit_query_failed")?;
            if process.start_identity.as_deref() == Some(identity) {
                remaining.push(process.pid);
            }
        }
        Ok(remaining)
    }
    #[cfg(target_os = "windows")]
    {
        const SCRIPT: &str = r#"
$records = @(Get-CimInstance Win32_Process | ForEach-Object {
  [pscustomobject]@{Pid=$_.ProcessId;StartIdentity=[string]$_.CreationDate.ToUniversalTime().Ticks}
})
ConvertTo-Json -InputObject $records -Compress
"#;
        let output = std::process::Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command", SCRIPT])
            .output()
            .map_err(|_| "process_exit_query_failed")?;
        if !output.status.success() {
            return Err("process_exit_query_failed");
        }
        let records: Vec<Value> =
            serde_json::from_slice(&output.stdout).map_err(|_| "process_exit_query_failed")?;
        Ok(sampled
            .iter()
            .filter(|process| {
                records.iter().any(|record| {
                    record["Pid"].as_u64() == Some(u64::from(process.pid))
                        && record["StartIdentity"].as_str() == process.start_identity.as_deref()
                })
            })
            .map(|process| process.pid)
            .collect())
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        let _ = sampled;
        Err("process_exit_query_unsupported")
    }
}

async fn verify_sampled_tree_exit(probe: &mut ProcessProbe) {
    let sampled: Vec<_> = probe.root.iter().chain(probe.descendants.iter()).collect();
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let Ok(remaining) = sampled_processes_remaining(&sampled) else {
            return;
        };
        let exited = remaining.is_empty();
        probe.sampled_processes_remaining = Some(remaining);
        if exited {
            probe.sampled_tree_exit_verified = true;
            return;
        }
        if Instant::now() >= deadline {
            return;
        }
        sleep(Duration::from_millis(200)).await;
    }
}

#[cfg(any(target_os = "linux", test))]
fn linux_renderer_sandboxed(renderer: &ProcessEntry, root: &ProcessEntry) -> bool {
    renderer.renderer
        && renderer.no_new_privs == Some(true)
        && renderer.seccomp_mode == Some(2)
        && renderer.effective_capabilities == Some(0)
        && renderer
            .seccomp_filters
            .zip(root.seccomp_filters)
            .is_some_and(|(child, parent)| child > parent)
        && renderer
            .pid_namespace
            .as_ref()
            .zip(root.pid_namespace.as_ref())
            .is_some_and(|(child, parent)| child != parent)
        && renderer
            .network_namespace
            .as_ref()
            .zip(root.network_namespace.as_ref())
            .is_some_and(|(child, parent)| child != parent)
}

#[cfg(any(target_os = "windows", test))]
fn windows_renderer_sandboxed(renderer: &ProcessEntry, root: &ProcessEntry) -> bool {
    renderer.renderer
        && renderer.token_restricted == Some(true)
        && renderer.in_job == Some(true)
        && renderer
            .integrity_rid
            .zip(root.integrity_rid)
            .is_some_and(|(child, parent)| child <= 4096 && child < parent)
        && renderer.mitigation_flags.is_some_and(|flags| flags != 0)
}

#[test]
fn inherited_runner_restrictions_do_not_establish_linux_renderer_sandbox() {
    let root = ProcessEntry {
        no_new_privs: Some(true),
        seccomp_mode: Some(2),
        seccomp_filters: Some(1),
        effective_capabilities: Some(0),
        pid_namespace: Some("pid:[1]".into()),
        network_namespace: Some("net:[2]".into()),
        ..ProcessEntry::default()
    };
    let mut renderer = ProcessEntry {
        renderer: true,
        ..root.clone()
    };
    assert!(!linux_renderer_sandboxed(&renderer, &root));
    renderer.seccomp_filters = Some(2);
    assert!(!linux_renderer_sandboxed(&renderer, &root));
    renderer.pid_namespace = Some("pid:[3]".into());
    renderer.network_namespace = Some("net:[4]".into());
    assert!(linux_renderer_sandboxed(&renderer, &root));
    renderer.effective_capabilities = Some(1);
    assert!(!linux_renderer_sandboxed(&renderer, &root));
}

#[cfg(target_os = "linux")]
#[test]
fn process_exit_check_distinguishes_running_process_and_reused_pid() {
    let own_pid = std::process::id();
    let snapshot = inspect_linux_process_tree(own_pid, &HashSet::new());
    let running = snapshot.root.unwrap();
    assert_eq!(sampled_processes_remaining(&[&running]), Ok(vec![own_pid]));
    let reused = ProcessEntry {
        start_identity: Some("different-creation-identity".into()),
        ..running
    };
    assert_eq!(sampled_processes_remaining(&[&reused]), Ok(vec![]));
    assert!(sampled_processes_remaining(&[&ProcessEntry::default()]).is_err());
}

#[test]
fn windows_process_tree_excludes_older_process_with_reused_parent_pid() {
    let entry = |pid, parent_pid, identity: &str| ProcessEntry {
        pid,
        parent_pid,
        start_identity: Some(identity.into()),
        ..ProcessEntry::default()
    };
    // Actual CI failure: the compiler daemon retained an exited parent's ID,
    // which was then reused for a new CEF utility process minutes later.
    let root = entry(3704, 5616, "639314738114919120");
    let child = entry(2736, 3704, "639314738160441320");
    let compiler = entry(860, 2736, "639314735617468620");
    let grandchild = entry(9000, 2736, "639314738170441320");
    let mut unknown = entry(9001, 2736, "");
    unknown.start_identity = None;
    let processes = [root, child, compiler, grandchild, unknown]
        .into_iter()
        .map(|process| (process.pid, process))
        .collect();
    let descendants = windows_process_tree_descendants(3704, &processes);
    let ids: HashSet<_> = descendants.iter().map(|process| process.pid).collect();
    assert_eq!(ids, HashSet::from([2736, 9000, 9001]));
    let uncertain = descendants
        .iter()
        .find(|process| process.pid == 9001)
        .unwrap();
    assert!(sampled_processes_remaining(&[uncertain]).is_err());
}

#[test]
fn windows_renderer_requires_restrictions_on_the_same_process() {
    let root = ProcessEntry {
        integrity_rid: Some(8192),
        ..ProcessEntry::default()
    };
    let mut renderer = ProcessEntry {
        renderer: true,
        token_restricted: Some(true),
        in_job: Some(true),
        integrity_rid: Some(4096),
        mitigation_flags: Some(1),
        ..ProcessEntry::default()
    };
    assert!(windows_renderer_sandboxed(&renderer, &root));
    renderer.integrity_rid = Some(8192);
    assert!(!windows_renderer_sandboxed(&renderer, &root));
    renderer.integrity_rid = Some(4096);
    renderer.token_restricted = Some(false);
    assert!(!windows_renderer_sandboxed(&renderer, &root));
    renderer.token_restricted = Some(true);
    renderer.in_job = None;
    assert!(!windows_renderer_sandboxed(&renderer, &root));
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
    shell_viewport_uncovered: bool,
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
    provider_discovery: Option<Value>,
    provider_origin: Option<String>,
    server: Option<&'static str>,
    fresh_stream_resolved: bool,
    source_type: Option<&'static str>,
    advertised_subtitle_tracks: usize,
    session_read_only: bool,
    authenticated_session_used: bool,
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
    network_diagnostics: NetworkDiagnostics,
    last_observed_media: Vec<Media>,
    process_probe: ProcessProbe,
    closing_process_probe: ProcessProbe,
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
    root: Option<ProcessEntry>,
    renderer_count: usize,
    sandboxed_renderer_count: usize,
    descendant_count: usize,
    descendants: Vec<ProcessEntry>,
    no_new_privs_descendant: bool,
    restricted_token_descendant: bool,
    job_descendant: bool,
    mitigation_descendant: bool,
    platform_sandbox_signal: bool,
    closing_renderer_count: Option<usize>,
    closing_sandboxed_renderer_count: Option<usize>,
    sampled_tree_exit_verified: bool,
    sampled_processes_remaining: Option<Vec<u32>>,
}

#[derive(Default, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ProcessEntry {
    pid: u32,
    parent_pid: u32,
    name: String,
    renderer: bool,
    start_identity: Option<String>,
    no_new_privs: Option<bool>,
    seccomp_mode: Option<u8>,
    seccomp_filters: Option<u32>,
    effective_capabilities: Option<u64>,
    pid_namespace: Option<String>,
    network_namespace: Option<String>,
    user_namespace: Option<String>,
    privileged_namespace_probe: bool,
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
            provider_discovery: None,
            provider_origin: None,
            server: None,
            fresh_stream_resolved: false,
            source_type: None,
            advertised_subtitle_tracks: 0,
            session_read_only: true,
            authenticated_session_used: false,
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
            network_diagnostics: NetworkDiagnostics::default(),
            last_observed_media: Vec::new(),
            process_probe: ProcessProbe::default(),
            closing_process_probe: ProcessProbe::default(),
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
                "process exit checks cover creation identities from startup and closing snapshots",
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
            Ok("animehay") => "animehay",
            Ok("animetvn") => "animetvn",
            _ => return Err("provider_must_be_anime47_animevietsub_animehay_or_animetvn"),
        };
        let server = match std::env::var("NEKOSTREAM_NATIVE_SERVER")
            .map(|s| s.to_ascii_uppercase())
            .as_deref()
        {
            Ok("NF") => "NF",
            Ok("FE") => "FE",
            Ok("HY") => "HY",
            Ok("HDX") => "HDX",
            Ok("DU") => "DU",
            Ok("AHS") => "AHS",
            Ok("#4-HYD" | "HYD") if provider == "animetvn" => "#4-HYD",
            Ok("#1-TVN" | "TVN") if provider == "animetvn" => "#1-TVN",
            _ => return Err("unsupported_native_test_server"),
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
        // CI may provide the user's authorized session through a private,
        // short-lived file. Never accept credentials in argv/report fields.
        let session = if let Some(path) = std::env::var_os("NEKOSTREAM_NATIVE_SESSION_FILE") {
            if !matches!(provider, "anime47" | "animehay" | "animetvn") {
                return Err("portable_session_only_supported_for_anime47_animehay_or_animetvn");
            }
            let bytes = std::fs::read(path).map_err(|_| "private_session_read_failed")?;
            if bytes.len() > 1024 * 1024 {
                return Err("private_session_too_large");
            }
            let value: Value =
                serde_json::from_slice(&bytes).map_err(|_| "private_session_invalid")?;
            if !value.is_object() {
                return Err("private_session_invalid");
            }
            Some(value)
        } else {
            store.auth_session(provider)
        };
        report.authenticated_session_used = session.as_ref().is_some_and(|value| {
            value["sessionStorageState"]["access_token"]
                .as_str()
                .is_some_and(|token| !token.is_empty())
                || value["localStorageState"]["refresh_token"]
                    .as_str()
                    .is_some_and(|token| !token.is_empty())
                || (matches!(provider, "animehay" | "animetvn")
                    && value["cookies"]
                        .as_array()
                        .is_some_and(|cookies| !cookies.is_empty()))
        });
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
            session.clone(),
            isolated.path().to_owned(),
        )
        .map_err(|_| "provider_client_failed")?;
        let operation = async {
            if matches!(provider, "animevietsub" | "animehay" | "animetvn") {
                report.provider_discovery = Some(client.discover(false).await);
            }
            // This is the configured public origin only, with all path/query
            // data stripped. No playback or signed media URL reaches reports.
            report.provider_origin = url::Url::parse(&client.base_url().await)
                .ok()
                .map(|origin| origin.origin().ascii_serialization());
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
            if (matches!(server, "HDX" | "DU") || matches!(provider, "animehay" | "animetvn"))
                && stream["type"] != "iframe"
            {
                return Err("iframe_server_did_not_resolve_as_iframe");
            }
            let subtitles_required = stream["subtitles"]
                .as_array()
                .is_some_and(|tracks| !tracks.is_empty())
                || std::env::var("NEKOSTREAM_NATIVE_REQUIRE_SUBTITLES")
                    .is_ok_and(|value| value == "1");
            // Token refresh persists only to the private provider store. Use
            // that refreshed snapshot when present, keeping source data read-only.
            let playback_session = Storage::new(isolated.path().to_owned())
                .auth_session(provider)
                .or_else(|| session.clone());
            let context = PlayerContext::new(&stream, playback_session, isolated.path(), false)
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

async fn renderer_process_ids(cdp: &mut Cdp) -> HashSet<u32> {
    cdp.command("SystemInfo.getProcessInfo", json!({}), "")
        .await
        .unwrap_or_default()["processInfo"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|process| process["type"] == "renderer")
        .filter_map(|process| {
            process["id"]
                .as_u64()
                .and_then(|pid| u32::try_from(pid).ok())
        })
        .collect()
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
        .env_remove("NEKOSTREAM_NATIVE_SESSION_FILE")
        .arg("--context-file")
        .arg(handoff.path())
        .arg(format!("--remote-debugging-port={port}"))
        .arg("--remote-debugging-address=127.0.0.1")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    if let Some(bundle) = std::env::var_os("NEKOSTREAM_CEF_DIR") {
        command.arg("--cef-dir").arg(&bundle);
        // --cef-dir selects resources after process startup. The ELF loader
        // has already resolved libcef by then; prefer the explicitly selected
        // bundle over a stale cargo-built upstream libcef beside the helper.
        #[cfg(target_os = "linux")]
        {
            let mut paths = vec![PathBuf::from(bundle)];
            if let Some(existing) = std::env::var_os("LD_LIBRARY_PATH") {
                paths.extend(std::env::split_paths(&existing));
            }
            command.env(
                "LD_LIBRARY_PATH",
                std::env::join_paths(paths).map_err(|_| "cef_library_path_invalid")?,
            );
        }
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
    let renderer_pids = renderer_process_ids(&mut cdp).await;
    report.process_probe = inspect_process_tree(child.id(), &renderer_pids);
    report.sandbox_effectiveness_verified = report.process_probe.platform_sandbox_signal;
    let result = observe(
        case,
        context.stream["type"] == "iframe",
        subtitles_required,
        &mut cdp,
        report,
    )
    .await;
    report.network_diagnostics = cdp.network_diagnostics.clone();
    report.contexts_observed = cdp.contexts_seen;
    report.target_sessions_observed = cdp.sessions_seen.len();
    // Include processes created during playback, retaining earlier identities
    // so a descendant reparented after startup still has its exit checked.
    let final_renderer_pids = renderer_process_ids(&mut cdp).await;
    let before_close = inspect_process_tree(child.id(), &final_renderer_pids);
    // Renderer startup is asynchronous: an empty early sample is not a
    // failed sandbox. Require all renderers actually observed at either sample
    // to satisfy the predicate, and at least one verified renderer at close.
    report.sandbox_effectiveness_verified = report.process_probe.root_observed
        && (report.process_probe.renderer_count == 0
            || report.process_probe.platform_sandbox_signal)
        && before_close.platform_sandbox_signal;
    report.process_probe.closing_renderer_count = Some(before_close.renderer_count);
    report.process_probe.closing_sandboxed_renderer_count =
        Some(before_close.sandboxed_renderer_count);
    for process in &before_close.descendants {
        if !report.process_probe.descendants.iter().any(|earlier| {
            earlier.pid == process.pid && earlier.start_identity == process.start_identity
        }) {
            report.process_probe.descendants.push(process.clone());
        }
    }
    report.process_probe.descendant_count = report.process_probe.descendants.len();
    report.closing_process_probe = before_close;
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
    verify_sampled_tree_exit(&mut report.process_probe).await;
    result?;
    if !report.checks.trusted_shell_close_requested {
        return Err("trusted_shell_close_unavailable");
    }
    if !report.checks.clean_exit {
        return Err("native_helper_did_not_exit_cleanly");
    }
    if !report.process_probe.sampled_tree_exit_verified {
        return Err("sampled_process_tree_did_not_exit_cleanly");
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

// Only protocol counters and fixed network error categories leave CDP. Remote
// URLs, request/response headers, console messages and exception text are private.
#[derive(Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct NetworkDiagnostics {
    responses_by_type_and_status: std::collections::BTreeMap<String, u64>,
    failures_by_category: std::collections::BTreeMap<String, u64>,
    document_observations: u64,
    document_evaluation_failures: u64,
    document_shape_failures: u64,
}

struct Cdp {
    socket: Socket,
    next_id: u64,
    contexts: HashSet<Context>,
    sessions_seen: HashSet<String>,
    attached_targets: HashMap<String, String>,
    contexts_seen: usize,
    shell: Option<Context>,
    network_diagnostics: NetworkDiagnostics,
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
            attached_targets: HashMap::new(),
            contexts_seen: 0,
            shell: None,
            network_diagnostics: NetworkDiagnostics::default(),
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
            cdp.refresh_targets().await?;
        } else {
            cdp.command("Runtime.enable", json!({}), "").await?;
            cdp.command("Network.enable", json!({}), "").await?;
            cdp.sessions_seen.insert(String::new());
        }
        Ok(cdp)
    }

    async fn refresh_targets(&mut self) -> SafeResult<()> {
        let targets = self.command("Target.getTargets", json!({}), "").await?;
        if let Some(targets) = targets["targetInfos"].as_array() {
            for target in targets {
                if matches!(target["type"].as_str(), Some("page" | "iframe"))
                    && let Some(id) = target["targetId"].as_str()
                    && !self.attached_targets.contains_key(id)
                {
                    // Auto-attach is scoped to related targets, and a cross-site
                    // navigation can replace an iframe's target after startup.
                    // Discover late targets as well as the initial page, while
                    // avoiding duplicate sessions for an already attached one.
                    let _ = self
                        .command(
                            "Target.attachToTarget",
                            json!({"targetId":id,"flatten":true}),
                            "",
                        )
                        .await;
                }
            }
        }
        Ok(())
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
                if let Some(child) = packet["params"]["sessionId"].as_str() {
                    if let Some(target) = packet["params"]["targetInfo"]["targetId"].as_str() {
                        self.attached_targets
                            .insert(target.to_owned(), child.to_owned());
                    }
                    if !self.sessions_seen.insert(child.to_owned()) {
                        return Ok(());
                    }
                    // Each OOPIF owns a separate Runtime domain. Auto-attach is
                    // recursive, so grandchildren are observed as well.
                    self.send("Runtime.enable", json!({}), child).await?;
                    self.send("Network.enable", json!({}), child).await?;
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
            "Network.responseReceived" => {
                let kind = match packet["params"]["type"].as_str() {
                    Some("Document") => "document",
                    Some("Media") => "media",
                    Some("Script") => "script",
                    Some("XHR" | "Fetch") => "fetch",
                    _ => "other",
                };
                if let Some(status) = packet["params"]["response"]["status"].as_f64()
                    && (100.0..=599.0).contains(&status)
                {
                    let key = format!("{kind}:{}", status as u16);
                    *self
                        .network_diagnostics
                        .responses_by_type_and_status
                        .entry(key)
                        .or_default() += 1;
                }
            }
            "Network.loadingFailed" => {
                let category = match packet["params"]["errorText"].as_str() {
                    Some("net::ERR_BLOCKED_BY_CLIENT") => "blocked_by_client",
                    Some("net::ERR_NAME_NOT_RESOLVED") => "dns",
                    Some("net::ERR_CONNECTION_RESET" | "net::ERR_CONNECTION_CLOSED") => {
                        "connection_closed"
                    }
                    Some("net::ERR_CONNECTION_TIMED_OUT" | "net::ERR_TIMED_OUT") => "timeout",
                    Some(
                        "net::ERR_CERT_AUTHORITY_INVALID"
                        | "net::ERR_CERT_DATE_INVALID"
                        | "net::ERR_CERT_COMMON_NAME_INVALID",
                    ) => "certificate",
                    Some("net::ERR_ABORTED") => "aborted",
                    Some("net::ERR_FAILED") => "failed",
                    Some("net::ERR_INVALID_ARGUMENT") => "invalid_argument",
                    Some("net::ERR_BLOCKED_BY_RESPONSE") => "blocked_by_response",
                    _ => "other",
                };
                *self
                    .network_diagnostics
                    .failures_by_category
                    .entry(category.to_owned())
                    .or_default() += 1;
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
                    self.attached_targets
                        .retain(|_, session| session != detached);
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
        self.refresh_targets().await?;
        let mut documents = Vec::new();
        for context in self.contexts.iter().cloned().collect::<Vec<_>>() {
            // Navigating/removed frames are expected; their raw exceptions are
            // intentionally discarded, including remote error descriptions.
            match self.evaluate(&context, OBSERVE.to_owned()).await {
                Ok(value) => match serde_json::from_value::<DocumentObservation>(value) {
                    Ok(observation) => {
                        self.network_diagnostics.document_observations += 1;
                        if observation.shell {
                            self.shell = Some(context.clone());
                        }
                        documents.push((context, observation));
                    }
                    Err(_) => self.network_diagnostics.document_shape_failures += 1,
                },
                Err(_) => self.network_diagnostics.document_evaluation_failures += 1,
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
        report.last_observed_media.clear();
        for (context, document) in cdp.documents().await? {
            report.provider_security_verification_observed |= document.security_verification;
            for media in document.media {
                report.last_observed_media.push(media.clone());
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
    let shell = cdp.shell.clone().ok_or("trusted_shell_not_found")?;
    report.checks.shell_viewport_uncovered = cdp.evaluate(&shell,
        "document.getElementById('feedback').hidden && ['IFRAME','VIDEO'].includes(document.elementFromPoint(innerWidth/2,innerHeight/2)?.tagName)".into()).await? == true;
    if !report.checks.shell_viewport_uncovered {
        return Err("shell_overlay_covers_ready_video");
    }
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
    if path == "/pending-image" {
        // Do not complete until the browser closes this pending request.
        let mut byte = [0];
        let _ = stream.read(&mut byte).await;
        return Ok(());
    }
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
        "/pending-player" => ("text/html",format!("<!doctype html><style>html,body,iframe{{margin:0;width:100%;height:100%;border:0}}</style><iframe allow='fullscreen' allowfullscreen src='{}/pending-controls'></iframe>",routes.second)),
        "/pending-controls" => ("text/html","<!doctype html><style>html,body,button{margin:0;width:100%;height:100%;border:0}</style><button id='fixture-play' onclick=\"document.body.dataset.clicked='yes'\">Play</button><img src='/pending-image'><iframe src='http://127.0.0.1:1/unrelated-frame'></iframe>".to_owned()),
        "/outer" => ("text/html",format!("<!doctype html><iframe allow='autoplay' src='{}/middle'></iframe>",routes.second)),
        "/middle" => ("text/html",format!("<!doctype html><script>setTimeout(()=>{{let f=document.createElement('iframe');f.allow='autoplay';f.src='{}/video';document.body.appendChild(f)}},20)</script>",routes.first)),
        "/video" => ("text/html","<!doctype html><video autoplay controls crossorigin='anonymous' src='/media.mp4'><track kind='subtitles' srclang='vi' label='Fixture' src='/captions.vtt' default></video><script>const v=document.querySelector('video');v.volume=.5;window.jwplayer=()=>({play:()=>v.play()});v.addEventListener('pause',()=>{const overlay=document.createElement('div');overlay.id='overlay';document.body.appendChild(overlay)});v.play().catch(()=>{})</script>".to_owned()),
        "/captions.vtt" => ("text/vtt","WEBVTT\n\n00:00:00.000 --> 00:10:00.000\nNative fixture subtitle\n".to_owned()),
        _ => ("text/plain","fixture route unavailable".to_owned()),
    };
    let status = if matches!(
        path,
        "/outer" | "/middle" | "/video" | "/captions.vtt" | "/pending-player" | "/pending-controls"
    ) {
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
