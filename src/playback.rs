//! Launches the bundled Rust/CEF player. HDX/DU remain browser embeds.
use crate::player::context::{PlayerContext, PreparedContext};
use serde_json::{Value, json};
use std::{
    path::{Path, PathBuf},
    process::Stdio,
};
use tokio::process::Command;

pub const CEF_VERSION: &str = "154.0.34";
pub const CEF_BINDING_VERSION: &str = "154.5.0";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NativeRuntime {
    pub directory: PathBuf,
    pub executable: PathBuf,
    pub cef_directory: PathBuf,
}

fn is_executable(path: &Path) -> bool {
    let Ok(metadata) = path.metadata() else {
        return false;
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        metadata.is_file() && metadata.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        metadata.is_file()
    }
}

fn executable_in(root: &Path) -> PathBuf {
    if cfg!(windows) {
        root.join("nekostream-player.exe")
    } else {
        root.join("nekostream-player")
    }
}

fn cef_library() -> &'static str {
    if cfg!(windows) {
        "libcef.dll"
    } else if cfg!(target_os = "macos") {
        "Chromium Embedded Framework.framework/Chromium Embedded Framework"
    } else {
        "libcef.so"
    }
}

fn complete_cef_bundle(root: &Path) -> bool {
    [
        cef_library(),
        "icudtl.dat",
        "resources.pak",
        "chrome_100_percent.pak",
        "chrome_200_percent.pak",
        "locales/en-US.pak",
    ]
    .iter()
    .all(|asset| root.join(asset).is_file())
}

fn runtime_for_executable(
    executable: &Path,
    cef_override: Option<&Path>,
) -> Result<NativeRuntime, String> {
    if !is_executable(executable) {
        return Err(format!(
            "player_missing: native helper is missing or not executable: {}",
            executable.display()
        ));
    }
    let executable =
        std::fs::canonicalize(executable).map_err(|e| format!("player_missing: {e}"))?;
    let directory = executable
        .parent()
        .ok_or("player_missing: native helper has no bundle directory")?;
    if cfg!(windows)
        && ["nekostream-player.dll", "nekostream-player.exe.manifest"]
            .iter()
            .any(|asset| !directory.join(asset).is_file())
    {
        return Err(
            "player_missing: Windows requires the complete CEF bootstrap, client DLL and manifest"
                .into(),
        );
    }
    let manifest_path = directory.join("player-bundle.json");
    let manifest: Value = serde_json::from_slice(&std::fs::read(&manifest_path).map_err(|_| {
        format!(
            "player_missing: {} is required beside the native helper",
            manifest_path.display()
        )
    })?)
    .map_err(|_| "player_missing: invalid player-bundle.json".to_owned())?;
    if manifest["schemaVersion"] != 1
        || manifest["cliVersion"] != env!("CARGO_PKG_VERSION")
        || manifest["cefVersion"] != CEF_VERSION
        || manifest
            .get("cefBindingVersion")
            .is_some_and(|version| version != CEF_BINDING_VERSION)
    {
        return Err(format!(
            "player_missing: bundle must match NekoStream {} and CEF {CEF_VERSION} (bindings {CEF_BINDING_VERSION}); reinstall the complete native release",
            env!("CARGO_PKG_VERSION")
        ));
    }
    let candidates = cef_override
        .map(|path| vec![path.to_owned()])
        .unwrap_or_else(|| vec![directory.join("cef"), directory.to_owned()]);
    let cef_directory = candidates
        .into_iter()
        .find(|path| complete_cef_bundle(path))
        .ok_or("player_missing: incomplete CEF bundle; reinstall the complete native release (libraries, resources and locales)")?;
    Ok(NativeRuntime {
        directory: directory.to_owned(),
        executable,
        cef_directory: std::fs::canonicalize(cef_directory)
            .map_err(|e| format!("player_missing: {e}"))?,
    })
}

