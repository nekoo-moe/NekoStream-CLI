//! Cargo-only characterization of the real native-bundle installers.
//! Fixture CEF files are inert markers; these tests do not establish playback.
#![cfg(any(
    all(target_os = "linux", target_arch = "x86_64"),
    all(windows, target_arch = "x86_64")
))]
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashMap},
    ffi::{OsStr, OsString},
    fs,
    io::{Read, Write},
    net::TcpListener,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

type Environment = BTreeMap<&'static str, OsString>;
const TAGS: [&str; 2] = ["v1.0.0", "v1.0.1"];
const NATIVE_ASSETS: [&str; 6] = [
    if cfg!(windows) {
        "libcef.dll"
    } else {
        "libcef.so"
    },
    "icudtl.dat",
    "resources.pak",
    "chrome_100_percent.pak",
    "chrome_200_percent.pak",
    "locales/en-US.pak",
];
fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}
fn target() -> &'static str {
    if cfg!(windows) {
        "win32-x64"
    } else {
        "linux-x64"
    }
}
fn asset_name() -> String {
    format!(
        "nekostream-{}.{}",
        target(),
        if cfg!(windows) { "zip" } else { "tar.gz" }
    )
}
fn executable() -> &'static str {
    if cfg!(windows) {
        "nekostream.exe"
    } else {
        "nekostream"
    }
}
fn cef_path() -> &'static str {
    if cfg!(windows) {
        "player"
    } else {
        "player/cef"
    }
}

struct ReleaseServer {
    url: String,
    assets: Arc<Mutex<HashMap<String, Vec<u8>>>>,
    latest: Arc<Mutex<String>>,
    stop: Arc<AtomicBool>,
    worker: Option<thread::JoinHandle<()>>,
}
impl ReleaseServer {
    fn new(assets: HashMap<String, Vec<u8>>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let assets = Arc::new(Mutex::new(assets));
        let latest = Arc::new(Mutex::new(TAGS[0].to_owned()));
        let stop = Arc::new(AtomicBool::new(false));
        let (content, tag, stopped) = (assets.clone(), latest.clone(), stop.clone());
        let worker = thread::spawn(move || {
            while !stopped.load(Ordering::Acquire) {
                let (mut socket, _) = match listener.accept() {
                    Ok(value) => value,
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(2));
                        continue;
                    }
                    Err(_) => break,
                };
                // Winsock inherits the nonblocking listener mode on accept.
                // Each fixture connection is read synchronously to completion.
                socket.set_nonblocking(false).unwrap();
                socket
                    .set_read_timeout(Some(Duration::from_secs(2)))
                    .unwrap();
                let mut request = Vec::new();
                let mut chunk = [0; 4096];
                while request.len() < 32 * 1024 {
                    let size = socket.read(&mut chunk).unwrap_or(0);
                    if size == 0 {
                        break;
                    }
                    request.extend_from_slice(&chunk[..size]);
                    if request.windows(4).any(|part| part == b"\r\n\r\n") {
                        break;
                    }
                }
                let text = String::from_utf8_lossy(&request);
                let path = text.split_whitespace().nth(1).unwrap_or("");
                let is_api = path == "/repos/nekoo-moe/NekoStream-CLI/releases/latest";
                let body = if is_api {
                    Some(
                        json!({"tag_name":*tag.lock().unwrap()})
                            .to_string()
                            .into_bytes(),
                    )
                } else {
                    content.lock().unwrap().get(path).cloned()
                };
                let status = if body.is_some() {
                    "200 OK"
                } else {
                    "404 Not Found"
                };
                let body = body.unwrap_or_else(|| b"No such fixture asset".to_vec());
                let content_type = if is_api {
                    "application/json"
                } else {
                    "application/octet-stream"
                };
                let _ = write!(
                    socket,
                    "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = socket.write_all(&body);
            }
        });
        Self {
            url,
            assets,
            latest,
            stop,
            worker: Some(worker),
        }
    }
    fn select(&self, tag: &str) {
        *self.latest.lock().unwrap() = tag.into();
    }
    fn replace(&self, path: String, body: Vec<u8>) {
        self.assets.lock().unwrap().insert(path, body);
    }
}
impl Drop for ReleaseServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        self.worker.take().unwrap().join().unwrap();
    }
}

