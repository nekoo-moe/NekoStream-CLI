//! Exercise automatic cleanup through the real CLI startup, with inert runtime
//! assets and isolated installation/data directories. No browser is launched.
#![cfg(any(target_os = "linux", windows))]

use nekostream::playback::{CEF_BINDING_VERSION, CEF_VERSION};
use nekostream::storage::Storage;
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::Mutex,
};

// Linux can briefly inherit another thread's writable binary-copy descriptor
// across fork before close-on-exec, yielding ETXTBSY. Keep copy/spawn fixtures
// sequential; cleanup itself still observes the real system process table.
static FIXTURE_LOCK: Mutex<()> = Mutex::new(());

const USER_FILES: &[(&str, &str)] = &[
    ("settings.json", "{\"defaultProvider\":\"anime47\"}\n"),
    ("history.json", "[{\"id\":\"preserve-watch-progress\"}]\n"),
    (
        "auth-sessions.json",
        "{\"encrypted\":\"preserve-session\"}\n",
    ),
    ("domain-cache.json", "{\"provider\":\"preserve-domain\"}\n"),
    ("probe-cooldown.json", "{\"preserve\":true}\n"),
    ("rust-update-cache.json", "{\"preserve\":true}\n"),
    (
        "provider-personal.json",
        "{\"preserve\":\"unknown-user-data\"}\n",
    ),
];

struct Fixture {
    _temporary: tempfile::TempDir,
    home: PathBuf,
    root: PathBuf,
    data: PathBuf,
    current: PathBuf,
    previous: PathBuf,
    oldest: PathBuf,
    duplicate: PathBuf,
    chromium: PathBuf,
    electron: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let temporary = tempfile::tempdir().unwrap();
        let home = temporary.path().join("isolated home");
        let root = home.join("Ứng dụng with spaces and ' quote");
        let data = home.join(".nekostream-cli");
        fs::create_dir_all(root.join("bin")).unwrap();
        fs::create_dir_all(&data).unwrap();

        let current = bundle(
            &root,
            &format!("v{}", env!("CARGO_PKG_VERSION")),
            env!("CARGO_PKG_VERSION"),
        );
        let previous = bundle(&root, "v2000.3.0-012345abcdef-123", "2000.3.0");
        let oldest = bundle(&root, "v2000.1.0", "2000.1.0");
        let duplicate = bundle(
            &root,
            &format!("v{}-abcdef012345-456", env!("CARGO_PKG_VERSION")),
            env!("CARGO_PKG_VERSION"),
        );
        select(&root, &current);

        for (name, contents) in USER_FILES {
            fs::write(data.join(name), contents).unwrap();
        }
        for name in [
            "player/cef/154/default/Cookies",
            "player/cef/154/player/Local Storage/provider-session",
            "personal-library/important.txt",
        ] {
            write(&data.join(name), "important persistent user data");
        }
        let chromium = data.join(format!("chromium-{}-1796000000000000000", u32::MAX));
        write(&chromium.join("Default/Cache/stale"), "disposable cache");
        write(&chromium.join("Local State"), "temporary Chromium profile");
        let platform = if cfg!(windows) {
            "win32-x64"
        } else {
            "linux-x64"
        };
        let electron = data.join("electron/45.4.1").join(platform);
        for name in [
            if cfg!(windows) {
                "electron.exe"
            } else {
                "electron"
            },
            "icudtl.dat",
            "resources.pak",
        ] {
            write(&electron.join(name), "legacy binary fixture");
        }
        write(&electron.join("version"), "45.4.1\n");
        // Unknown siblings may be user data and must not authorize deletion.
        write(&data.join("electron/personal-notes.txt"), "preserve notes");
        write(
            &root.join("releases/custom-important-release/notes.txt"),
            "preserve custom release",
        );