fn runtime_in_directory(directory: &Path) -> Result<NativeRuntime, String> {
    let candidates = [
        executable_in(directory),
        executable_in(&directory.join("player")),
    ];
    // A present but invalid sibling must be repaired, not silently bypassed.
    let executable = candidates
        .iter()
        .find(|path| path.exists())
        .unwrap_or(&candidates[0]);
    runtime_for_executable(executable, None)
}

fn discover_runtime(
    explicit: Option<&Path>,
    executable_override: Option<&Path>,
    directory_override: Option<&Path>,
    cef_override: Option<&Path>,
    default_roots: &[PathBuf],
) -> Result<NativeRuntime, String> {
    // A directory flag must never silently select another installed player.
    if let Some(directory) = explicit {
        return runtime_in_directory(directory);
    }
    if let Some(executable) = executable_override {
        return runtime_for_executable(executable, cef_override);
    }
    if let Some(directory) = directory_override {
        return runtime_in_directory(directory);
    }
    for directory in default_roots {
        if executable_in(directory).exists() || executable_in(&directory.join("player")).exists() {
            return runtime_in_directory(directory);
        }
    }
    Err(format!(
        "player_missing: install the complete NekoStream {} native release with its matching CEF bundle, or set --player-dir to that release; run nekostream doctor --json",
        env!("CARGO_PKG_VERSION")
    ))
}

pub fn native_runtime(explicit: Option<&Path>) -> Result<NativeRuntime, String> {
    let executable = std::env::var_os("NEKOSTREAM_PLAYER_PATH").map(PathBuf::from);
    let directory = std::env::var_os("NEKOSTREAM_PLAYER_DIR").map(PathBuf::from);
    let cef = std::env::var_os("NEKOSTREAM_CEF_DIR").map(PathBuf::from);
    let roots: Vec<_> = std::env::current_exe()
        .ok()
        .and_then(|path| path.parent().map(Path::to_owned))
        .into_iter()
        .collect();
    discover_runtime(
        explicit,
        executable.as_deref(),
        directory.as_deref(),
        cef.as_deref(),
        &roots,
    )
}

pub fn player_directory(explicit: Option<&Path>) -> Option<PathBuf> {
    native_runtime(explicit)
        .ok()
        .map(|runtime| runtime.directory)
}

pub fn runtime_path(_data_dir: &Path, player_dir: Option<&Path>) -> Option<PathBuf> {
    native_runtime(player_dir)
        .ok()
        .map(|runtime| runtime.executable)
}

pub fn validate_stream(stream: &Value) -> Result<(), String> {
    let url = stream["url"]
        .as_str()
        .ok_or("stream_not_found: player URL is missing")?;
    let parsed = url::Url::parse(url).map_err(|_| "stream_not_found: invalid player URL")?;
    if !matches!(parsed.scheme(), "http" | "https" | "nekostream-media") {
        return Err("stream_not_found: unsupported player URL scheme".into());
    }
    if parsed.scheme() == "nekostream-media" {
        let targets: Vec<_> = parsed.query_pairs().filter(|(k, _)| k == "url").collect();
        let valid = parsed.host_str() == Some("proxy")
            && parsed.username().is_empty()
            && parsed.password().is_none()
            && parsed.port().is_none()
            && parsed.fragment().is_none()
            && matches!(parsed.path(), "" | "/")
            && targets.len() == 1
            && url::Url::parse(&targets[0].1).is_ok_and(|u| {
                let host = u.host_str().unwrap_or("");
                let known = crate::domains::matches_label(host)
                    || [
                        "abyss.to",
                        "abysscdn.com",
                        "abyssplayer.com",
                        "abysshost.com",
                        "abysscss.com",
                        "hydrax.net",
                        "playhydrax.com",
                        "short.ink",
                        "iamcdn.net",
                        "googleapiscdn.com",
                        "googleapis.com",
                        "gstatic.com",
                        "pl.vlogphim.net",
                        "nonprofitimgs.asia",
                        "animevui.com",
                    ]
                    .iter()
                    .any(|h| host == *h || host.ends_with(&format!(".{h}")));
                matches!(u.scheme(), "http" | "https")
                    && u.username().is_empty()
                    && u.password().is_none()
                    && known
            });
        if !valid {
            return Err("stream_not_found: invalid media proxy URL".into());
        }
    }
    if stream["type"] == "iframe" && !matches!(parsed.scheme(), "http" | "https") {
        return Err("stream_not_found: iframe needs an HTTP(S) embed page".into());
    }
    Ok(())
}

