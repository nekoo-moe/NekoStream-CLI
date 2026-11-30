//! Public executable contracts with a deterministic loopback provider. No provider network.
use nekostream::storage::Storage;
use serde_json::{Value, json};
use std::{
    io::{Read, Write},
    net::TcpListener,
    path::Path,
    process::{Command, Output, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};

#[test]
fn executable_reports_current_package_version() {
    let banner = format!("nekostream v{}\n", env!("CARGO_PKG_VERSION"));
    for flag in ["--version", "-v"] {
        let output = Command::new(env!("CARGO_BIN_EXE_nekostream"))
            .arg(flag)
            .output()
            .unwrap();
        assert!(output.status.success());
        assert_eq!(String::from_utf8(output.stdout).unwrap(), banner);
        assert!(output.stderr.is_empty());
    }
    let help = Command::new(env!("CARGO_BIN_EXE_nekostream"))
        .arg("--help")
        .output()
        .unwrap();
    assert!(help.status.success());
    assert!(String::from_utf8(help.stdout).unwrap().contains(&banner));
}

struct Origin {
    base: String,
    requests: Arc<Mutex<Vec<String>>>,
    stop: Arc<AtomicBool>,
    task: Option<thread::JoinHandle<()>>,
}
impl Origin {
    fn new() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let requests = Arc::new(Mutex::new(Vec::new()));
        let stop = Arc::new(AtomicBool::new(false));
        let seen = requests.clone();
        let done = stop.clone();
        let task = thread::spawn(move || {
            while !done.load(Ordering::SeqCst) {
                let (mut socket, _) = match listener.accept() {
                    Ok(v) => v,
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(5));
                        continue;
                    }
                    Err(_) => break,
                };
                // Winsock accept inherits the listener's nonblocking mode.
                // This fixture reads a complete request synchronously.
                socket.set_nonblocking(false).unwrap();
                socket
                    .set_read_timeout(Some(Duration::from_secs(3)))
                    .unwrap();
                let mut bytes = Vec::new();
                loop {
                    let mut part = [0; 4096];
                    let n = socket
                        .read(&mut part)
                        .expect("loopback fixture must receive a complete HTTP request");
                    if n == 0 {
                        break;
                    }
                    bytes.extend_from_slice(&part[..n]);
                    if let Some(pos) = bytes.windows(4).position(|v| v == b"\r\n\r\n") {
                        let headers = String::from_utf8_lossy(&bytes[..pos]);
                        let length = headers
                            .lines()
                            .find_map(|line| {
                                let (key, value) = line.split_once(':')?;
                                key.eq_ignore_ascii_case("content-length")
                                    .then(|| value.trim().parse::<usize>().ok())
                                    .flatten()
                            })
                            .unwrap_or(0);
                        if bytes.len() >= pos + 4 + length {
                            break;
                        }
                    }
                }
                let request = String::from_utf8_lossy(&bytes).to_string();
                seen.lock().unwrap().push(request.clone());
                let path = request
                    .lines()
                    .next()
                    .unwrap_or("")
                    .split_whitespace()
                    .nth(1)
                    .unwrap_or("/");
                let (content_type, body) = if path == "/ajax/player" {
                    if request.contains("backup=1") {
                        ("application/json", json!({"success":true,"html":"<a data-href='hash-hdx' data-play='iframe' data-id='101'>HDX</a><a data-href='hash-du' data-play='iframe' data-id='101'>DU</a>"}).to_string())
                    } else if request.contains("hash-du") {
                        (
                            "application/json",
                            json!({"link":"https://stream.googleapiscdn.com/synthetic-du"})
                                .to_string(),
                        )
                    } else {
                        (
                            "application/json",
                            json!({"link":"https://abyss.to/synthetic-hdx"}).to_string(),
                        )
                    }
                } else if path.contains("xem-phim.html") {
                    ("text/html", "<html><body><div class='list-episode'><a class='episode-link' data-id='101' href='/phim/fixture-a1/tap-001-101.html' title='Tập 1'>1</a><a class='episode-link' data-id='102' href='/phim/fixture-a1/tap-002-102.html' title='Tập 2'>2</a></div></body></html>".into())
                } else if path == "/phim/fixture-a1/" {
                    ("text/html", "<html><body><h1 class='Title'>Fixture Anime</h1><div class='TPost'><div class='Description'>Một câu chuyện tổng hợp dành cho kiểm thử offline hoàn toàn.</div><a href='/the-loai/hanh-dong/'>Hành động</a></div></body></html>".into())
                } else if path.contains("/tu-phim/") {
                    ("text/html", "<div class='Login'><span class='user-name-text'>Fixture</span></div><h1>Đã lưu 1 anime</h1><div id='box-grid-container'><article class='TPost'><a href='/phim/fixture-a1/'><h2>Fixture Anime</h2></a><span class='Year'>2026</span></article></div>".into())
                } else {
                    ("text/html", "<html><body><article class='TPostMv'><a href='/phim/fixture-a1/'><img src='/poster.jpg' alt='Fixture Anime'></a><h2>Fixture Anime</h2><span class='mli-eps'>TẬP 2</span></article></body></html>".into())
                };
                let response = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: {content_type}; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = socket.write_all(response.as_bytes());
            }
        });
        Self {
            base,
            requests,
            stop,
            task: Some(task),
        }
    }
}
impl Drop for Origin {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(task) = self.task.take() {
            task.join().unwrap();
        }
    }
}
fn store(path: &Path) -> Storage {
    let store = Storage::new(path.to_path_buf());
    store
        .save_settings(&json!({"discordRpcEnabled":false,"autoPlayNext":false}))
        .unwrap();
    store
}
fn command(data: &Path, base: &str, args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_nekostream"));
    command
        .args(["--json", "--data-dir"])
        .arg(data)
        .args(["--base-url", base])
        .args(args)
        .stdin(Stdio::null())
        .env_remove("NEKOSTREAM_DATA_DIR")
        .env_remove("NEKOSTREAM_PLAYER_DIR")
        .env_remove("NEKOSTREAM_PLAYER_PATH")
        .env_remove("NEKOSTREAM_CEF_DIR")
        .env_remove("NEKOSTREAM_ELECTRON_PATH");
    command
}
fn ok(output: Output) -> Value {
    assert!(
        output.status.success(),
        "stdout={} stderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        !output.stdout.contains(&0x1b),
        "structured stdout must have no ANSI"
    );
    let value: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["schemaVersion"], 1);
    assert_eq!(value["status"], "ok");
    value["data"].clone()
}
fn error(output: Output, code: i32) -> Value {
    assert_eq!(
        output.status.code(),
        Some(code),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stdout.is_empty(), "errors must not corrupt stdout");
    let value: Value = serde_json::from_slice(&output.stderr).unwrap();
    assert_eq!(value["schemaVersion"], 1);
    assert_eq!(value["status"], "error");
    value
}
#[test]
fn executable_browse_scrape_and_iframe_resolution() {
    let origin = Origin::new();
    let temp = tempfile::tempdir().unwrap();
    store(temp.path());
    let search = ok(
        command(temp.path(), &origin.base, &["search", "fixture anime"])
            .output()
            .unwrap(),
    );
    assert_eq!(search[0]["id"], "fixture-a1");
    let home = ok(command(
        temp.path(),
        &origin.base,
        &["scrape", "home", "--section", "latest"],
    )
    .output()
    .unwrap());
    assert_eq!(home[0]["title"], "Fixture Anime");
    let detail = ok(
        command(temp.path(), &origin.base, &["detail", "fixture-a1"])
            .output()
            .unwrap(),
    );
    assert_eq!(detail["title"], "Fixture Anime");
    assert_eq!(detail["genres"][0], "Hành động");
    let episodes = ok(
        command(temp.path(), &origin.base, &["episodes", "fixture-a1"])
            .output()
            .unwrap(),
    );
    assert_eq!(episodes.as_array().unwrap().len(), 2);
    assert_eq!(episodes[0]["number"], 1);
    let servers = ok(command(temp.path(), &origin.base, &["servers", "101"])
        .output()
        .unwrap());
    assert_eq!(servers.as_array().unwrap().len(), 2);
    assert!(servers[0]["name"].as_str().unwrap().contains("HDX"));
    for (name, url) in [
        ("HDX", "https://abyss.to/synthetic-hdx"),
        ("DU", "https://stream.googleapiscdn.com/synthetic-du"),
    ] {
        let resolved = ok(command(
            temp.path(),
            &origin.base,
            &["resolve", "101", "--server", name],
        )
        .output()
        .unwrap());
        assert_eq!(resolved["type"], "iframe");
        assert_eq!(resolved["url"], url);
        assert_eq!(resolved["quality"], "FHD");
        assert_eq!(resolved["headers"]["Origin"], origin.base);
        assert!(resolved.get("localStorageState").is_none());
    }
    let requests = origin.requests.lock().unwrap();
    assert!(
        requests
            .iter()
            .any(|r| r.starts_with("POST /ajax/player") && r.contains("episodeId=101&backup=1"))
    );
    assert!(
        requests
            .iter()
            .any(|r| r.contains("link=hash-hdx") && r.contains("backuplinks=1"))
    );
    assert!(requests.iter().all(|r| !r.contains("Authorization:")));
}
#[test]
fn executable_settings_history_and_auth_use_isolated_files() {
    let origin = Origin::new();
    let temp = tempfile::tempdir().unwrap();
    let storage = store(temp.path());
    let settings = ok(command(
        temp.path(),
        &origin.base,
        &["settings", "set", "defaultQuality", "720p"],
    )
    .output()
    .unwrap());
    assert_eq!(settings["defaultQuality"], "720p");
    assert_eq!(
        ok(command(temp.path(), &origin.base, &["settings", "show"])
            .output()
            .unwrap())["defaultQuality"],
        "720p"
    );
    assert_eq!(
        ok(command(temp.path(), &origin.base, &["history", "list"])
            .output()
            .unwrap()),
        json!([])
    );
    assert_eq!(
        ok(command(temp.path(), &origin.base, &["auth", "status"])
            .output()
            .unwrap())["authenticated"],
        false
    );
    error(
        command(temp.path(), &origin.base, &["account", "favorites"])
            .output()
            .unwrap(),
        3,
    );
    storage.save_history_entry(json!({"provider":"animevietsub","animeId":"fixture-a1","animeTitle":"Fixture Anime","episodeId":"101","episodeTitle":"Tập 1"})).unwrap();
    assert_eq!(
        ok(command(temp.path(), &origin.base, &["history", "list"])
            .output()
            .unwrap())[0]["animeId"],
        "fixture-a1"
    );
    error(
        command(temp.path(), &origin.base, &["history", "clear"])
            .output()
            .unwrap(),
        2,
    );
    ok(
        command(temp.path(), &origin.base, &["history", "clear", "--yes"])
            .output()
            .unwrap(),
    );
    assert_eq!(storage.history(), json!([]));
    storage.save_auth_session("animevietsub",json!({"authConfirmed":true,"userDisplayName":"Synthetic User","cookies":[{"name":"synthetic_session","value":"secret-cookie-marker","domain":"127.0.0.1","path":"/","secure":false}]})).unwrap();
    let auth = ok(command(temp.path(), &origin.base, &["auth", "status"])
        .output()
        .unwrap());
    assert_eq!(auth["authenticated"], true);
    assert!(!auth.to_string().contains("secret-cookie-marker"));
    let account = ok(
        command(temp.path(), &origin.base, &["account", "favorites"])
            .output()
            .unwrap(),
    );
    assert_eq!(account["items"][0]["animeId"], "fixture-a1");
    assert!(origin.requests.lock().unwrap().iter().any(|r| {
        r.to_ascii_lowercase()
            .contains("cookie: synthetic_session=secret-cookie-marker")
    }));
    ok(command(temp.path(), &origin.base, &["auth", "logout"])
        .output()
        .unwrap());
    assert!(storage.auth_session("animevietsub").is_none());
    assert_eq!(
        ok(command(temp.path(), &origin.base, &["auth", "status"])
            .output()
            .unwrap())["authenticated"],
        false
    );
}
#[test]
fn provider_follow_commands_require_login_and_keep_structured_errors() {
    let temp = tempfile::tempdir().unwrap();
    store(temp.path());
    let base = "http://127.0.0.1:9";
    for provider in ["animevietsub", "anime47", "animehay"] {
        for mode in [None, Some("--check"), Some("--remove"), Some("--dry-run")] {
            let mut args = vec!["--provider", provider, "follow", "fixture-a1"];
            if let Some(mode) = mode {
                args.push(mode);
            }
            let result = error(command(temp.path(), base, &args).output().unwrap(), 3);
            assert_eq!(result["error"]["code"], "auth_required");
        }
    }
    for status in [
        "favorite",
        "watching",
        "completed",
        "on_hold",
        "dropped",
        "plan_to_watch",
    ] {
        let result = error(
            command(
                temp.path(),
                base,
                &[
                    "--provider",
                    "anime47",
                    "follow",
                    "fixture-m1",
                    "--status",
                    status,
                    "--dry-run",
                ],
            )
            .output()
            .unwrap(),
            3,
        );
        assert_eq!(result["error"]["code"], "auth_required");
    }
}