fn clean_command(program: impl AsRef<OsStr>, directory: &Path, env: &Environment) -> Command {
    let mut command = Command::new(program);
    command.current_dir(directory).stdin(Stdio::null());
    for (key, _) in std::env::vars_os() {
        if key
            .to_string_lossy()
            .to_ascii_uppercase()
            .starts_with("NEKOSTREAM_")
        {
            command.env_remove(key);
        }
    }
    command.env_remove("GH_HOST").envs(env);
    command
}
fn run(mut command: Command) -> Output {
    let description = format!("{command:?}");
    let mut child = command
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        if child.try_wait().unwrap().is_some() {
            return child.wait_with_output().unwrap();
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let output = child.wait_with_output().unwrap();
            panic!(
                "installer fixture timed out: {description}\n{}\n{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
        }
        thread::sleep(Duration::from_millis(10));
    }
}
fn success(output: Output) -> String {
    assert!(
        output.status.success(),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}
fn base_env(server: &ReleaseServer, install: &Path, bin: &Path) -> Environment {
    Environment::from([
        ("NEKOSTREAM_RELEASE_BASE_URL", server.url.clone().into()),
        ("NEKOSTREAM_API_BASE_URL", server.url.clone().into()),
        ("NEKOSTREAM_INSTALL_DIR", install.as_os_str().into()),
        ("NEKOSTREAM_BIN_DIR", bin.as_os_str().into()),
        ("NEKOSTREAM_PLAYER_DIR", OsString::new()),
    ])
}
fn native_files(package: &Path, tag: &str, stub: Option<&Path>) -> Vec<String> {
    let helper = if cfg!(windows) {
        "player/nekostream-player.exe"
    } else {
        "player/nekostream-player"
    };
    let mut files = vec![
        executable().to_owned(),
        helper.to_owned(),
        "player/player-bundle.json".into(),
    ];
    #[cfg(windows)]
    files.extend([
        "player/nekostream-player.dll".to_owned(),
        "player/nekostream-player.exe.manifest".to_owned(),
    ]);
    files.extend(NATIVE_ASSETS.map(|asset| format!("{}/{asset}", cef_path())));
    for name in &files {
        let path = package.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, b"native installer fixture; not a real CEF library").unwrap();
    }
    fs::write(package.join("player/player-bundle.json"), serde_json::to_vec(&json!({
        "schemaVersion":1,"cliVersion":tag.trim_start_matches('v'),
        "cefVersion":nekostream::playback::CEF_VERSION,"cefBindingVersion":nekostream::playback::CEF_BINDING_VERSION,"fixtureOnly":true,
    })).unwrap()).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let script = format!(
            r#"#!/bin/sh
if [ "${{1:-}}" = --install-metadata ]; then
  printf '%s\n' "$NEKOSTREAM_INSTALL_DIR" "$NEKOSTREAM_BIN_DIR" "$NEKOSTREAM_PLAYER_DIR"
elif [ "${{1:-}}" = --player-dir ] && [ "${{3:-}}" = doctor ] && [ "${{4:-}}" = --json ]; then
  if [ -n "${{NEKOSTREAM_TEST_MAINTENANCE_CAPTURE:-}}" ]; then
    printf '%s\n' "$NEKOSTREAM_INSTALL_DIR" "$NEKOSTREAM_BIN_DIR" "$2" '{tag}' > "$NEKOSTREAM_TEST_MAINTENANCE_CAPTURE"
  fi
  [ "${{NEKOSTREAM_TEST_MAINTENANCE_FAIL:-0}}" != 1 ] || exit 1
else
  printf '%s\n' '{tag}'
fi
"#
        );
        for name in [executable(), helper] {
            let path = package.join(name);
            fs::write(&path, &script).unwrap();
            fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
        }
        let _ = stub;
    }
    #[cfg(windows)]
    for name in [executable(), helper] {
        fs::copy(stub.unwrap(), package.join(name)).unwrap();
    }
    files
}
fn release(directory: &Path, tag: &str, stub: Option<&Path>, missing: Option<&str>) -> Vec<u8> {
    let release = directory.join(tag);
    let package_name = format!("nekostream-{}", target());
    let package = release.join(&package_name);
    let files = native_files(&package, tag, stub);
    if let Some(missing) = missing {
        fs::remove_file(package.join(missing)).unwrap();
    }
    #[cfg(unix)]
    let archive = {
        let encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        let mut writer = tar::Builder::new(encoder);
        writer.append_dir_all(&package_name, &package).unwrap();
        writer.into_inner().unwrap().finish().unwrap()
    };
    #[cfg(windows)]
    let archive = {
        let mut writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for name in &files {
            if Some(name.as_str()) == missing {
                continue;
            }
            writer
                .start_file(
                    format!("{package_name}/{name}"),
                    zip::write::SimpleFileOptions::default(),
                )
                .unwrap();
            writer
                .write_all(&fs::read(package.join(name)).unwrap())
                .unwrap();
        }
        writer.finish().unwrap().into_inner()
    };
    #[cfg(unix)]
    let _ = files;
    fs::write(release.join(asset_name()), &archive).unwrap();
    fs::write(
        release.join(format!("{}.sha256", asset_name())),
        checksum(&archive),
    )
    .unwrap();
    archive
}
fn checksum(archive: &[u8]) -> Vec<u8> {
    format!(
        "{}  {}\n",
        hex::encode(Sha256::digest(archive)),
        asset_name()
    )
    .into_bytes()
}