        Self {
            _temporary: temporary,
            home,
            root,
            data,
            current,
            previous,
            oldest,
            duplicate,
            chromium,
            electron,
        }
    }

    fn doctor(&self, release: &Path) {
        self.doctor_with_data(release, &self.data);
    }

    fn doctor_with_data(&self, release: &Path, data: &Path) {
        let mut command = Command::new(release.join(cli_name()));
        for (key, _) in std::env::vars_os() {
            if key
                .to_string_lossy()
                .to_ascii_uppercase()
                .starts_with("NEKOSTREAM_")
            {
                command.env_remove(key);
            }
        }
        if cfg!(windows) {
            command.env("NEKOSTREAM_CLEANUP_TRACE", "1");
        }
        let output = command
            .args(["--data-dir"])
            .arg(data)
            .arg("--player-dir")
            .arg(release.join("player"))
            .args(["doctor", "--json"])
            .env("HOME", &self.home)
            .env("USERPROFILE", &self.home)
            .env("LOCALAPPDATA", self.home.join("AppData/Local"))
            .env("XDG_DATA_HOME", self.home.join(".local/share"))
            .env("NEKOSTREAM_INSTALL_DIR", &self.root)
            .env("NEKOSTREAM_BIN_DIR", self.root.join("bin"))
            .stdin(Stdio::null())
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "doctor failed: {}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(
            output.stderr.is_empty(),
            "unexpected startup diagnostics: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let result: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(result["data"]["playerStatus"], "available");
    }

    fn assert_user_data_preserved(&self) {
        let store = Storage::new(self.data.clone());
        for (name, contents) in USER_FILES {
            if *name == "provider-personal.json" {
                assert_eq!(fs::read_to_string(self.data.join(name)).unwrap(), *contents);
            } else {
                let expected: Value = serde_json::from_str(contents).unwrap();
                assert_eq!(store.read_json(name).unwrap(), expected, "{name}");
                assert!(
                    !self.data.join(name).exists(),
                    "migrated data should no longer be stored as a plain JSON file: {name}"
                );
            }
        }
        for name in [
            "player/cef/154/default/Cookies",
            "player/cef/154/player/Local Storage/provider-session",
            "personal-library/important.txt",
        ] {
            assert_eq!(
                fs::read_to_string(self.data.join(name)).unwrap(),
                "important persistent user data"
            );
        }
        assert_eq!(
            fs::read_to_string(self.data.join("electron/personal-notes.txt")).unwrap(),
            "preserve notes"
        );
        assert_eq!(
            fs::read_to_string(
                self.root
                    .join("releases/custom-important-release/notes.txt")
            )
            .unwrap(),
            "preserve custom release"
        );
        assert!(self.data.join("nekostream.db").is_file());
    }

    fn assert_cleanup_report(&self, data: &Path) {
        let report = store_cleanup_report(data);
        assert_eq!(report["version"], env!("CARGO_PKG_VERSION"));
        assert!(report["bytesRemaining"].as_u64().is_some());
    }

    fn inventory(&self) -> Vec<String> {
        [
            &self.current,
            &self.previous,
            &self.oldest,
            &self.duplicate,
            &self.chromium,
            &self.electron,
            &self.root.join(".cleanup.lock"),
            &self.current.join(".nekostream-in-use"),
        ]
        .into_iter()
        .map(|p| format!("{}: exists={}", p.display(), p.exists()))
        .collect()
    }
}

fn store_cleanup_report(data: &Path) -> Value {
    Storage::new(data.to_owned())
        .read_json("cleanup-report.json")
        .expect("startup should record automatic cleanup status in SQLite")
}

#[cfg(target_os = "linux")]
struct Running(std::process::Child);

#[cfg(target_os = "linux")]
impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn cli_name() -> &'static str {
    if cfg!(windows) {
        "nekostream.exe"
    } else {
        "nekostream"
    }
}

fn write(path: &Path, contents: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, contents).unwrap();
}