#[test]
fn follow_help_explains_provider_sync_and_supported_categories() {
    let output = Command::new(env!("CARGO_BIN_EXE_nekostream"))
        .args(["follow", "--help"])
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(output.stderr.is_empty());
    let help = String::from_utf8(output.stdout).unwrap();
    for item in [
        "--check",
        "--remove",
        "--dry-run",
        "--status",
        "favorite",
        "watching",
        "completed",
        "on_hold",
        "dropped",
        "plan_to_watch",
        "--provider animevietsub",
        "--provider anime47",
        "tài khoản provider",
    ] {
        assert!(help.contains(item), "missing help text: {item}");
    }
}

#[test]
fn follow_status_rejects_invalid_categories_conflicts_and_other_providers() {
    let temp = tempfile::tempdir().unwrap();
    store(temp.path());
    let base = "http://127.0.0.1:9";
    for provider in ["animevietsub", "animehay"] {
        let result = error(
            command(
                temp.path(),
                base,
                &[
                    "--provider",
                    provider,
                    "follow",
                    "fixture-a1",
                    "--status",
                    "watching",
                ],
            )
            .output()
            .unwrap(),
            2,
        );
        assert_eq!(result["error"]["code"], "usage");
        assert!(
            result["error"]["message"]
                .as_str()
                .unwrap()
                .contains("--provider anime47")
        );
    }
    for args in [
        vec!["follow", "fixture-a1", "--status", "unknown"],
        vec!["follow", "fixture-a1", "--status", "watching", "--remove"],
        vec!["follow", "fixture-a1", "--status", "watching", "--check"],
    ] {
        let result = error(command(temp.path(), base, &args).output().unwrap(), 2);
        assert_eq!(result["error"]["code"], "usage");
    }
}
#[test]
fn noninteractive_usage_and_deferred_providers_fail_without_network() {
    let temp = tempfile::tempdir().unwrap();
    store(temp.path());
    let base = "http://127.0.0.1:9";
    {
        let provider = "unsupported";
        let value = error(
            command(
                temp.path(),
                base,
                &["--provider", provider, "search", "anything"],
            )
            .output()
            .unwrap(),
            2,
        );
        assert!(
            value["error"]["message"]
                .as_str()
                .unwrap()
                .starts_with("provider_deferred:")
        );
    }
    error(
        command(temp.path(), base, &["watch", "fixture-a1"])
            .output()
            .unwrap(),
        2,
    );
    error(
        command(
            temp.path(),
            base,
            &["settings", "set", "debugMode", "invalid"],
        )
        .output()
        .unwrap(),
        2,
    );
    let output = command(
        temp.path(),
        base,
        &["scrape", "catalog", "--concurrency", "0"],
    )
    .output()
    .unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    let doctor = ok(command(temp.path(), base, &["doctor"]).output().unwrap());
    assert_eq!(doctor["engine"], "rust");
    assert_eq!(doctor["iframePlayer"], "cef");
    assert!(doctor["electron"].is_null());
    assert_eq!(doctor["cefVersion"], nekostream::playback::CEF_VERSION);
    assert_eq!(doctor["desktopApp"], false);
    assert_eq!(doctor["localWebsite"], false);
}
#[cfg(unix)]
#[test]
fn watch_handoff_waits_for_child_keeps_private_context_and_records_only_success() {
    use std::os::unix::fs::PermissionsExt;
    let origin = Origin::new();
    let temp = tempfile::tempdir().unwrap();
    let storage = store(temp.path());
    storage.save_auth_session("animevietsub",json!({"authConfirmed":true,"cookies":[{"name":"synthetic_session","value":"private-session-marker","domain":"127.0.0.1","path":"/","secure":false}],"localStorageState":{"access_token":"private-token-marker"}})).unwrap();
    // This verifies native process/context handoff; the fixture does not load CEF
    // or establish provider playback and codec support.
    let player = temp.path().join("player fixture");
    std::fs::create_dir_all(player.join("cef/locales")).unwrap();
    for asset in [
        if cfg!(target_os = "macos") {
            "cef/Chromium Embedded Framework.framework/Chromium Embedded Framework"
        } else {
            "cef/libcef.so"
        },
        "cef/icudtl.dat",
        "cef/resources.pak",
        "cef/chrome_100_percent.pak",
        "cef/chrome_200_percent.pak",
        "cef/locales/en-US.pak",
    ] {
        std::fs::create_dir_all(player.join(asset).parent().unwrap()).unwrap();
        std::fs::write(player.join(asset), "handoff fixture only").unwrap();
    }
    std::fs::write(player.join("player-bundle.json"),serde_json::to_vec(&json!({"schemaVersion":1,"cliVersion":env!("CARGO_PKG_VERSION"),"cefVersion":nekostream::playback::CEF_VERSION,"cefBindingVersion":nekostream::playback::CEF_BINDING_VERSION})).unwrap()).unwrap();
    let runtime = player.join("nekostream-player");
    std::fs::write(&runtime,r#"#!/usr/bin/env python3
import os, json, stat, sys, time
assert len(sys.argv)==5 and sys.argv[1]=='--context-file' and sys.argv[3]=='--cef-dir'
context=sys.argv[2]
with open(context) as stream: snapshot=json.load(stream)
for secret in ['private-session-marker','private-token-marker']:
    assert not any(secret in value for value in sys.argv)
    assert not any(secret in value for value in os.environ.values())
record={'stream':snapshot['stream'], 'context':snapshot, 'contextPath':context, 'contextMode':stat.S_IMODE(os.stat(context).st_mode), 'argv':sys.argv[1:], 'legacyStream':os.environ.get('NEKOSTREAM_CLI_STREAM'), 'legacyContext':os.environ.get('NEKOSTREAM_CLI_CONTEXT_FILE'), 'legacyDebug':os.environ.get('NEKOSTREAM_CLI_DEBUG'), 'runAsNode':os.environ.get('ELECTRON_RUN_AS_NODE')}
with open(os.environ['NEKOSTREAM_TEST_CAPTURE'], 'w') as output: json.dump(record, output)
print('child-output-must-not-reach-json-stdout private-session-marker')
time.sleep(0.05)
assert os.path.isfile(context), 'context must remain alive while player runs'
sys.exit(int(os.environ.get('NEKOSTREAM_TEST_PLAYER_EXIT','0')))
"#).unwrap();
    std::fs::set_permissions(&runtime, std::fs::Permissions::from_mode(0o700)).unwrap();
    for name in ["HDX", "DU"] {
        let capture = temp.path().join(format!("capture-{name}.json"));
        let output = command(
            temp.path(),
            &origin.base,
            &["watch", "fixture-a1", "--episode", "1", "--server", name],
        )
        .env("NEKOSTREAM_PLAYER_PATH", &runtime)
        .env(
            "NEKOSTREAM_PLAYER_DIR",
            temp.path().join("stale legacy player"),
        )
        .env("NEKOSTREAM_TEST_CAPTURE", &capture)
        .env("ELECTRON_RUN_AS_NODE", "1")
        .env("NEKOSTREAM_CLI_STREAM", "stale legacy payload")
        .env("NEKOSTREAM_CLI_CONTEXT_FILE", "stale legacy context")
        .env("NEKOSTREAM_CLI_DEBUG", "1")
        .output()
        .unwrap();
        assert!(!String::from_utf8_lossy(&output.stdout).contains("private-"));
        assert!(!String::from_utf8_lossy(&output.stderr).contains("private-"));
        assert_eq!(ok(output)["played"], true);
        let captured: Value = serde_json::from_slice(&std::fs::read(&capture).unwrap()).unwrap();
        assert_eq!(captured["stream"]["type"], "iframe");
        assert_eq!(
            captured["stream"]["localStorageState"]["access_token"],
            "private-token-marker"
        );
        assert_eq!(captured["context"]["version"], 1);
        assert_eq!(
            captured["context"]["sessions"][0]["cookies"][0]["value"],
            "private-session-marker"
        );
        assert_eq!(captured["contextMode"], 0o600);
        assert_eq!(captured["context"]["debug"], false);
        assert!(captured["legacyStream"].is_null());
        assert!(captured["legacyContext"].is_null());
        assert!(captured["legacyDebug"].is_null());
        assert!(captured["runAsNode"].is_null());
        assert_eq!(captured["argv"][0], "--context-file");
        assert_eq!(captured["argv"][2], "--cef-dir");
        assert_eq!(captured["argv"][3], player.join("cef").to_str().unwrap());
        assert!(
            !Path::new(captured["contextPath"].as_str().unwrap()).exists(),
            "temporary context must be removed after player exits"
        );
    }
    assert_eq!(storage.history().as_array().unwrap().len(), 1);
    assert_eq!(storage.history()[0]["episodeId"], "101");
    let capture = temp.path().join("failed.json");
    error(
        command(
            temp.path(),
            &origin.base,
            &["watch", "fixture-a1", "--episode", "2", "--server", "HDX"],
        )
        .env("NEKOSTREAM_PLAYER_PATH", &runtime)
        .env("NEKOSTREAM_PLAYER_DIR", &player)
        .env("NEKOSTREAM_TEST_CAPTURE", &capture)
        .env("NEKOSTREAM_TEST_PLAYER_EXIT", "7")
        .output()
        .unwrap(),
        1,
    );
    assert_eq!(
        storage.history()[0]["episodeId"],
        "101",
        "failed child must not overwrite completed history"
    );
    let failed: Value = serde_json::from_slice(&std::fs::read(&capture).unwrap()).unwrap();
    assert!(!Path::new(failed["contextPath"].as_str().unwrap()).exists());
    let overridden = command(
        temp.path(),
        &origin.base,
        &["runtime", "status", "--player-dir"],
    )
    .arg(temp.path().join("explicit missing player"))
    .env("NEKOSTREAM_PLAYER_PATH", &runtime)
    .output()
    .unwrap();
    let status = ok(overridden);
    assert_eq!(status["playerStatus"], "missing");
    assert!(status["nativePlayer"].is_null());
}

#[test]
fn catalog_stops_duplicate_pages_and_reports_resume_cursor() {
    let origin = Origin::new();
    let temp = tempfile::tempdir().unwrap();
    store(temp.path());
    let result = ok(command(
        temp.path(),
        &origin.base,
        &[
            "scrape",
            "catalog",
            "--max-pages",
            "4",
            "--concurrency",
            "2",
        ],
    )
    .output()
    .unwrap());
    assert_eq!(result["items"].as_array().unwrap().len(), 1);
    assert_eq!(result["pagination"]["pages"], 2);
    assert_eq!(result["pagination"]["nextPage"], 3);
    assert_eq!(result["pagination"]["partial"], false);
    assert!(
        result["pagination"]["resume"]
            .as_str()
            .unwrap()
            .contains("--start-page 3")
    );
    let output = command(
        temp.path(),
        &origin.base,
        &["scrape", "catalog", "--concurrency", "0"],
    )
    .output()
    .unwrap();
    let result = error(output, 2);
    assert_eq!(result["error"]["code"], "usage");
    let output = command(
        temp.path(),
        &origin.base,
        &["--provider", "anime47", "doctor"],
    )
    .output()
    .unwrap();
    let result = ok(output);
    assert_eq!(result["provider"], "anime47");
    assert_eq!(
        result["supportedProviders"],
        json!(["animevietsub", "anime47", "animehay", "animetvn"])
    );
    assert_eq!(result["deferredProviders"], json!([]));
}

#[cfg(unix)]
#[test]
fn catalog_interrupt_returns_partial_results_and_resume_cursor() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let (ready, waiting) = std::sync::mpsc::channel();
    let server = thread::spawn(move || {
        for page in 1..=2 {
            let (mut socket, _) = listener.accept().unwrap();
            let mut buf = [0; 4096];
            let _ = socket.read(&mut buf);
            if page == 2 {
                ready.send(()).unwrap();
                thread::sleep(Duration::from_millis(500));
            }
            let body = "<article class='TPostMv'><a href='/phim/first-a1/'><img src='/poster.jpg' alt='First Anime'></a><h2>First Anime</h2></article>";
            let _ = write!(
                socket,
                "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
        }
    });
    let temp = tempfile::tempdir().unwrap();
    store(temp.path());
    let child = command(
        temp.path(),
        &base,
        &["scrape", "catalog", "--concurrency", "1"],
    )
    .stdout(Stdio::piped())
    .stderr(Stdio::piped())
    .spawn()
    .unwrap();
    waiting.recv_timeout(Duration::from_secs(10)).unwrap();
    assert!(
        Command::new("kill")
            .args(["-INT", &child.id().to_string()])
            .status()
            .unwrap()
            .success()
    );
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(130));
    let result: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(result["data"]["items"].as_array().unwrap().len(), 1);
    assert_eq!(result["data"]["pagination"]["partial"], true);
    assert_eq!(result["data"]["pagination"]["nextPage"], 2);
    let error: Value = serde_json::from_slice(&output.stderr).unwrap();
    assert_eq!(error["error"]["code"], "cancelled");
    server.join().unwrap();
}