fn write_installer_report() {
    let Some(path) = std::env::var_os("NEKOSTREAM_INSTALLER_REPORT") else {
        return;
    };
    let path = PathBuf::from(path);
    if let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        fs::create_dir_all(parent).unwrap();
    }
    let report = json!({
        "schemaVersion": 1,
        "platform": std::env::consts::OS,
        "architecture": std::env::consts::ARCH,
        "installer": if cfg!(windows) { "install.ps1" } else { "install.sh" },
        "passed": true,
        "cleanInstallRoot": true,
        "versionUpgradeVerified": true,
        "checksumVerified": true,
        "nativeBundleLayoutVerified": true,
        "launcherAndMetadataVerified": true,
        "legacyPlayerAbsent": true,
        "cleanMachineVerified": false,
        "limitations": [
            "fresh temporary install root on a GitHub Actions runner",
            "does not prove a pristine operating-system image or real release asset"
        ]
    });
    fs::write(path, serde_json::to_vec_pretty(&report).unwrap()).unwrap();
}
fn assets(directory: &Path, stub: Option<&Path>) -> HashMap<String, Vec<u8>> {
    let mut assets = HashMap::new();
    for tag in TAGS {
        let archive = release(directory, tag, stub, None);
        assets.insert(
            format!("/download/{tag}/{}.sha256", asset_name()),
            checksum(&archive),
        );
        assets.insert(format!("/download/{tag}/{}", asset_name()), archive);
    }
    assets
}

#[cfg(target_os = "linux")]
mod linux {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    fn install(temp: &Path, env: &Environment) -> Output {
        let mut command = clean_command("sh", temp, env);
        command.arg(root().join("install.sh"));
        run(command)
    }
    fn invoke(temp: &Path, launcher: &Path, env: &Environment, argument: &str) -> String {
        let mut command = clean_command(launcher, temp, env);
        command.arg(argument);
        success(run(command))
    }
    fn metadata(temp: &Path, launcher: &Path, env: &Environment) -> Vec<String> {
        invoke(temp, launcher, env, "--install-metadata")
            .lines()
            .map(str::to_owned)
            .collect()
    }

    #[test]
    fn native_linux_installer_upgrades_quotes_paths_and_preserves_update_metadata() {
        let temp = tempfile::tempdir().unwrap();
        let server = ReleaseServer::new(assets(temp.path(), None));
        let install_dir = temp.path().join("Ứng dụng with spaces and ' quote");
        let bin_dir = temp.path().join("Lệnh with spaces and ' quote");
        let mut env = base_env(&server, &install_dir, &bin_dir);
        let launcher = bin_dir.join("nekostream");
        let maintenance = temp.path().join("maintenance.txt");
        env.insert(
            "NEKOSTREAM_TEST_MAINTENANCE_CAPTURE",
            maintenance.as_os_str().into(),
        );
        // Maintenance is best effort even when the diagnostic exits with an
        // error; selecting and installing the new release must still succeed.
        env.insert("NEKOSTREAM_TEST_MAINTENANCE_FAIL", "1".into());
        for tag in TAGS {
            server.select(tag);
            env.insert("NEKOSTREAM_VERSION", "latest".into());
            let mut install_env = env.clone();
            install_env.insert(
                "NEKOSTREAM_PLAYER_DIR",
                temp.path()
                    .join("unavailable inherited player")
                    .into_os_string(),
            );
            assert!(
                success(install(temp.path(), &install_env))
                    .contains(&format!("Installed NekoStream {tag}"))
            );
            assert_eq!(
                fs::read_link(install_dir.join("current")).unwrap(),
                Path::new("releases").join(tag)
            );
            assert_eq!(invoke(temp.path(), &launcher, &env, "--version"), tag);
            let maintained = fs::read_to_string(&maintenance).unwrap();
            assert_eq!(
                maintained.lines().collect::<Vec<_>>(),
                [
                    install_dir.to_str().unwrap(),
                    bin_dir.to_str().unwrap(),
                    install_dir
                        .join("releases")
                        .join(tag)
                        .join("player")
                        .to_str()
                        .unwrap(),
                    tag,
                ]
            );
            let mut inherited = env.clone();
            inherited.insert("NEKOSTREAM_INSTALL_DIR", "/inherited/other-install".into());
            inherited.insert("NEKOSTREAM_BIN_DIR", "/inherited/other-bin".into());
            assert_eq!(
                metadata(temp.path(), &launcher, &inherited),
                [
                    install_dir.to_string_lossy(),
                    bin_dir.to_string_lossy(),
                    install_dir.join("current/player").to_string_lossy()
                ]
                .map(|v| v.into_owned())
            );
            let override_player = temp.path().join("caller's custom player");
            inherited.insert("NEKOSTREAM_PLAYER_DIR", override_player.as_os_str().into());
            assert_eq!(
                metadata(temp.path(), &launcher, &inherited)[2],
                override_player.to_string_lossy()
            );
            assert!(
                install_dir
                    .join("current/player/player-bundle.json")
                    .is_file()
            );
            assert!(!install_dir.join("current/player/player-main.js").exists());
        }
        let relative_install = "relative ứng dụng with ' quote";
        let relative_bin = "relative lệnh with ' quote";
        env.insert("NEKOSTREAM_INSTALL_DIR", relative_install.into());
        env.insert("NEKOSTREAM_BIN_DIR", relative_bin.into());
        env.insert("NEKOSTREAM_VERSION", "1.0.0".into());
        success(install(temp.path(), &env));
        assert_eq!(
            metadata(
                temp.path(),
                &temp.path().join(relative_bin).join("nekostream"),
                &env
            ),
            [
                temp.path().join(relative_install),
                temp.path().join(relative_bin),
                temp.path().join(relative_install).join("current/player")
            ]
            .map(|p| p.to_string_lossy().into_owned())
        );
        write_installer_report();
    }