fn bundle(root: &Path, name: &str, version: &str) -> PathBuf {
    let release = root.join("releases").join(name);
    let player = release.join("player");
    let cef = if cfg!(windows) {
        player.clone()
    } else {
        player.join("cef")
    };
    fs::create_dir_all(cef.join("locales")).unwrap();
    fs::copy(env!("CARGO_BIN_EXE_nekostream"), release.join(cli_name())).unwrap();
    let helper = player.join(if cfg!(windows) {
        "nekostream-player.exe"
    } else {
        "nekostream-player"
    });
    fs::write(&helper, "inert executable player fixture").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&helper, fs::Permissions::from_mode(0o755)).unwrap();
    }
    #[cfg(windows)]
    for name in ["nekostream-player.dll", "nekostream-player.exe.manifest"] {
        fs::write(player.join(name), "inert Windows player fixture").unwrap();
    }
    for name in [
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
    ] {
        fs::write(cef.join(name), "inert matching CEF fixture").unwrap();
    }
    fs::write(
        player.join("player-bundle.json"),
        json!({
            "schemaVersion":1,
            "cliVersion":version,
            "cefVersion":CEF_VERSION,
            "cefBindingVersion":CEF_BINDING_VERSION,
        })
        .to_string(),
    )
    .unwrap();
    release
}

fn select(root: &Path, release: &Path) {
    #[cfg(unix)]
    std::os::unix::fs::symlink(release, root.join("current")).unwrap();
    #[cfg(windows)]
    fs::write(
        root.join("bin/nekostream.cmd"),
        format!(
            "@echo off\r\nrem Managed by the NekoStream installer.\r\n\"%~dp0..\\releases\\{}\\nekostream.exe\" %*\r\n",
            release.file_name().unwrap().to_str().unwrap()
        ),
    )
    .unwrap();
}

#[test]
fn first_managed_start_migrates_old_files_and_preserves_recovery_and_user_data() {
    let _lock = FIXTURE_LOCK
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    let fixture = Fixture::new();
    fixture.doctor(&fixture.current);
    assert!(
        !fixture.oldest.exists(),
        "old binary bundle must be removed: {:?}",
        fixture.inventory()
    );
    assert!(
        !fixture.duplicate.exists(),
        "duplicate current bundle must be removed"
    );
    assert!(
        !fixture.chromium.exists(),
        "dead Chromium profile must be removed"
    );
    assert!(
        !fixture.electron.exists(),
        "obsolete Electron binary must be removed"
    );
    assert!(fixture.current.join(cli_name()).is_file());
    assert!(fixture.previous.join(cli_name()).is_file());
    fixture.assert_user_data_preserved();
    fixture.assert_cleanup_report(&fixture.data);
    // Startup housekeeping remains safe and idempotent on the next command.
    fixture.doctor(&fixture.current);
    assert!(fixture.previous.join(cli_name()).is_file());
    fixture.assert_user_data_preserved();
}

#[test]
fn starting_an_unselected_bundle_cannot_delete_older_files() {
    let _lock = FIXTURE_LOCK
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    let fixture = Fixture::new();
    fixture.doctor(&fixture.duplicate);
    for keep in [
        &fixture.current,
        &fixture.previous,
        &fixture.oldest,
        &fixture.duplicate,
        &fixture.chromium,
        &fixture.electron,
    ] {
        assert!(
            keep.exists(),
            "unselected startup removed {}",
            keep.display()
        );
    }
    fixture.assert_user_data_preserved();
}

#[test]
fn active_installation_lock_defers_maintenance_without_blocking_the_cli() {
    let _guard = FIXTURE_LOCK.lock().unwrap();
    let fixture = Fixture::new();
    let lock = nekostream::cleanup::lock_installation(&fixture.root).unwrap();
    fixture.doctor(&fixture.current);
    assert!(fixture.oldest.exists());
    assert!(fixture.chromium.exists());
    assert!(fixture.electron.exists());
    fixture.assert_user_data_preserved();
    drop(lock);
    fixture.doctor(&fixture.current);
    assert!(!fixture.oldest.exists());
    assert!(!fixture.chromium.exists());
    assert!(!fixture.electron.exists());
    fixture.assert_user_data_preserved();
}