pub async fn launch(
    stream: &Value,
    session: Option<Value>,
    settings: &Value,
    data_dir: &Path,
    explicit: Option<&Path>,
) -> Result<(), String> {
    launch_in(stream, session, settings, data_dir, explicit, None)
        .await
        .map(|_| ())
}

pub type DesktopWindow<'a> = (usize, &'a (dyn Fn(bool) + Sync));

/// Returns true when the viewer explicitly left the embedded player.
pub async fn launch_in(
    stream: &Value,
    session: Option<Value>,
    settings: &Value,
    data_dir: &Path,
    explicit: Option<&Path>,
    desktop: Option<DesktopWindow<'_>>,
) -> Result<bool, String> {
    validate_stream(stream)?;
    let runtime = native_runtime(explicit)?;
    let debug = settings["debugMode"].as_bool() == Some(true);
    let context = PlayerContext::new(stream, session, data_dir, debug)?;
    let prepared = PreparedContext::new(&context)?;
    let mut command = Command::new(&runtime.executable);
    if let Some((parent, _)) = desktop {
        // Older helpers must fail before creating a standalone player.
        command
            .arg("--desktop-parent")
            .arg(parent.to_string())
            .arg("--desktop-context");
    } else {
        command.arg("--context-file");
    }
    let mut child = command
        .arg(prepared.path())
        .arg("--cef-dir")
        .arg(&runtime.cef_directory)
        // Remove obsolete handoff variables inherited from older launchers.
        .env_remove("ELECTRON_RUN_AS_NODE")
        .env_remove("NEKOSTREAM_CLI_STREAM")
        .env_remove("NEKOSTREAM_CLI_CONTEXT_FILE")
        .env_remove("NEKOSTREAM_CLI_DEBUG")
        .stdin(Stdio::null())
        .stdout(if desktop.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stderr(if debug {
            Stdio::inherit()
        } else {
            Stdio::null()
        })
        .kill_on_drop(true)
        .spawn()
        .map_err(|e| format!("player_launch: {e}"))?;
    let status = if let (Some((_, fullscreen)), Some(pipe)) = (desktop, child.stdout.take()) {
        use tokio::io::{AsyncBufReadExt, BufReader};
        let mut lines = BufReader::new(pipe).lines();
        loop {
            tokio::select! {
                exit=child.wait()=>break exit,
                line=lines.next_line()=>match line {
                    Ok(Some(line))=>match line.as_str(){
                        "neko-fullscreen-on"=>fullscreen(true),
                        "neko-fullscreen-off"=>fullscreen(false),
                        "neko-back" | "neko-ended" => {
                            // A provider can stall Chromium shutdown after the view disappears.
                            // Bound only teardown, never loading or actual playback.
                            let grace = std::time::Duration::from_millis(1500);
                            if tokio::time::timeout(grace, child.wait()).await.is_err(){
                                let _ = child.kill().await;
                            }
                            return Ok(line=="neko-back");
                        }
                        _=>{}
                    },
                    _=>break child.wait().await,
                }
            }
        }
    } else {
        child.wait().await
    }
    .map_err(|e| format!("player_exit: {e}"))?;
    if desktop.is_some() && status.code() == Some(10) {
        Ok(true)
    } else if status.success() {
        Ok(false)
    } else {
        Err(format!(
            "player_exit: {status}; enable debugMode for player diagnostics"
        ))
    }
}

/// The browser runtime is installed atomically with the complete native release.
/// This compatibility command verifies it; it never installs a separate engine.
pub async fn install_runtime(_data_dir: &Path, explicit: Option<&Path>) -> Result<Value, String> {
    let runtime = native_runtime(explicit).map_err(|error| {
        format!(
            "runtime_install: the player and CEF ship together in the complete NekoStream {} native release; reinstall that bundle and run nekostream doctor --json. {error}",
            env!("CARGO_PKG_VERSION")
        )
    })?;
    Ok(json!({
        "version": CEF_VERSION,
        "path": runtime.executable,
        "engine": "cef",
        "cliVersion": env!("CARGO_PKG_VERSION"),
        "cefBindingVersion": CEF_BINDING_VERSION,
        "cefDir": runtime.cef_directory,
        "bundled": true,
        "installed": true,
        "changed": false,
        "status": "available"
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture_bundle(directory: &Path, flattened: bool) -> PathBuf {
        let cef = if flattened {
            directory.to_owned()
        } else {
            directory.join("cef")
        };
        std::fs::create_dir_all(cef.join("locales")).unwrap();
        for asset in [
            cef_library(),
            "icudtl.dat",
            "resources.pak",
            "chrome_100_percent.pak",
            "chrome_200_percent.pak",
            "locales/en-US.pak",
        ] {
            let asset = cef.join(asset);
            std::fs::create_dir_all(asset.parent().unwrap()).unwrap();
            std::fs::write(asset, "native discovery fixture only").unwrap();
        }
        write_manifest(directory, env!("CARGO_PKG_VERSION"), CEF_VERSION);
        #[cfg(windows)]
        for name in ["nekostream-player.dll", "nekostream-player.exe.manifest"] {
            std::fs::write(directory.join(name), "native bootstrap discovery fixture").unwrap();
        }
        let executable = executable_in(directory);
        std::fs::write(&executable, "#!/bin/sh\nexit 0\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&executable, std::fs::Permissions::from_mode(0o700)).unwrap();
        }
        executable
    }

    fn write_manifest(directory: &Path, cli: &str, cef: &str) {
        std::fs::write(
            directory.join("player-bundle.json"),
            serde_json::to_vec(&json!({"schemaVersion":1,"cliVersion":cli,"cefVersion":cef,"cefBindingVersion":CEF_BINDING_VERSION})).unwrap(),
        )
        .unwrap();
    }

    #[test]
    fn explicit_player_directory_never_falls_back() {
        let dir = tempfile::tempdir().unwrap();
        let fallback = tempfile::tempdir().unwrap();
        let helper = fixture_bundle(fallback.path(), false);
        assert!(player_directory(Some(dir.path())).is_none());
        std::fs::write(dir.path().join("player-main.js"), "").unwrap();
        std::fs::write(dir.path().join("player-context.cjs"), "").unwrap();
        assert!(
            discover_runtime(
                Some(dir.path()),
                Some(&helper),
                Some(fallback.path()),
                None,
                &[fallback.path().to_owned()],
            )
            .is_err()
        );
        fixture_bundle(dir.path(), false);
        assert_eq!(
            player_directory(Some(dir.path())),
            Some(std::fs::canonicalize(dir.path()).unwrap())
        );
    }

    #[test]
    fn native_bundle_discovery_requires_matching_versions_and_complete_resources() {
        let dir = tempfile::tempdir().unwrap();
        fixture_bundle(dir.path(), false);
        write_manifest(dir.path(), "0.0.0", CEF_VERSION);
        assert!(runtime_in_directory(dir.path()).is_err());
        write_manifest(dir.path(), env!("CARGO_PKG_VERSION"), "0.0.0");
        assert!(runtime_in_directory(dir.path()).is_err());
        write_manifest(dir.path(), env!("CARGO_PKG_VERSION"), CEF_VERSION);
        std::fs::remove_file(dir.path().join("cef/locales/en-US.pak")).unwrap();
        assert!(runtime_in_directory(dir.path()).is_err());
        std::fs::write(dir.path().join("cef/locales/en-US.pak"), "fixture").unwrap();
        assert!(runtime_in_directory(dir.path()).is_ok());
    }

    #[test]
    fn native_discovery_supports_siblings_player_subdirectories_and_developer_overrides() {
        let dir = tempfile::tempdir().unwrap();
        let helper = fixture_bundle(&dir.path().join("player"), false);
        let runtime = discover_runtime(None, None, None, None, &[dir.path().to_owned()]).unwrap();
        assert_eq!(runtime.executable, std::fs::canonicalize(&helper).unwrap());
        let flattened = tempfile::tempdir().unwrap();
        let flat_helper = fixture_bundle(flattened.path(), true);
        let runtime = runtime_in_directory(flattened.path()).unwrap();
        assert_eq!(
            runtime.cef_directory,
            std::fs::canonicalize(flattened.path()).unwrap()
        );
        let developer = tempfile::tempdir().unwrap();
        std::fs::copy(&flat_helper, executable_in(developer.path())).unwrap();
        #[cfg(windows)]
        for name in ["nekostream-player.dll", "nekostream-player.exe.manifest"] {
            std::fs::copy(flattened.path().join(name), developer.path().join(name)).unwrap();
        }
        write_manifest(developer.path(), env!("CARGO_PKG_VERSION"), CEF_VERSION);
        let runtime = discover_runtime(
            None,
            Some(&executable_in(developer.path())),
            Some(dir.path()),
            Some(flattened.path()),
            &[],
        )
        .unwrap();
        assert_eq!(
            runtime.cef_directory,
            std::fs::canonicalize(flattened.path()).unwrap()
        );
        assert!(
            discover_runtime(
                None,
                Some(&developer.path().join("missing")),
                Some(dir.path()),
                None,
                &[dir.path().to_owned()]
            )
            .is_err()
        );
    }

    #[test]
    #[cfg(windows)]
    fn windows_native_discovery_requires_the_bootstrap_client_and_manifest() {
        let dir = tempfile::tempdir().unwrap();
        fixture_bundle(dir.path(), true);
        for name in ["nekostream-player.dll", "nekostream-player.exe.manifest"] {
            std::fs::remove_file(dir.path().join(name)).unwrap();
            assert!(runtime_in_directory(dir.path()).is_err());
            std::fs::write(dir.path().join(name), "native bootstrap discovery fixture").unwrap();
            assert!(runtime_in_directory(dir.path()).is_ok());
        }
    }

    #[test]
    #[cfg(unix)]
    fn runtime_candidate_needs_execute_permission() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let binary = executable_in(dir.path());
        std::fs::write(&binary, "#!/bin/sh\n").unwrap();
        std::fs::set_permissions(&binary, std::fs::Permissions::from_mode(0o644)).unwrap();
        assert!(!is_executable(&binary));
        std::fs::set_permissions(&binary, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert!(is_executable(&binary));
        assert!(!is_executable(dir.path()));
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn native_launch_keeps_secrets_in_private_context_and_cleans_up_after_exit() {
        let dir = tempfile::tempdir().unwrap();
        let helper = fixture_bundle(dir.path(), false);
        let stream = json!({"url":"https://abyss.to/embed/fixture?token=private-stream-marker","type":"iframe","localStorageState":{"access_token":"private-stream-token"}});
        let session = json!({"cookies":[{"name":"session","value":"private-cookie-marker"}],"sessionStorageState":{"access_token":"private-access-marker"},"localStorageState":{"refresh_token":"private-refresh-marker"}});
        for exit in [0, 7] {
            let capture = dir.path().join(format!("capture-{exit}.json"));
            let script = format!(
                r#"#!/usr/bin/env python3
import json, os, stat, sys, time
args=sys.argv[1:]
assert len(args)==4 and args[0]=='--context-file' and args[2]=='--cef-dir'
path=args[1]
with open(path) as source: context=json.load(source)
for secret in ['private-stream-marker', 'private-stream-token', 'private-cookie-marker', 'private-access-marker', 'private-refresh-marker']:
    assert not any(secret in value for value in args)
    assert not any(secret in value for value in os.environ.values())
assert stat.S_IMODE(os.stat(path).st_mode)==0o600
with open({capture}, 'w') as output: json.dump({{'argv':args,'context':context,'contextPath':path}},output)
time.sleep(0.02)
assert os.path.isfile(path)
sys.exit({exit})
"#,
                capture = serde_json::to_string(&capture).unwrap(),
            );
            std::fs::write(&helper, script).unwrap();
            let result = launch(
                &stream,
                Some(session.clone()),
                &json!({"debugMode":false}),
                dir.path(),
                Some(dir.path()),
            )
            .await;
            assert_eq!(result.is_ok(), exit == 0, "{result:?}");
            let captured: Value =
                serde_json::from_slice(&std::fs::read(&capture).unwrap()).unwrap();
            assert_eq!(captured["context"]["stream"], stream);
            assert_eq!(captured["context"]["sessions"][0], session);
            assert_eq!(captured["context"]["debug"], false);
            assert!(!Path::new(captured["contextPath"].as_str().unwrap()).exists());
        }
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn embedded_back_survives_stalled_helper_shutdown() {
        use std::sync::atomic::{AtomicBool, Ordering};
        let dir = tempfile::tempdir().unwrap();
        let helper = fixture_bundle(dir.path(), false);
        std::fs::write(helper,r#"#!/bin/sh
[ "$1" = "--desktop-parent" ] && [ "$2" = "123" ] && [ "$3" = "--desktop-context" ] && [ -f "$4" ] || exit 2
echo neko-fullscreen-on
echo neko-back
exec sleep 30
"#).unwrap();
        let full = AtomicBool::new(false);
        let set = |on| full.store(on, Ordering::Relaxed);
        let stream = json!({"url":"https://abyss.to/embed/fixture","type":"iframe"});
        let settings = json!({});
        let launch = launch_in(
            &stream,
            None,
            &settings,
            dir.path(),
            Some(dir.path()),
            Some((123, &set)),
        );
        let back = tokio::time::timeout(std::time::Duration::from_secs(8), launch)
            .await
            .unwrap()
            .unwrap();
        assert!(back && full.load(Ordering::Relaxed));
    }

    #[tokio::test]
    async fn runtime_install_only_reports_a_complete_native_bundle() {
        let dir = tempfile::tempdir().unwrap();
        let error = install_runtime(dir.path(), Some(dir.path()))
            .await
            .unwrap_err();
        assert!(error.contains("complete NekoStream"));
        assert!(!dir.path().join("electron").exists());
        fixture_bundle(dir.path(), false);
        let available = install_runtime(dir.path(), Some(dir.path())).await.unwrap();
        assert_eq!(available["engine"], "cef");
        assert_eq!(available["bundled"], true);
        assert_eq!(available["installed"], true);
        assert_eq!(available["changed"], false);
    }

    #[test]
    fn iframe_and_proxy_contracts() {
        assert!(
            validate_stream(&json!({"type":"iframe","url":"https://abyss.to/embed/abc"})).is_ok()
        );
        assert!(
            validate_stream(
                &json!({"type":"iframe","url":"https://stream.googleapiscdn.com/?id=abc"})
            )
            .is_ok()
        );
        assert!(validate_stream(&json!({"type":"hls","url":"nekostream-media://proxy?url=https%3A%2F%2Fstorage.googleapiscdn.com%2Fv.m3u8"})).is_ok());
        assert!(validate_stream(&json!({"type":"iframe","url":"file:///etc/passwd"})).is_err());
        assert!(
            validate_stream(
                &json!({"type":"hls","url":"nekostream-media://proxy?url=file:///etc/passwd"})
            )
            .is_err()
        );
    }
}