    #[test]
    fn native_linux_installer_uses_authenticated_gh_and_honors_custom_download_endpoint() {
        let temp = tempfile::tempdir().unwrap();
        let server = ReleaseServer::new(assets(temp.path(), None));
        let mock_bin = temp.path().join("mock commands");
        fs::create_dir_all(&mock_bin).unwrap();
        let mock = mock_bin.join("gh");
        fs::write(
            &mock,
            r#"#!/bin/sh
printf '%s\000' "$@" >> "$NEKOSTREAM_TEST_GH_LOG"
printf '\n' >> "$NEKOSTREAM_TEST_GH_LOG"
case "$1 $2" in
  'auth status') exit 0 ;;
  'release view') [ "$GH_HOST" = github.com ] || exit 91; printf '%s\n' v1.0.1 ;;
  'release download')
    [ "$GH_HOST" = github.com ] && [ "$#" -eq 11 ] || exit 92
    cp "$NEKOSTREAM_TEST_GH_RELEASES/$3/$7" "${11}/$7" || exit 93
    cp "$NEKOSTREAM_TEST_GH_RELEASES/$3/$9" "${11}/$9" || exit 94 ;;
  *) exit 95 ;;
esac
"#,
        )
        .unwrap();
        fs::set_permissions(&mock, fs::Permissions::from_mode(0o755)).unwrap();
        let install_dir = temp.path().join("private release app");
        let bin_dir = temp.path().join("private release bin");
        let log = temp.path().join("gh-calls.bin");
        let mut env = base_env(&server, &install_dir, &bin_dir);
        env.remove("NEKOSTREAM_RELEASE_BASE_URL");
        env.remove("NEKOSTREAM_API_BASE_URL");
        let path = std::iter::once(mock_bin)
            .chain(std::env::split_paths(
                &std::env::var_os("PATH").unwrap_or_default(),
            ))
            .collect::<Vec<_>>();
        env.insert("PATH", std::env::join_paths(path).unwrap());
        env.insert("NEKOSTREAM_TEST_GH_LOG", log.as_os_str().into());
        env.insert(
            "NEKOSTREAM_TEST_GH_RELEASES",
            temp.path().as_os_str().into(),
        );
        env.insert("NEKOSTREAM_VERSION", "latest".into());
        success(install(temp.path(), &env));
        assert_eq!(
            invoke(temp.path(), &bin_dir.join("nekostream"), &env, "--version"),
            TAGS[1]
        );
        let calls: Vec<Vec<String>> = fs::read(&log)
            .unwrap()
            .split(|b| *b == b'\n')
            .filter(|v| !v.is_empty())
            .map(|line| {
                line.split(|b| *b == 0)
                    .filter(|v| !v.is_empty())
                    .map(|v| String::from_utf8(v.to_vec()).unwrap())
                    .collect()
            })
            .collect();
        assert_eq!(calls[0], ["auth", "status", "--hostname", "github.com"]);
        assert_eq!(
            calls[1],
            [
                "release",
                "view",
                "--repo",
                "nekoo-moe/NekoStream-CLI",
                "--json",
                "tagName",
                "--jq",
                ".tagName"
            ]
        );
        assert_eq!(
            &calls[2][..10],
            &[
                "release",
                "download",
                TAGS[1],
                "--repo",
                "nekoo-moe/NekoStream-CLI",
                "--pattern",
                &asset_name(),
                "--pattern",
                &format!("{}.sha256", asset_name()),
                "--dir"
            ]
        );
        assert_eq!(calls.len(), 3);
        let before = fs::read(&log).unwrap();
        env.insert("NEKOSTREAM_RELEASE_BASE_URL", server.url.clone().into());
        env.insert("NEKOSTREAM_VERSION", TAGS[0].into());
        success(install(temp.path(), &env));
        assert_eq!(fs::read(&log).unwrap(), before);
        assert_eq!(
            invoke(temp.path(), &bin_dir.join("nekostream"), &env, "--version"),
            TAGS[0]
        );
    }

    #[test]
    fn native_linux_installer_rejects_bad_checksum_and_missing_cef_before_switching() {
        let temp = tempfile::tempdir().unwrap();
        let server = ReleaseServer::new(assets(temp.path(), None));
        let install_dir = temp.path().join("stable installation");
        let bin_dir = temp.path().join("commands");
        let mut env = base_env(&server, &install_dir, &bin_dir);
        env.insert("NEKOSTREAM_VERSION", TAGS[0].into());
        success(install(temp.path(), &env));
        let original = fs::read(bin_dir.join("nekostream")).unwrap();
        let checksum_path = format!("/download/{}/{}.sha256", TAGS[1], asset_name());
        server.replace(
            checksum_path.clone(),
            format!("{}  {}\n", "0".repeat(64), asset_name()).into_bytes(),
        );
        env.insert("NEKOSTREAM_VERSION", TAGS[1].into());
        let failed = install(temp.path(), &env);
        assert!(!failed.status.success());
        assert!(String::from_utf8_lossy(&failed.stderr).contains("SHA-256"));
        for (missing, message) in [
            ("player/nekostream-player", "missing the Rust player"),
            ("player/player-bundle.json", "missing the player manifest"),
            ("player/cef/libcef.so", "missing CEF libcef.so"),
            ("player/cef/resources.pak", "missing CEF resources.pak"),
            (
                "player/cef/locales/en-US.pak",
                "missing CEF locales/en-US.pak",
            ),
        ] {
            let archive = release(temp.path(), TAGS[1], None, Some(missing));
            server.replace(checksum_path.clone(), checksum(&archive));
            server.replace(format!("/download/{}/{}", TAGS[1], asset_name()), archive);
            let failed = install(temp.path(), &env);
            assert!(
                !failed.status.success(),
                "accepted archive missing {missing}"
            );
            assert!(
                String::from_utf8_lossy(&failed.stderr).contains(message),
                "unexpected failure for {missing}: {}",
                String::from_utf8_lossy(&failed.stderr)
            );
            assert_eq!(fs::read(bin_dir.join("nekostream")).unwrap(), original);
            assert_eq!(
                fs::read_link(install_dir.join("current")).unwrap(),
                Path::new("releases").join(TAGS[0])
            );
            assert!(!install_dir.join("releases").join(TAGS[1]).exists());
        }
    }
}