#[test]
fn custom_data_directory_still_migrates_legacy_home_without_touching_user_data() {
    let _lock = FIXTURE_LOCK
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    let fixture = Fixture::new();
    let custom = fixture.home.join("custom persistent data");
    write(
        &custom.join("history.json"),
        "preserve custom watch history",
    );
    let custom_profile = custom.join(format!("chromium-{}-1796000000000000001", u32::MAX));
    write(
        &custom_profile.join("Local State"),
        "abandoned custom profile",
    );

    fixture.doctor_with_data(&fixture.current, &custom);

    assert!(
        !fixture.chromium.exists(),
        "legacy default data must be migrated"
    );
    assert!(
        !fixture.electron.exists(),
        "legacy npm runtime must be migrated"
    );
    assert!(
        !custom_profile.exists(),
        "custom disposable profile must be removed"
    );
    assert_eq!(
        fs::read_to_string(custom.join("history.json")).unwrap(),
        "preserve custom watch history"
    );
    fixture.assert_cleanup_report(&custom);
    fixture.assert_user_data_preserved();
}

#[test]
fn real_shared_lease_and_live_profile_owner_postpone_cleanup_until_the_next_start() {
    let _lock = FIXTURE_LOCK
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    let fixture = Fixture::new();
    let live_profile = fixture.data.join(format!(
        "chromium-{}-1796000000000000002",
        std::process::id()
    ));
    write(
        &live_profile.join("Local State"),
        "profile owned by the test process",
    );
    let lease = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(fixture.oldest.join(".nekostream-in-use"))
        .unwrap();
    lease.lock_shared().unwrap();

    fixture.doctor(&fixture.current);
    assert!(
        fixture.oldest.exists(),
        "shared release lease must block pruning"
    );
    assert!(
        live_profile.exists(),
        "live profile owner must block pruning"
    );

    drop(lease);
    fixture.doctor(&fixture.current);
    assert!(
        !fixture.oldest.exists(),
        "next startup must retry a deferred release"
    );
    assert!(live_profile.exists());
    fixture.assert_user_data_preserved();
}

#[cfg(target_os = "linux")]
#[test]
fn real_process_using_a_pre_cleanup_binary_is_preserved_until_exit() {
    let _lock = FIXTURE_LOCK
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    let fixture = Fixture::new();
    // A legacy CLI has no release lease. Run an inert shell from its executable
    // path so this exercises the system process scan used for old installations.
    let executable = fixture.oldest.join(cli_name());
    fs::copy("/bin/sh", &executable).unwrap();
    let running = Running(
        Command::new(&executable)
            .args(["-c", "read ignored"])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap(),
    );

    fixture.doctor(&fixture.current);
    assert!(
        fixture.oldest.exists(),
        "active legacy executable must survive"
    );

    drop(running);
    fixture.doctor(&fixture.current);
    assert!(
        !fixture.oldest.exists(),
        "old legacy executable must be retried after exit"
    );
    fixture.assert_user_data_preserved();
}

#[cfg(target_os = "linux")]
#[test]
fn legacy_player_script_in_a_release_and_external_electron_runtime_survive_until_exit() {
    let _lock = FIXTURE_LOCK
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    let fixture = Fixture::new();
    let executable = fixture.electron.join("electron");
    fs::copy("/bin/sh", &executable).unwrap();
    // The old player runs Electron outside its release, passing the release's
    // JS entrypoint as a positional path. The inert shell only waits on stdin;
    // don't add a JS file that could independently trigger unknown-file guards.
    let running = Running(
        Command::new(&executable)
            .args(["-c", "read ignored"])
            .arg(fixture.oldest.join("player/player-main.js"))
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap(),
    );

    fixture.doctor(&fixture.current);
    assert!(
        fixture.oldest.exists(),
        "positional player entrypoint must protect its old release"
    );
    assert!(
        fixture.electron.exists(),
        "active external Electron runtime must survive"
    );

    drop(running);
    fixture.doctor(&fixture.current);
    assert!(
        !fixture.oldest.exists(),
        "unused release must be retried after the legacy player exits"
    );
    assert!(
        !fixture.electron.exists(),
        "unused Electron runtime must be retried after exit"
    );
    fixture.assert_user_data_preserved();
}
