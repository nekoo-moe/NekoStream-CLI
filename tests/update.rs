//! Native update installation/restart against a deterministic loopback release.
use nekostream::storage::Storage;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    io::{Read, Write},
    net::TcpListener,
    path::Path,
    process::{Command, Output},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};
const NEW_TAG: &str = "v9999.1.0";

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[test]
fn updater_progress_uses_real_transfer_bytes_in_a_terminal_and_stays_quiet_in_pipes() {
    let result = Command::new("python3")
        .arg(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tools/acceptance/updater_ui.py"
        ))
        .args(["--binary", env!("CARGO_BIN_EXE_nekostream")])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );
}

#[cfg(unix)]
#[test]
fn startup_checks_fresh_release_and_prompts_before_home() {
    let result = Command::new("python3")
        .arg(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tools/acceptance/startup_update.py"
        ))
        .args(["--binary", env!("CARGO_BIN_EXE_nekostream")])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );
}

struct ReleaseServer {
    url: String,
    stop: Arc<AtomicBool>,
    task: Option<thread::JoinHandle<()>>,
}
impl ReleaseServer {
    fn new(archive: Vec<u8>, checksum: String, asset: &str) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let assets = HashMap::from([
            ("/latest".to_owned(), json!({"tag_name":NEW_TAG,"html_url":"https://example.invalid/release","draft":false,"prerelease":false,"name":"Native fixture update","body":"Release notes fixture","published_at":"2026-11-30T10:00:00Z","assets":[{"name":asset,"size":archive.len()}]}).to_string().into_bytes()),
            (format!("/releases/download/{NEW_TAG}/{asset}"), archive),
            (format!("/releases/download/{NEW_TAG}/{asset}.sha256"), checksum.into_bytes()),
        ]);
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = stop.clone();
        let task = thread::spawn(move || {
            while !stopped.load(Ordering::SeqCst) {
                let (mut socket, _) = match listener.accept() {
                    Ok(value) => value,
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(2));
                        continue;
                    }
                    Err(_) => break,
                };
                socket.set_nonblocking(false).unwrap();
                socket
                    .set_read_timeout(Some(Duration::from_secs(5)))
                    .unwrap();
                let mut bytes = [0; 8192];
                let count = socket.read(&mut bytes).unwrap();
                let request = String::from_utf8_lossy(&bytes[..count]);
                let path = request.split_whitespace().nth(1).unwrap_or("");
                let body = assets.get(path).map(Vec::as_slice).unwrap_or(b"missing");
                let code = if assets.contains_key(path) {
                    "200 OK"
                } else {
                    "404 Not Found"
                };
                write!(socket, "HTTP/1.1 {code}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).unwrap();
                let _ = socket.write_all(body);
            }
        });
        Self {
            url,
            stop,
            task: Some(task),
        }
    }
}
impl Drop for ReleaseServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        self.task.take().unwrap().join().unwrap();
    }
}
fn command(temp: &Path, server: &ReleaseServer, args: &[&str]) -> Command {
    let old = temp
        .join("install path's & spaces/releases/old")
        .join(if cfg!(windows) {
            "nekostream.exe"
        } else {
            "nekostream"
        });
    let mut command = Command::new(if old.is_file() {
        old
    } else {
        Path::new(env!("CARGO_BIN_EXE_nekostream")).to_owned()
    });
    command
        .args(["--json", "--provider", "anime47", "--data-dir"])
        .arg(temp.join("user data"))
        .args(args)
        .env(
            "NEKOSTREAM_INSTALL_DIR",
            temp.join("install path's & spaces"),
        )
        .env(
            "NEKOSTREAM_BIN_DIR",
            temp.join("install path's & spaces/bin"),
        )
        .env(
            "NEKOSTREAM_UPDATE_API_URL",
            format!("{}/latest", server.url),
        )
        .env(
            "NEKOSTREAM_RELEASE_BASE_URL",
            format!("{}/releases", server.url),
        )
        .env("NEKOSTREAM_TEST_UPDATE_CAPTURE", temp.join("restart.txt"))
        .env(
            "NEKOSTREAM_PLAYER_DIR",
            "old-player-must-not-survive-restart",
        );
    command
}
fn data(output: Output) -> Value {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice::<Value>(&output.stdout).unwrap()["data"].clone()
}
fn package(temp: &Path) -> (Vec<u8>, String) {
    let target = if cfg!(windows) {
        "win32-x64"
    } else {
        "linux-x64"
    };
    let name = format!("nekostream-{target}");
    let package = temp.join(&name);
    std::fs::create_dir_all(&package).unwrap();
    let helper = temp.join("update-helper.rs");
    std::fs::write(&helper, r#"fn main() {
        let args:Vec<String>=std::env::args().skip(1).collect();
        if args==["--version"] { println!("nekostream v9999.1.0"); return; }
        if std::env::var_os("NEKOSTREAM_TEST_FAIL_RESTART").is_some() { std::process::exit(7); }
        let argument=|key:&str| args.windows(2).find(|pair|pair[0]==key).map(|pair|pair[1].clone()).unwrap_or_default();
        let capture=format!("{}\n{}\n{}\n{}\n{}\n",std::env::var("NEKOSTREAM_PLAYER_DIR").unwrap(),std::env::var("NEKOSTREAM_INSTALL_DIR").unwrap(),std::env::var("NEKOSTREAM_BIN_DIR").unwrap(),argument("--data-dir"),argument("--provider"));
        std::fs::write(std::env::var("NEKOSTREAM_TEST_UPDATE_CAPTURE").unwrap(),capture).unwrap();
        println!("child output must not corrupt JSON");
    }"#).unwrap();
    let binary = package.join(if cfg!(windows) {
        "nekostream.exe"
    } else {
        "nekostream"
    });
    assert!(
        Command::new("rustc")
            .arg("--edition=2024")
            .arg(&helper)
            .arg("-o")
            .arg(&binary)
            .status()
            .unwrap()
            .success()
    );
    let helper_name = if cfg!(windows) {
        "player/nekostream-player.exe"
    } else {
        "player/nekostream-player"
    };
    let prefix = if cfg!(windows) {
        "player"
    } else {
        "player/cef"
    };
    let library = if cfg!(windows) {
        "libcef.dll"
    } else {
        "libcef.so"
    };
    let mut assets = vec![
        helper_name.to_owned(),
        "player/player-bundle.json".to_owned(),
    ];
    if cfg!(windows) {
        assets.extend([
            "player/nekostream-player.dll".to_owned(),
            "player/nekostream-player.exe.manifest".to_owned(),
        ]);
    }
    assets.extend(
        [
            library,
            "icudtl.dat",
            "resources.pak",
            "chrome_100_percent.pak",
            "chrome_200_percent.pak",
            "locales/en-US.pak",
        ]
        .map(|path| format!("{prefix}/{path}")),
    );
    for asset in &assets {
        let path = package.join(asset);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, "native update fixture").unwrap();
    }
    std::fs::write(package.join("player/player-bundle.json"), serde_json::to_vec(&json!({"schemaVersion":1,"cliVersion":NEW_TAG.trim_start_matches('v'),"cefVersion":"154.0.34"})).unwrap()).unwrap();
    let asset = format!("{name}.{}", if cfg!(windows) { "zip" } else { "tar.gz" });
    let archive = temp.join(&asset);
    if cfg!(windows) {
        let mut writer = zip::ZipWriter::new(std::fs::File::create(&archive).unwrap());
        let executable = if cfg!(windows) {
            "nekostream.exe"
        } else {
            "nekostream"
        };
        for file in std::iter::once(executable).chain(assets.iter().map(String::as_str)) {
            writer
                .start_file(
                    format!("{name}/{file}"),
                    zip::write::SimpleFileOptions::default(),
                )
                .unwrap();
            writer
                .write_all(&std::fs::read(package.join(file)).unwrap())
                .unwrap();
        }
        writer.finish().unwrap();
    } else {
        assert!(
            Command::new("tar")
                .arg("-czf")
                .arg(&archive)
                .arg("-C")
                .arg(temp)
                .arg(name)
                .status()
                .unwrap()
                .success()
        );
    }
    (std::fs::read(archive).unwrap(), asset)
}
#[test]
fn native_update_checks_installs_restarts_and_preserves_data() {
    // Keep the platform archive/restart fixture on the same bounded stack size
    // as the native CLI, rather than the test runner's smaller default stack.
    thread::Builder::new()
        .name("native-update-contract".into())
        .stack_size(8 * 1024 * 1024)
        .spawn(native_update_contract)
        .unwrap()
        .join()
        .unwrap();
}
fn native_update_contract() {
    if !cfg!(target_arch = "x86_64") || !(cfg!(windows) || cfg!(target_os = "linux")) {
        return;
    }
    let temp = tempfile::tempdir().unwrap();
    let (archive, asset) = package(temp.path());
    let checksum = format!("{}  {asset}\n", hex::encode(Sha256::digest(&archive)));
    let server = ReleaseServer::new(archive.clone(), checksum, &asset);
    let user_data = temp.path().join("user data");
    std::fs::create_dir_all(&user_data).unwrap();
    std::fs::write(user_data.join("history.json"), "[\"keep history\"]").unwrap();
    std::fs::write(
        user_data.join("auth-sessions.json"),
        "{\"keep\":\"encrypted session\"}",
    )
    .unwrap();
    let checked = data(
        command(temp.path(), &server, &["update", "--check"])
            .output()
            .unwrap(),
    );
    assert_eq!(checked["available"], true);
    assert_eq!(checked["latestVersion"], NEW_TAG);
    assert_eq!(checked["releaseName"], "Native fixture update");
    assert_eq!(checked["notes"], "Release notes fixture");
    assert_eq!(checked["downloadSize"], archive.len());
    assert_eq!(checked["assetName"], asset);
    assert!(!temp.path().join("install path's & spaces").exists());
    let root = temp.path().join("install path's & spaces");
    let old = root.join("releases/old");
    std::fs::create_dir_all(old.join("player")).unwrap();
    std::fs::create_dir_all(root.join("bin")).unwrap();
    let executable = if cfg!(windows) {
        "nekostream.exe"
    } else {
        "nekostream"
    };
    std::fs::copy(env!("CARGO_BIN_EXE_nekostream"), old.join(executable)).unwrap();
    std::fs::write(old.join("player/player-main.js"), "old player marker").unwrap();
    let global = root.join("bin").join(if cfg!(windows) {
        "nekostream.cmd"
    } else {
        "nekostream"
    });
    let old_launcher = if cfg!(windows) {
        "@echo off\r\nrem Managed by the NekoStream installer.\r\n\"%~dp0..\\releases\\old\\nekostream.exe\" %*\r\n".to_owned()
    } else {
        format!(
            "#!/bin/sh\n# Managed by the NekoStream installer.\nexec '{}' \"$@\"\n",
            old.join(executable)
                .to_string_lossy()
                .replace('\'', "'\\''")
        )
    };
    std::fs::write(&global, &old_launcher).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&global, std::fs::Permissions::from_mode(0o755)).unwrap();
        std::os::unix::fs::symlink("releases/old", root.join("current")).unwrap();
    }
    // Fail after installing and switching, when the new process starts. The
    // previous managed launcher and current link must both return unchanged.
    let failed = command(temp.path(), &server, &["update"])
        .env("NEKOSTREAM_TEST_FAIL_RESTART", "1")
        .output()
        .unwrap();
    assert!(!failed.status.success());
    assert!(String::from_utf8_lossy(&failed.stderr).contains("đã khôi phục"));
    assert_eq!(std::fs::read_to_string(&global).unwrap(), old_launcher);
    #[cfg(unix)]
    assert_eq!(
        std::fs::read_link(root.join("current")).unwrap(),
        Path::new("releases/old")
    );
    assert_eq!(
        std::fs::read_to_string(old.join("player/player-main.js")).unwrap(),
        "old player marker"
    );
    let updated = data(command(temp.path(), &server, &["update"]).output().unwrap());
    assert_eq!(updated["updated"], true);
    assert_eq!(updated["restarted"], true);
    let capture = std::fs::read_to_string(temp.path().join("restart.txt")).unwrap();
    let values: Vec<_> = capture.lines().collect();
    assert!(Path::new(values[0]).join("player-bundle.json").is_file());
    assert_eq!(
        Path::new(values[1]),
        temp.path().join("install path's & spaces")
    );
    assert_eq!(Path::new(values[3]), user_data);
    assert_eq!(values[4], "anime47");
    let storage = Storage::new(user_data.clone());
    assert_eq!(
        storage.read_json("history.json").unwrap(),
        json!(["keep history"])
    );
    assert_eq!(
        storage.read_json("auth-sessions.json").unwrap(),
        json!({"keep":"encrypted session"})
    );
    assert!(user_data.join("nekostream.db").is_file());
    assert!(!user_data.join("history.json").exists());
    assert!(!user_data.join("auth-sessions.json").exists());
    let global = temp
        .path()
        .join("install path's & spaces/bin")
        .join(if cfg!(windows) {
            "nekostream.cmd"
        } else {
            "nekostream"
        });
    #[cfg(windows)]
    let output = {
        use std::os::windows::process::CommandExt;
        // CMD's /c string has its own quoting rules. Do not feed the path
        // through ordinary argv quoting: the fixture deliberately contains &.
        // The command string is fixed; the actual path travels via the env.
        Command::new("cmd.exe")
            .raw_arg("/d /c call \"%NEKOSTREAM_TEST_GLOBAL_COMMAND%\" --version")
            .env("NEKOSTREAM_TEST_GLOBAL_COMMAND", &global)
            .output()
            .unwrap()
    };
    #[cfg(not(windows))]
    let output = Command::new(global).arg("--version").output().unwrap();
    assert!(
        output.status.success(),
        "global launcher exited {:?}: stdout={} stderr={}",
        output.status.code(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8(output.stdout).unwrap().trim(),
        "nekostream v9999.1.0"
    );
    let bad = ReleaseServer::new(archive, format!("{}  {asset}\n", "0".repeat(64)), &asset);
    let before = std::fs::read(temp.path().join("install path's & spaces/bin").join(
        if cfg!(windows) {
            "nekostream.cmd"
        } else {
            "nekostream"
        },
    ))
    .unwrap();
    let output = command(temp.path(), &bad, &["update"]).output().unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("SHA-256"));
    assert_eq!(
        before,
        std::fs::read(
            temp.path()
                .join("install path's & spaces/bin")
                .join(if cfg!(windows) {
                    "nekostream.cmd"
                } else {
                    "nekostream"
                })
        )
        .unwrap()
    );

    // Keep the updater evidence separate from the test runner's stdout.  The
    // report deliberately describes an isolated install root, not a complete
    // clean-machine release acceptance: the archive and release server above
    // are deterministic loopback fixtures.
    if let Some(path) = std::env::var_os("NEKOSTREAM_UPDATE_REPORT") {
        let path = Path::new(&path);
        if let Some(parent) = path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
        {
            std::fs::create_dir_all(parent).unwrap();
        }
        let report = json!({
            "schemaVersion": 1,
            "platform": std::env::consts::OS,
            "architecture": std::env::consts::ARCH,
            "archiveTarget": if cfg!(windows) { "win32-x64" } else { "linux-x64" },
            "passed": true,
            "isolatedInstallRoot": true,
            "archiveChecksumVerified": true,
            "rollbackPreservedOldRelease": true,
            "restartPreservedData": true,
            "legacyPlayerRemoved": true,
            "globalLauncherWorked": true,
            "badChecksumLeftInstallUnchanged": true,
            "cleanMachineVerified": false,
            "limitations": [
                "loopback release server and synthetic archive",
                "runs inside the CI test host rather than a pristine machine"
            ]
        });
        std::fs::write(path, serde_json::to_vec_pretty(&report).unwrap()).unwrap();
    }
}