#[cfg(windows)]
mod windows {
    use super::*;

    // The real installer updates the current user's PATH. Serialize its children and
    // restore the value in PowerShell's finally block, including failure cases.
    static INSTALL_LOCK: Mutex<()> = Mutex::new(());

    struct Fixture {
        temp: tempfile::TempDir,
        executable: PathBuf,
        installer_wrapper: PathBuf,
        launcher_wrapper: PathBuf,
    }
    impl Fixture {
        fn new() -> Self {
            let temp = tempfile::tempdir().unwrap();
            let source = temp.path().join("fixture.rs");
            let executable = temp.path().join("fixture.exe");
            // This PE observes the environment supplied by the actual CMD launcher,
            // and also provides an authenticated gh fixture without a Node runtime.
            fs::write(&source, r#"
use std::{env, fs, io::Write, path::PathBuf};
fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.first().is_some_and(|arg| arg == "auth" || arg == "release") {
        let mut log = fs::OpenOptions::new().create(true).append(true)
            .open(env::var_os("NEKOSTREAM_TEST_GH_LOG").unwrap()).unwrap();
        for arg in &args { log.write_all(arg.as_bytes()).unwrap(); log.write_all(&[0]).unwrap(); }
        log.write_all(b"\n").unwrap();
        match args.get(1).map(String::as_str) {
            Some("status") => assert_eq!(args, ["auth", "status", "--hostname", "github.com"]),
            Some("view") => {
                assert_eq!(args, ["release", "view", "--repo", "github.com/nekoo-moe/NekoStream-CLI", "--json", "tagName", "--jq", ".tagName"]);
                println!("v1.0.1");
            }
            Some("download") => {
                assert_eq!(args.len(), 11);
                assert_eq!(&args[..10], ["release", "download", "v1.0.1", "--repo", "github.com/nekoo-moe/NekoStream-CLI", "--pattern", "nekostream-win32-x64.zip", "--pattern", "nekostream-win32-x64.zip.sha256", "--dir"]);
                let releases = PathBuf::from(env::var_os("NEKOSTREAM_TEST_GH_RELEASES").unwrap());
                for index in [6, 8] {
                    fs::copy(releases.join(&args[2]).join(&args[index]), PathBuf::from(&args[10]).join(&args[index])).unwrap();
                }
            }
            _ => panic!("unexpected gh arguments: {args:?}"),
        }
    } else if args.first().is_some_and(|arg| arg == "--install-metadata") {
        for key in ["NEKOSTREAM_INSTALL_DIR", "NEKOSTREAM_BIN_DIR", "NEKOSTREAM_PLAYER_DIR"] {
            println!("{}", env::var(key).unwrap_or_default());
        }
    } else if args.first().is_some_and(|arg| arg == "--player-dir") {
        assert_eq!(args.len(), 4);
        assert_eq!(&args[2..], ["doctor", "--json"]);
        if let Some(capture) = env::var_os("NEKOSTREAM_TEST_MAINTENANCE_CAPTURE") {
            let executable = env::current_exe().unwrap();
            fs::write(capture, format!("{}\n{}\n{}\n{}\n",
                env::var("NEKOSTREAM_INSTALL_DIR").unwrap(),
                env::var("NEKOSTREAM_BIN_DIR").unwrap(), args[1],
                executable.parent().unwrap().file_name().unwrap().to_str().unwrap())).unwrap();
        }
        if env::var("NEKOSTREAM_TEST_MAINTENANCE_FAIL").as_deref() == Ok("1") {
            std::process::exit(1);
        }
    } else {
        assert_eq!(args, ["--version"]);
        let executable = env::current_exe().unwrap();
        println!("{}", executable.parent().unwrap().file_name().unwrap().to_str().unwrap());
    }
}
"#).unwrap();
            let mut compiler =
                Command::new(std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into()));
            compiler
                .arg("--edition=2024")
                .arg(&source)
                .arg("-o")
                .arg(&executable);
            success(run(compiler));
            let installer_wrapper = temp.path().join("invoke-installer.ps1");
            fs::write(
                &installer_wrapper,
                r#"$ErrorActionPreference = 'Stop'
$savedUserPath = [Environment]::GetEnvironmentVariable('Path', 'User')
try { Get-Content -LiteralPath $env:NEKOSTREAM_TEST_INSTALLER -Raw | Invoke-Expression }
finally { [Environment]::SetEnvironmentVariable('Path', $savedUserPath, 'User') }
"#,
            )
            .unwrap();
            let launcher_wrapper = temp.path().join("invoke-launcher.ps1");
            fs::write(
                &launcher_wrapper,
                r#"$ErrorActionPreference = 'Stop'
$cliArgs = @(ConvertFrom-Json $env:NEKOSTREAM_TEST_CLI_ARGS)
& $env:NEKOSTREAM_TEST_LAUNCHER @cliArgs
if ($LASTEXITCODE -ne 0) { throw "Launcher exited $LASTEXITCODE" }
"#,
            )
            .unwrap();
            Self {
                temp,
                executable,
                installer_wrapper,
                launcher_wrapper,
            }
        }
        fn path(&self) -> &Path {
            self.temp.path()
        }
        fn powershell(&self, script: &Path, env: &Environment) -> Output {
            self.powershell_using("pwsh", script, env)
        }
        fn powershell_using(&self, shell: &str, script: &Path, env: &Environment) -> Output {
            let mut command = clean_command(shell, self.path(), env);
            command
                .args([
                    "-NoLogo",
                    "-NoProfile",
                    "-NonInteractive",
                    "-ExecutionPolicy",
                    "Bypass",
                    "-File",
                ])
                .arg(script);
            run(command)
        }
        fn install(&self, env: &Environment) -> Output {
            self.install_using("pwsh", env)
        }
        fn install_using(&self, shell: &str, env: &Environment) -> Output {
            let mut env = env.clone();
            env.insert(
                "NEKOSTREAM_TEST_INSTALLER",
                root().join("install.ps1").into_os_string(),
            );
            self.powershell_using(shell, &self.installer_wrapper, &env)
        }
        fn invoke(&self, launcher: &Path, env: &Environment, args: &[&str]) -> String {
            let mut env = env.clone();
            env.insert("NEKOSTREAM_TEST_LAUNCHER", launcher.as_os_str().into());
            env.insert(
                "NEKOSTREAM_TEST_CLI_ARGS",
                serde_json::to_string(args).unwrap().into(),
            );
            success(self.powershell(&self.launcher_wrapper, &env))
        }
        fn metadata(&self, launcher: &Path, env: &Environment) -> Vec<String> {
            self.invoke(launcher, env, &["--install-metadata"])
                .lines()
                .map(str::to_owned)
                .collect()
        }
    }

    fn assert_metadata(actual: &[String], install: &Path, bin: &Path, player: &Path) {
        assert_eq!(actual.len(), 3);
        for (actual, expected) in actual.iter().zip([install, bin, player]) {
            assert_eq!(
                fs::canonicalize(actual).unwrap(),
                fs::canonicalize(expected).unwrap()
            );
        }
    }

    #[test]
    fn native_windows_installer_upgrades_unicode_quoted_paths_and_preserves_update_metadata() {
        let _lock = INSTALL_LOCK.lock().unwrap();
        let fixture = Fixture::new();
        let server = ReleaseServer::new(assets(fixture.path(), Some(&fixture.executable)));
        let install_dir = fixture
            .path()
            .join("Ứng dụng with spaces and ' quote !bang!");
        let bin_dir = install_dir.join("bin");
        let launcher = bin_dir.join("nekostream.cmd");
        let mut env = base_env(&server, &install_dir, &bin_dir);
        let maintenance = fixture.path().join("maintenance.txt");
        env.insert(
            "NEKOSTREAM_TEST_MAINTENANCE_CAPTURE",
            maintenance.as_os_str().into(),
        );
        env.insert("NEKOSTREAM_TEST_MAINTENANCE_FAIL", "1".into());
        env.insert("NEKOSTREAM_VERSION", "latest".into());
        for tag in TAGS {
            server.select(tag);
            // Exercise the documented `irm ... | iex` entry point in both the
            // built-in Windows PowerShell 5.1 and PowerShell 7, not only pwsh.
            for shell in ["powershell.exe", "pwsh"] {
                let mut install_env = env.clone();
                install_env.insert(
                    "NEKOSTREAM_PLAYER_DIR",
                    fixture
                        .path()
                        .join("Unavailable inherited player")
                        .into_os_string(),
                );
                assert!(
                    success(fixture.install_using(shell, &install_env))
                        .contains(&format!("Installed NekoStream {tag}"))
                );
                assert_eq!(fixture.invoke(&launcher, &env, &["--version"]), tag);
                let maintained = fs::read_to_string(&maintenance).unwrap();
                let values: Vec<_> = maintained.lines().collect();
                let player = install_dir.join("releases").join(tag).join("player");
                assert_metadata(
                    &values[..3]
                        .iter()
                        .map(|s| s.to_string())
                        .collect::<Vec<_>>(),
                    &install_dir,
                    &bin_dir,
                    &player,
                );
                assert_eq!(values[3], tag);
            }
            let player = install_dir.join("releases").join(tag).join("player");
            assert_metadata(
                &fixture.metadata(&launcher, &env),
                &install_dir,
                &bin_dir,
                &player,
            );
            assert!(player.join("nekostream-player.exe").is_file());
            assert!(player.join("player-bundle.json").is_file());
            assert!(!player.join("player-main.js").exists());
            for asset in NATIVE_ASSETS {
                assert!(player.join(asset).is_file(), "missing installed {asset}");
            }
            let mut inherited = env.clone();
            inherited.insert(
                "NEKOSTREAM_INSTALL_DIR",
                fixture
                    .path()
                    .join("inherited other install")
                    .into_os_string(),
            );
            inherited.insert(
                "NEKOSTREAM_BIN_DIR",
                fixture.path().join("inherited other bin").into_os_string(),
            );
            assert_metadata(
                &fixture.metadata(&launcher, &inherited),
                &install_dir,
                &bin_dir,
                &player,
            );
            let override_player = fixture.path().join("Player tùy chọn ' override !bang!");
            fs::create_dir_all(&override_player).unwrap();
            inherited.insert("NEKOSTREAM_PLAYER_DIR", override_player.as_os_str().into());
            let metadata = fixture.metadata(&launcher, &inherited);
            assert_metadata(&metadata, &install_dir, &bin_dir, &override_player);
            assert_eq!(metadata[2], override_player.to_str().unwrap());
        }

        // A 32-bit shell on x64 must still select the x64 package. An ARM64
        // native OS must not be mistaken for the emulated x86 process.
        let mut architecture_env = env.clone();
        architecture_env.insert("PROCESSOR_ARCHITECTURE", "x86".into());
        architecture_env.insert("PROCESSOR_ARCHITEW6432", "AMD64".into());
        for shell in ["powershell.exe", "pwsh"] {
            success(fixture.install_using(shell, &architecture_env));
            architecture_env.insert("PROCESSOR_ARCHITEW6432", "ARM64".into());
            let failed = fixture.install_using(shell, &architecture_env);
            assert!(!failed.status.success());
            assert!(String::from_utf8_lossy(&failed.stderr).contains("Windows ARM64"));
            architecture_env.insert("PROCESSOR_ARCHITEW6432", "AMD64".into());
        }

        let parent = fixture.path().join("check-launcher-environment.cmd");
        fs::write(&parent, "@echo off\r\nset \"NEKOSTREAM_PLAYER_DIR=\"\r\ncall \"%NEKOSTREAM_TEST_REAL_LAUNCHER%\" --version\r\nif errorlevel 1 exit /b 90\r\nif defined NEKOSTREAM_PLAYER_DIR exit /b 91\r\nexit /b 0\r\n").unwrap();
        env.insert("NEKOSTREAM_TEST_REAL_LAUNCHER", launcher.as_os_str().into());
        assert_eq!(fixture.invoke(&parent, &env, &[]), TAGS[1]);

        let driver = fixture.path().join("delayed-expansion-driver.cmd");
        fs::write(
            &driver,
            "@echo off\r\n\"!NEKOSTREAM_TEST_LAUNCHER!\" --version\r\n",
        )
        .unwrap();
        let wrapper = fixture.path().join("invoke-delayed-expansion.ps1");
        fs::write(
            &wrapper,
            r#"$ErrorActionPreference = 'Stop'
$commandLine = 'call "%NEKOSTREAM_TEST_DELAYED_DRIVER%"'
& $env:ComSpec /d /v:on /c $commandLine
if ($LASTEXITCODE -ne 0) { throw "Delayed-expansion launcher exited $LASTEXITCODE" }
"#,
        )
        .unwrap();
        env.insert("NEKOSTREAM_TEST_DELAYED_DRIVER", driver.into_os_string());
        env.insert("NEKOSTREAM_TEST_LAUNCHER", launcher.into_os_string());
        assert_eq!(success(fixture.powershell(&wrapper, &env)), TAGS[1]);
        write_installer_report();
    }

    #[test]
    fn native_windows_installer_uses_authenticated_gh_and_honors_custom_download_endpoint() {
        let _lock = INSTALL_LOCK.lock().unwrap();
        let fixture = Fixture::new();
        let server = ReleaseServer::new(assets(fixture.path(), Some(&fixture.executable)));
        let mock_bin = fixture.path().join("mock commands");
        fs::create_dir_all(&mock_bin).unwrap();
        fs::copy(&fixture.executable, mock_bin.join("gh.exe")).unwrap();
        let install_dir = fixture.path().join("Private release ' ứng dụng !bang!");
        let bin_dir = install_dir.join("bin");
        let launcher = bin_dir.join("nekostream.cmd");
        let log = fixture.path().join("gh-calls.bin");
        let mut env = base_env(&server, &install_dir, &bin_dir);
        env.remove("NEKOSTREAM_RELEASE_BASE_URL");
        env.remove("NEKOSTREAM_API_BASE_URL");
        let path = std::iter::once(mock_bin)
            .chain(std::env::split_paths(
                &std::env::var_os("PATH").unwrap_or_default(),
            ))
            .collect::<Vec<_>>();
        env.insert("PATH", std::env::join_paths(path).unwrap());
        env.insert("NEKOSTREAM_TEST_GH_LOG", log.as_os_str().into());
        env.insert(
            "NEKOSTREAM_TEST_GH_RELEASES",
            fixture.path().as_os_str().into(),
        );
        env.insert("NEKOSTREAM_VERSION", "latest".into());
        success(fixture.install(&env));
        assert_eq!(fixture.invoke(&launcher, &env, &["--version"]), TAGS[1]);
        let calls: Vec<Vec<String>> = fs::read(&log)
            .unwrap()
            .split(|byte| *byte == b'\n')
            .filter(|line| !line.is_empty())
            .map(|line| {
                line.split(|byte| *byte == 0)
                    .filter(|arg| !arg.is_empty())
                    .map(|arg| String::from_utf8(arg.to_vec()).unwrap())
                    .collect()
            })
            .collect();
        assert_eq!(calls.len(), 3);
        assert_eq!(calls[0], ["auth", "status", "--hostname", "github.com"]);
        assert_eq!(
            calls[1],
            [
                "release",
                "view",
                "--repo",
                "github.com/nekoo-moe/NekoStream-CLI",
                "--json",
                "tagName",
                "--jq",
                ".tagName"
            ]
        );
        assert_eq!(
            &calls[2][..10],
            &[
                "release",
                "download",
                TAGS[1],
                "--repo",
                "github.com/nekoo-moe/NekoStream-CLI",
                "--pattern",
                &asset_name(),
                "--pattern",
                &format!("{}.sha256", asset_name()),
                "--dir"
            ]
        );
        assert_eq!(calls[2].len(), 11);
        let before = fs::read(&log).unwrap();
        env.insert("NEKOSTREAM_RELEASE_BASE_URL", server.url.clone().into());
        env.insert("NEKOSTREAM_VERSION", "1.0.0".into());
        success(fixture.install(&env));
        assert_eq!(fs::read(&log).unwrap(), before);
        assert_eq!(fixture.invoke(&launcher, &env, &["--version"]), TAGS[0]);
    }

    #[test]
    fn native_windows_installer_rejects_bad_checksum_and_missing_cef_before_switching() {
        let _lock = INSTALL_LOCK.lock().unwrap();
        let fixture = Fixture::new();
        let server = ReleaseServer::new(assets(fixture.path(), Some(&fixture.executable)));
        let install_dir = fixture.path().join("Stable installation");
        let bin_dir = install_dir.join("bin");
        let launcher = bin_dir.join("nekostream.cmd");
        let mut env = base_env(&server, &install_dir, &bin_dir);
        env.insert("NEKOSTREAM_VERSION", TAGS[0].into());
        success(fixture.install(&env));
        let original = fs::read(&launcher).unwrap();
        let checksum_path = format!("/download/{}/{}.sha256", TAGS[1], asset_name());
        server.replace(
            checksum_path.clone(),
            format!("{}  {}\n", "0".repeat(64), asset_name()).into_bytes(),
        );
        env.insert("NEKOSTREAM_VERSION", TAGS[1].into());
        let failed = fixture.install(&env);
        assert!(!failed.status.success());
        assert!(String::from_utf8_lossy(&failed.stderr).contains("SHA-256"));
        for (missing, message) in [
            ("player/nekostream-player.exe", "missing the Rust player"),
            (
                "player/nekostream-player.dll",
                "missing native player asset: nekostream-player.dll",
            ),
            (
                "player/nekostream-player.exe.manifest",
                "missing native player asset: nekostream-player.exe.manifest",
            ),
            (
                "player/player-bundle.json",
                "missing native player asset: player-bundle.json",
            ),
            (
                "player/libcef.dll",
                "missing native player asset: libcef.dll",
            ),
            (
                "player/resources.pak",
                "missing native player asset: resources.pak",
            ),
            (
                "player/locales/en-US.pak",
                "missing native player asset: locales\\en-US.pak",
            ),
        ] {
            let archive = release(
                fixture.path(),
                TAGS[1],
                Some(&fixture.executable),
                Some(missing),
            );
            server.replace(checksum_path.clone(), checksum(&archive));
            server.replace(format!("/download/{}/{}", TAGS[1], asset_name()), archive);
            let failed = fixture.install(&env);
            assert!(
                !failed.status.success(),
                "accepted archive missing {missing}"
            );
            assert!(
                String::from_utf8_lossy(&failed.stderr).contains(message),
                "unexpected failure for {missing}: {}",
                String::from_utf8_lossy(&failed.stderr)
            );
            assert_eq!(fs::read(&launcher).unwrap(), original);
            assert_eq!(fixture.invoke(&launcher, &env, &["--version"]), TAGS[0]);
            assert!(!install_dir.join("releases").join(TAGS[1]).exists());
        }
    }
}
