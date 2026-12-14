//! Conservative housekeeping for installer-owned bundles and disposable CDP profiles.
//! Nothing here treats an arbitrary cache/data directory as disposable.
mod downloads;
mod legacy;
pub mod storage;

use serde_json::{Value, json};
use std::{
    collections::HashSet,
    fs::{self, File, OpenOptions},
    path::{Path, PathBuf},
};

/// Held for the CLI lifetime so another new CLI cannot prune this release.
pub struct ReleaseLease(File);

impl Drop for ReleaseLease {
    fn drop(&mut self) {
        let _ = self.0.unlock();
    }
}

/// A marked temporary directory can be safely retried after a killed updater.
pub fn new_update_directory(releases: &Path, tag: &str) -> Result<tempfile::TempDir, String> {
    downloads::new_update_directory(releases, tag)
}

/// Selection and rollback in the updater share the maintenance lock, so a
/// cleanup pass cannot prune a release while it is being activated.
pub fn lock_installation(root: &Path) -> Result<File, String> {
    let file = lock_file(&root.join(".cleanup.lock"))
        .ok_or("update: không mở được khóa thư mục cài đặt")?;
    file.lock()
        .map_err(|e| format!("update: không khóa được thư mục cài đặt: {e}"))?;
    Ok(file)
}

/// Best effort and silent: maintenance must never prevent normal CLI operation.
/// Run only from a complete, selected managed release, including the first run
/// after upgrading from versions which did not implement housekeeping.
pub fn on_start(data_dir: &Path, player_override: Option<&Path>) -> Option<ReleaseLease> {
    let executable = fs::canonicalize(std::env::current_exe().ok()?).ok()?;
    let release = executable.parent()?;
    let releases = release.parent()?;
    if releases.file_name()? != "releases" || !plain_directory(releases) {
        return None;
    }
    let root = releases.parent()?;
    let current_version = release_version(release)?;
    if current_version != version(env!("CARGO_PKG_VERSION"))?
        || crate::playback::native_runtime(Some(&release.join("player"))).is_err()
    {
        return None;
    }
    let lease = lock_file(&release.join(".nekostream-in-use"))?;
    lease.try_lock_shared().ok()?;
    let lease = ReleaseLease(lease);
    if !selected(root, release) {
        return Some(lease);
    }
    let Some(lock) = lock_file(&root.join(".cleanup.lock")) else {
        return Some(lease);
    };
    if lock.try_lock().is_err() {
        return Some(lease);
    }
    let data_dir = absolute(data_dir);
    let mut protected = Vec::new();
    protected.extend(player_override.map(absolute));
    for key in [
        "NEKOSTREAM_PLAYER_PATH",
        "NEKOSTREAM_PLAYER_DIR",
        "NEKOSTREAM_CEF_DIR",
    ] {
        protected.extend(std::env::var_os(key).map(|p| absolute(Path::new(&p))));
    }
    // Data snapshots (settings, auth, history, provider caches) and all persistent
    // player profiles, including player/cef/154, are deliberately outside this list.
    let report = if let Some(processes) = Processes::snapshot() {
        let report = maintain(root, release, &data_dir, &protected, &processes);
        // The npm runtime always used this location, even with --data-dir.
        if let Some(legacy) = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
            .map(|home| absolute(&PathBuf::from(home).join(".nekostream-cli")))
            .filter(|legacy| legacy != &data_dir)
        {
            protected.push(data_dir.clone());
            storage::maintain_to_limit(&legacy, &processes, &protected, u64::MAX);
        }
        report
    } else {
        storage::MaintenanceReport::blocked(&data_dir, storage::AUTO_CLEAN_LIMIT_BYTES)
    };
    save_maintenance_report(&data_dir, report);
    Some(lease)
}

fn save_maintenance_report(data_dir: &Path, report: storage::MaintenanceReport) {
    // The updater can run `doctor` before the first interactive launch. Keep
    // its savings visible throughout this release's notice cycle. The caller
    // holds the installation maintenance lock until this report is saved.
    let store = crate::storage::Storage::new(data_dir.to_owned());
    let previous = store
        .read_json("cleanup-report.json")
        .filter(|value| value["version"] == env!("CARGO_PKG_VERSION"))
        .and_then(|value| value["versionBytesRemoved"].as_u64())
        .unwrap_or(0);
    let value = json!({
        "version": env!("CARGO_PKG_VERSION"),
        "targetBytes": report.target_bytes,
        "bytesBefore": report.total_before_bytes,
        "bytesRemoved": report.bytes_removed,
        "versionBytesRemoved": previous.saturating_add(report.bytes_removed),
        "bytesRemaining": report.total_after_bytes,
        "failures": report.failures,
        "blocked": report.blocked,
    });
    let _ = store.write_json("cleanup-report.json", &value);
}

fn absolute(path: &Path) -> PathBuf {
    fs::canonicalize(path)
        .or_else(|_| std::path::absolute(path))
        .unwrap_or_else(|_| path.to_owned())
}

fn plain_directory(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.is_dir() && !link(&m))
}

fn link(metadata: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        metadata.file_attributes() & 0x400 != 0 // includes junctions/reparse points
    }
    #[cfg(not(windows))]
    {
        metadata.file_type().is_symlink()
    }
}

fn regular_file(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.is_file() && !link(&m))
}

fn lock_file(path: &Path) -> Option<File> {
    if let Ok(metadata) = fs::symlink_metadata(path)
        && (!metadata.is_file() || link(&metadata))
    {
        return None;
    }
    OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)
        .ok()
}

fn small_file(path: &Path) -> Option<Vec<u8>> {
    if !regular_file(path) || fs::metadata(path).ok()?.len() > 16 * 1024 {
        return None;
    }
    fs::read(path).ok().filter(|bytes| bytes.len() <= 16 * 1024)
}

fn version(text: &str) -> Option<[u64; 3]> {
    let mut parts = text.strip_prefix('v').unwrap_or(text).split('.');
    let mut result = [0; 3];
    for value in &mut result {
        let part = parts.next()?;
        if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        *value = part.parse().ok()?;
    }
    parts.next().is_none().then_some(result)
}

fn release_name(name: &str) -> Option<[u64; 3]> {
    let name = name.strip_prefix('v')?;
    let mut parts = name.split('-');
    let result = version(parts.next()?)?;
    match parts.next() {
        None => {}
        Some("local") => {
            let digest = parts.next()?;
            if digest.len() != 12
                || !digest.bytes().all(|byte| byte.is_ascii_hexdigit())
                || parts.next().is_some()
            {
                return None;
            }
        }
        Some(hash) => {
            let pid = parts.next()?;
            if hash.len() != 12
                || !hash.bytes().all(|byte| byte.is_ascii_hexdigit())
                || pid.parse::<u32>().ok()? == 0
                || parts.next().is_some()
            {
                return None;
            }
        }
    }
    Some(result)
}

fn release_version(path: &Path) -> Option<[u64; 3]> {
    let tag = release_name(path.file_name()?.to_str()?)?;
    (native_bundle_version(path)? == tag).then_some(tag)
}

fn native_bundle_version(path: &Path) -> Option<[u64; 3]> {
    if !plain_directory(path) || !plain_directory(&path.join("player")) {
        return None;
    }
    let manifest: Value =
        serde_json::from_slice(&small_file(&path.join("player/player-bundle.json"))?).ok()?;
    let tag = version(manifest["cliVersion"].as_str()?)?;
    let cli = if cfg!(windows) {
        "nekostream.exe"
    } else {
        "nekostream"
    };
    let player = if cfg!(windows) {
        "nekostream-player.exe"
    } else {
        "nekostream-player"
    };
    let cef = if cfg!(windows) {
        path.join("player")
    } else {
        path.join("player/cef")
    };
    let library = if cfg!(windows) {
        "libcef.dll"
    } else {
        "libcef.so"
    };
    (manifest["schemaVersion"] == 1
        && regular_file(&path.join(cli))
        && regular_file(&path.join("player").join(player))
        && plain_directory(&cef)
        && [
            library,
            "icudtl.dat",
            "resources.pak",
            "chrome_100_percent.pak",
            "chrome_200_percent.pak",
            "locales/en-US.pak",
        ]
        .iter()
        .all(|asset| regular_file(&cef.join(asset))))
    .then_some(tag)
}

/// Resolve the installer's active CLI without executing the launcher. A
/// desktop build can have a different version than the CLI on this machine.
pub(crate) fn selected_version(root: &Path) -> Option<[u64; 3]> {
    let releases = fs::canonicalize(root.join("releases")).ok()?;
    fs::read_dir(releases).ok()?.flatten().find_map(|entry| {
        let path = entry.path();
        selected(root, &path)
            .then(|| release_version(&path))
            .flatten()
    })
}

fn selected(root: &Path, release: &Path) -> bool {
    #[cfg(unix)]
    {
        fs::symlink_metadata(root.join("current")).is_ok_and(|m| m.file_type().is_symlink())
            && fs::canonicalize(root.join("current")).is_ok_and(|p| p == release)
    }
    #[cfg(windows)]
    {
        let Some(bytes) = small_file(&root.join("bin/nekostream.cmd")) else {
            return false;
        };
        let text = String::from_utf8_lossy(&bytes);
        let Some(name) = release.file_name().and_then(|s| s.to_str()) else {
            return false;
        };
        text.contains("Managed by the NekoStream installer")
            && text.lines().any(|line| {
                line.trim() == format!("\"%~dp0..\\releases\\{name}\\nekostream.exe\" %*")
            })
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = (root, release);
        false
    }
}

#[derive(Default)]
struct Processes {
    pids: HashSet<u32>,
    paths: Vec<PathBuf>,
}

#[cfg(windows)]
fn windows_path_key(path: &Path) -> PathBuf {
    // A process may name a file which has not been created yet. Resolve the
    // deepest existing prefix so short aliases such as RUNNER~1 still match
    // the long path returned for its parent directory by canonicalize().
    let resolved = path
        .ancestors()
        .find_map(|parent| {
            let mut resolved = fs::canonicalize(parent).ok()?;
            if parent != path {
                resolved.push(path.strip_prefix(parent).ok()?);
            }
            Some(resolved)
        })
        .unwrap_or_else(|| absolute(path));
    let value = resolved.to_string_lossy().replace('/', "\\");
    let value = value.replacen(r"\\?\UNC\", r"\\", 1);
    let value = value.strip_prefix(r"\\?\").unwrap_or(&value);
    PathBuf::from(value.to_lowercase())
}

impl Processes {
    fn uses(&self, directory: &Path) -> bool {
        #[cfg(windows)]
        {
            let directory = windows_path_key(directory);
            self.paths
                .iter()
                .any(|path| windows_path_key(path).starts_with(&directory))
        }
        #[cfg(not(windows))]
        {
            self.paths.iter().any(|path| path.starts_with(directory))
        }
    }

    fn arguments(&mut self, arguments: &[String], cwd: Option<&Path>) -> Option<()> {
        for (index, arg) in arguments.iter().enumerate() {
            // Old Electron hosts run player-main.js from the release while
            // their executable lives in the data directory. Keep that release
            // until the host exits, including when the parent CLI has crashed.
            let positional = Path::new(arg);
            if positional.is_absolute() {
                self.paths.push(absolute(positional));
            } else if positional
                .file_name()
                .is_some_and(|name| name == "player-main.js")
            {
                self.paths.push(absolute(&cwd?.join(positional)));
            }
            for flag in [
                "--user-data-dir",
                "--profile-dir",
                "--cef-dir",
                "--player-dir",
                "--data-dir",
            ] {
                let value = arg.strip_prefix(&format!("{flag}=")).or_else(|| {
                    (arg == flag)
                        .then(|| arguments.get(index + 1).map(String::as_str))
                        .flatten()
                });
                if let Some(path) = value.filter(|s| !s.is_empty()) {
                    let path = Path::new(path);
                    self.paths.push(absolute(&if path.is_absolute() {
                        path.to_owned()
                    } else {
                        cwd?.join(path)
                    }));
                }
            }
        }
        Some(())
    }

    #[cfg(target_os = "linux")]
    fn snapshot() -> Option<Self> {
        use std::os::unix::fs::MetadataExt;
        let uid = fs::metadata("/proc/self").ok()?.uid();
        let mut snapshot = Self::default();
        for entry in fs::read_dir("/proc").ok()? {
            let entry = entry.ok()?;
            let Some(pid) = entry.file_name().to_str().and_then(|s| s.parse().ok()) else {
                continue;
            };
            snapshot.pids.insert(pid);
            let path = entry.path();
            let Ok(metadata) = fs::metadata(&path) else {
                continue;
            };
            if metadata.uid() != uid {
                continue;
            }
            let bytes = match fs::read(path.join("cmdline")) {
                Ok(bytes) => bytes,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
                Err(_) => return None,
            };
            if bytes.is_empty() {
                continue;
            } // zombie/kernel thread
            let arguments: Vec<_> = bytes
                .split(|b| *b == 0)
                .map(|arg| String::from_utf8_lossy(arg).into_owned())
                .collect();
            match fs::read_link(path.join("exe")) {
                Ok(exe) => snapshot.paths.push(absolute(&exe)),
                Err(_) => {
                    // A process may have exited after cmdline was read.
                    if fs::read(path.join("cmdline")).is_ok_and(|bytes| bytes.is_empty())
                        || !path.exists()
                    {
                        continue;
                    }
                    // Sandboxed Chrome processes can hide /proc/exe while
                    // publishing their absolute executable in argv[0]. Keep
                    // that bundle and its profile instead of disabling every
                    // cleanup pass whenever a sandboxed renderer is present.
                    let executable = Path::new(arguments.first()?);
                    if !executable.is_absolute() {
                        // systemd's PAM session helper deliberately hides its
                        // executable/cwd and overwrites argv[0]. Verify its
                        // identity and parent; it cannot hold application files.
                        // All other uninspectable processes still defer cleanup.
                        if systemd_pam_helper(&path, &arguments) {
                            continue;
                        }
                        return None;
                    }
                    snapshot.paths.push(absolute(executable));
                }
            }
            let cwd = fs::read_link(path.join("cwd")).ok();
            snapshot.arguments(&arguments, cwd.as_deref())?;
        }
        Some(snapshot)
    }

    #[cfg(windows)]
    fn snapshot() -> Option<Self> {
        use std::os::windows::process::CommandExt;
        use std::{
            io::Read,
            process::{Command, Stdio},
            thread,
            time::{Duration, Instant},
        };
        // Static script: user-controlled paths never enter PowerShell source.
        let script = include_str!("cleanup/windows_processes.ps1");
        let mut child = Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command", script])
            .creation_flags(0x08000000)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        let stdout = child.stdout.take()?;
        let reader = thread::spawn(move || {
            let mut bytes = Vec::new();
            stdout
                .take(4 * 1024 * 1024)
                .read_to_end(&mut bytes)
                .map(|_| bytes)
        });
        // Bound cold CIM startup on freshly provisioned Windows runners.
        let deadline = Instant::now() + Duration::from_secs(8);
        let success = loop {
            match child.try_wait() {
                Ok(Some(status)) => break status.success(),
                Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(20)),
                _ => {
                    let _ = child.kill();
                    let _ = child.wait();
                    break false;
                }
            }
        };
        let bytes = reader.join().ok()?.ok()?;
        if !success || bytes.len() >= 4 * 1024 * 1024 {
            cleanup_trace("Windows process inspection failed or exceeded its bound");
            return None;
        }
        let data: Value = serde_json::from_slice(&bytes)
            .inspect_err(|_| cleanup_trace("Windows process inspection returned invalid JSON"))
            .ok()?;
        if let Some(error) = data["inspectionError"].as_str() {
            cleanup_trace(error);
            return None;
        }
        let mut snapshot = Self::default();
        for pid in data["pids"].as_array()? {
            snapshot.pids.insert(pid.as_u64()?.try_into().ok()?);
        }
        for process in data["processes"].as_array()? {
            // Protected processes which cannot be inspected postpone deletion.
            snapshot
                .paths
                .push(absolute(Path::new(process["ExecutablePath"].as_str()?)));
            let command = process["CommandLine"].as_str()?;
            // Decode both whole-argument and value quotes, even without path
            // flags: legacy Electron passes player-main.js positionally.
            let cwd = (process["ProcessId"].as_u64() == Some(u64::from(std::process::id())))
                .then(std::env::current_dir)
                .transpose()
                .ok()
                .flatten();
            let arguments = windows_resource_arguments(command).or_else(|| {
                cleanup_trace(&format!(
                    "Cannot parse resource arguments for {} [{}]",
                    process["Name"], process["ProcessId"]
                ));
                None
            })?;
            snapshot.arguments(&arguments, cwd.as_deref()).or_else(|| {
                cleanup_trace(&format!(
                    "Cannot resolve resource paths for {} [{}]",
                    process["Name"], process["ProcessId"]
                ));
                None
            })?;
        }
        Some(snapshot)
    }

    #[cfg(not(any(target_os = "linux", windows)))]
    fn snapshot() -> Option<Self> {
        None
    }
}

#[cfg(windows)]
fn cleanup_trace(message: &str) {
    if std::env::var("NEKOSTREAM_CLEANUP_TRACE").as_deref() == Ok("1") {
        // Never log full command lines: they may carry credentials.
        eprintln!("cleanup: {message}");
    }
}

#[cfg(any(windows, test))]
fn windows_resource_arguments(command: &str) -> Option<Vec<String>> {
    if [
        "--user-data-dir",
        "--profile-dir",
        "--cef-dir",
        "--player-dir",
        "--data-dir",
        "player-main.js",
    ]
    .iter()
    .any(|value| command.contains(value))
    {
        windows_arguments(command)
    } else {
        // Windows lets unrelated programs interpret opaque command lines using
        // their own grammar; only resource-bearing arguments need decoding.
        Some(Vec::new())
    }
}

#[cfg(target_os = "linux")]
fn systemd_pam_helper(process: &Path, arguments: &[String]) -> bool {
    if arguments.first().map(String::as_str) != Some("(sd-pam)")
        || arguments.iter().skip(1).any(|arg| !arg.is_empty())
        || fs::read_to_string(process.join("comm")).ok().as_deref() != Some("(sd-pam)\n")
    {
        return false;
    }
    let Some(parent) = fs::read_to_string(process.join("status"))
        .ok()
        .and_then(|status| {
            status
                .lines()
                .find_map(|line| line.strip_prefix("PPid:")?.trim().parse::<u32>().ok())
        })
    else {
        return false;
    };
    let Ok(command) = fs::read(format!("/proc/{parent}/cmdline")) else {
        return false;
    };
    let mut args = command.split(|b| *b == 0);
    matches!(
        args.next(),
        Some(b"/usr/lib/systemd/systemd" | b"/lib/systemd/systemd")
    ) && args.any(|arg| arg == b"--user")
}

#[cfg(any(windows, test))]
fn windows_arguments(command: &str) -> Option<Vec<String>> {
    let mut chars = command.chars().peekable();
    let mut arguments = Vec::new();
    while chars.peek().is_some() {
        while chars.peek().is_some_and(|c| c.is_whitespace()) {
            chars.next();
        }
        if chars.peek().is_none() {
            break;
        }
        let mut argument = String::new();
        let mut quoted = false;
        while let Some(c) = chars.next() {
            match c {
                c if c.is_whitespace() && !quoted => break,
                '"' => quoted = !quoted,
                '\\' => {
                    let mut slashes = 1;
                    while chars.peek() == Some(&'\\') {
                        chars.next();
                        slashes += 1;
                    }
                    if chars.peek() == Some(&'"') {
                        chars.next();
                        argument.extend(std::iter::repeat_n('\\', slashes / 2));
                        if slashes % 2 == 0 {
                            quoted = !quoted;
                        } else {
                            argument.push('"');
                        }
                    } else {
                        argument.extend(std::iter::repeat_n('\\', slashes));
                    }
                }
                c => argument.push(c),
            }
        }
        if quoted {
            return None;
        }
        arguments.push(argument);
    }
    Some(arguments)
}

fn overlaps(path: &Path, protected: &[PathBuf]) -> bool {
    fn intersects(path: &Path, other: &Path) -> bool {
        path.starts_with(other) || other.starts_with(path)
    }
    #[cfg(windows)]
    {
        let path = windows_path_key(path);
        protected
            .iter()
            .any(|p| intersects(&path, &windows_path_key(p)))
    }
    #[cfg(not(windows))]
    protected.iter().any(|p| intersects(path, p))
}

fn maintain(
    root: &Path,
    current: &Path,
    data_dir: &Path,
    protected: &[PathBuf],
    processes: &Processes,
) -> storage::MaintenanceReport {
    let Some(current_version) = release_version(current) else {
        return storage::MaintenanceReport::blocked(data_dir, storage::AUTO_CLEAN_LIMIT_BYTES);
    };
    let releases = root.join("releases");
    let Ok(entries) = fs::read_dir(&releases) else {
        return storage::MaintenanceReport::blocked(data_dir, storage::AUTO_CLEAN_LIMIT_BYTES);
    };
    let mut older: Vec<_> = entries
        .flatten()
        .filter_map(|e| {
            let path = e.path();
            let native = release_version(&path);
            let v = native.or_else(|| legacy::release_version(&path))?;
            (path != current && v <= current_version).then_some((v, path, native.is_some()))
        })
        .collect();
    older.sort();
    // Retain one complete prior bundle for recovery; never remove newer releases
    // when someone deliberately starts/downgrades to an older selected version.
    let previous = older
        .iter()
        .rposition(|(v, _, native)| *native && *v < current_version);
    if let Some(index) = previous {
        older.remove(index);
    }
    for (_, path, native) in older {
        if data_dir.starts_with(&path)
            || overlaps(&path, protected)
            || processes.uses(&path)
            || !(if native {
                bundle_inventory(&path)
            } else {
                legacy::bundle_inventory(&path)
            })
        {
            continue;
        }
        let Some(lease) = lock_file(&path.join(".nekostream-in-use")) else {
            continue;
        };
        if lease.try_lock().is_err() {
            continue;
        }
        // Recheck selection before destructive work, including changes made by
        // older installers which did not participate in the maintenance lock.
        if selected(root, &path) {
            continue;
        }
        remove_tree(&path, false);
    }
    clean_interrupted_installs(root, current_version, data_dir, protected, processes);
    downloads::clean(root, current_version, data_dir, protected, processes);
    storage::maintain_to_limit(
        data_dir,
        processes,
        protected,
        storage::AUTO_CLEAN_LIMIT_BYTES,
    )
}

fn interrupted_install(name: &str) -> Option<([u64; 3], u32)> {
    let name = name.strip_prefix('.')?;
    let (tag, pid) = name
        .split_once(".staging.")
        .or_else(|| name.split_once(".backup."))?;
    Some((
        version(tag.strip_prefix('v')?)?,
        pid.parse().ok().filter(|pid| *pid != 0)?,
    ))
}

fn clean_interrupted_installs(
    root: &Path,
    current_version: [u64; 3],
    data_dir: &Path,
    protected: &[PathBuf],
    processes: &Processes,
) {
    let Ok(entries) = fs::read_dir(root.join("releases")) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Some((tag, pid)) = entry.file_name().to_str().and_then(interrupted_install) else {
            continue;
        };
        // A failed installer may leave a complete staging/backup bundle. Its
        // exact layout, version and dead owner must agree before it is removed.
        // Partial or unrecognized directories have no reliable ownership proof.
        let native = native_bundle_version(&path);
        let actual = native.or_else(|| legacy::bundle_version(&path));
        if tag > current_version
            || processes.pids.contains(&pid)
            || actual != Some(tag)
            || data_dir.starts_with(&path)
            || overlaps(&path, protected)
            || processes.uses(&path)
            || !(if native.is_some() {
                bundle_inventory(&path)
            } else {
                legacy::bundle_inventory(&path)
            })
        {
            continue;
        }
        let Some(lease) = lock_file(&path.join(".nekostream-in-use")) else {
            continue;
        };
        if lease.try_lock().is_ok() && !selected(root, &path) {
            remove_tree(&path, false);
        }
    }
}

fn clean_obsolete_data(data_dir: &Path, protected: &[PathBuf], processes: &Processes) -> u32 {
    let mut failures = 0;
    if !plain_directory(data_dir) {
        return failures;
    }
    if let Ok(entries) = fs::read_dir(data_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name();
            let Some(pid) = profile_owner(&name.to_string_lossy()) else {
                continue;
            };
            if !processes.pids.contains(&pid)
                && !processes.uses(&path)
                && !overlaps(&path, protected)
                && plain_directory(&path)
                && (plain_directory(&path.join("Default"))
                    || regular_file(&path.join("Local State"))
                    || regular_file(&path.join("DevToolsActivePort")))
            {
                remove_tree(&path, true);
                if path.exists() {
                    failures += 1;
                }
            }
        }
    }
    clean_electron(data_dir, protected, processes);
    failures
}

fn profile_owner(name: &str) -> Option<u32> {
    let (pid, nonce) = name.strip_prefix("chromium-")?.split_once('-')?;
    let pid = pid.parse::<u32>().ok().filter(|p| *p != 0)?;
    (nonce.len() >= 16
        && nonce.bytes().all(|b| b.is_ascii_digit())
        && nonce.parse::<u128>().is_ok())
    .then_some(pid)
}

fn clean_electron(data_dir: &Path, protected: &[PathBuf], processes: &Processes) {
    let electron = data_dir.join("electron");
    if !plain_directory(&electron) {
        return;
    }
    let Ok(versions) = fs::read_dir(&electron) else {
        return;
    };
    for entry in versions.flatten() {
        let version_dir = entry.path();
        let name = entry.file_name();
        if version(&name.to_string_lossy()).is_none() || !plain_directory(&version_dir) {
            continue;
        }
        let Ok(platforms) = fs::read_dir(&version_dir) else {
            continue;
        };
        for entry in platforms.flatten() {
            let path = entry.path();
            let platform = entry.file_name();
            let platform = platform.to_string_lossy();
            let platform = if let Some((platform, pid)) = platform.split_once(".tmp-") {
                let Some(pid) = pid.parse::<u32>().ok().filter(|pid| *pid != 0) else {
                    continue;
                };
                if processes.pids.contains(&pid) {
                    continue;
                }
                platform
            } else {
                platform.as_ref()
            };
            let executable = match platform {
                "linux-x64" | "linux-arm64" | "linux-armv7l" => "electron",
                "win32-x64" | "win32-arm64" | "win32-ia32" => "electron.exe",
                _ => continue,
            };
            let marker = small_file(&path.join("version"));
            if plain_directory(&path)
                && marker
                    .is_some_and(|m| String::from_utf8_lossy(&m).trim() == name.to_string_lossy())
                && regular_file(&path.join(executable))
                && regular_file(&path.join("icudtl.dat"))
                && regular_file(&path.join("resources.pak"))
                && electron_inventory(&path)
                && !processes.uses(&path)
                && !overlaps(&path, protected)
            {
                remove_tree(&path, false);
            }
        }
        let _ = fs::remove_dir(&version_dir); // only remove empty containers
    }
    let _ = fs::remove_dir(electron);
}

// Older releases have no installed-file inventory. Recognize the narrow native
// archive layout and leave any bundle with extra files/directories intact. In
// particular this preserves user data placed in a bundle by an older launch.
fn only_entries(path: &Path, allowed: impl Fn(&str, &Path) -> bool) -> bool {
    let Ok(mut entries) = fs::read_dir(path) else {
        return false;
    };
    entries.all(|entry| {
        entry.is_ok_and(|entry| {
            entry
                .file_name()
                .to_str()
                .is_some_and(|name| allowed(name, &entry.path()))
        })
    })
}

fn locales_inventory(path: &Path) -> bool {
    plain_directory(path)
        && only_entries(path, |name, path| {
            name.strip_suffix(".pak").is_some_and(|locale| {
                !locale.is_empty()
                    && locale
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
            }) && regular_file(path)
        })
}

fn cef_inventory(path: &Path) -> bool {
    let pin: Value =
        serde_json::from_str(include_str!("../cef-bundle.json")).expect("embedded CEF pin");
    let mut files = HashSet::from(["CEF-BUILD-NOTICE.txt"]);
    for list in ["resourceFiles", "licenseFiles"] {
        files.extend(
            pin[list]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str),
        );
    }
    for target in ["linux-x64", "win32-x64"] {
        files.extend(
            pin["targets"][target]["binaryFiles"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str),
        );
    }
    only_entries(path, |name, path| {
        if name == "locales" {
            locales_inventory(path)
        } else {
            files.contains(name) && regular_file(path)
        }
    })
}

// Some older player archives included unpacked CEF extensions under
// player/extensions. Treat that ordinary file tree as runtime payload while
// rejecting symlinks and other special files.
fn extension_inventory(path: &Path) -> bool {
    plain_directory(path)
        && only_entries(path, |_, entry| {
            if plain_directory(entry) {
                extension_inventory(entry)
            } else {
                regular_file(entry)
            }
        })
}

fn bundle_inventory(path: &Path) -> bool {
    only_entries(path, |name, path| match name {
        "nekostream" | "nekostream.exe" | ".nekostream-in-use" => regular_file(path),
        "player" if plain_directory(path) => only_entries(path, |name, path| match name {
            "nekostream-player"
            | "nekostream-player.exe"
            | "nekostream-player.dll"
            | "nekostream-player.exe.manifest"
            | "player-bundle.json" => regular_file(path),
            "extensions" => extension_inventory(path),
            "cef" if plain_directory(path) => cef_inventory(path),
            // The Windows archive has CEF files directly beside the helper.
            _ if cfg!(windows) => {
                if name == "locales" {
                    locales_inventory(path)
                } else {
                    let pin: Value = serde_json::from_str(include_str!("../cef-bundle.json"))
                        .expect("embedded CEF pin");
                    (name == "CEF-BUILD-NOTICE.txt"
                        || ["resourceFiles", "licenseFiles"].iter().any(|key| {
                            pin[*key]
                                .as_array()
                                .is_some_and(|files| files.iter().any(|f| f == name))
                        })
                        || pin["targets"]["win32-x64"]["binaryFiles"]
                            .as_array()
                            .is_some_and(|files| files.iter().any(|f| f == name)))
                        && regular_file(path)
                }
            }
            _ => false,
        }),
        _ => false,
    })
}

fn electron_inventory(path: &Path) -> bool {
    only_entries(path, |name, path| match name {
        "locales" => locales_inventory(path),
        "resources" => {
            plain_directory(path)
                && only_entries(path, |name, path| {
                    name == "default_app.asar" && regular_file(path)
                })
        }
        "electron"
        | "electron.exe"
        | "version"
        | "LICENSE"
        | "LICENSES.chromium.html"
        | "chrome-sandbox"
        | "chrome_crashpad_handler"
        | "chrome_100_percent.pak"
        | "chrome_200_percent.pak"
        | "icudtl.dat"
        | "libffmpeg.so"
        | "libvk_swiftshader.so"
        | "libvulkan.so.1"
        | "resources.pak"
        | "snapshot_blob.bin"
        | "v8_context_snapshot.bin"
        | "vk_swiftshader_icd.json"
        | "d3dcompiler_47.dll"
        | "ffmpeg.dll"
        | "libEGL.dll"
        | "libGLESv2.dll"
        | "vk_swiftshader.dll"
        | "vulkan-1.dll" => regular_file(path),
        _ => false,
    })
}

fn remove_tree(path: &Path, chromium_profile: bool) {
    // Reject every symlink/junction, even inside a recognized bundle. This also
    // preserves custom linked assets and avoids traversing external data.
    fn ordinary_tree(path: &Path, chromium_profile: bool, depth: usize) -> bool {
        let Ok(metadata) = fs::symlink_metadata(path) else {
            return false;
        };
        if depth > 64 {
            return false;
        }
        if link(&metadata) {
            // Chromium creates these links to lock/cookie/socket paths outside
            // the profile. remove_dir_all unlinks them without following them.
            return chromium_profile
                && metadata.file_type().is_symlink()
                && matches!(
                    path.file_name().and_then(|s| s.to_str()),
                    Some("SingletonLock" | "SingletonCookie" | "SingletonSocket")
                );
        }
        if metadata.is_dir() {
            let Ok(mut entries) = fs::read_dir(path) else {
                return false;
            };
            return entries
                .all(|e| e.is_ok_and(|e| ordinary_tree(&e.path(), chromium_profile, depth + 1)));
        }
        metadata.is_file()
    }
    if ordinary_tree(path, chromium_profile, 0) {
        let _ = fs::remove_dir_all(path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_interactive_launch_keeps_savings_from_the_updaters_doctor_run() {
        let data = tempfile::tempdir().unwrap();
        let store = crate::storage::Storage::new(data.path().to_owned());
        let mut report = storage::MaintenanceReport::blocked(data.path(), 120);
        report.blocked = false;
        report.bytes_removed = 613;
        save_maintenance_report(data.path(), report);
        report.bytes_removed = 0;
        save_maintenance_report(data.path(), report);
        let latest = store.read_json("cleanup-report.json").unwrap();
        assert_eq!(latest["bytesRemoved"], 0);
        assert_eq!(latest["versionBytesRemoved"], 613);
    }

    #[test]
    fn local_release_directories_are_eligible_for_startup_maintenance() {
        assert_eq!(
            release_name("v2026.12.5-local-8c8b819ebe96"),
            Some([2026, 12, 5])
        );
        assert!(release_name("v2026.12.5-local-not-a-digest").is_none());
    }

    struct Fixture {
        temp: tempfile::TempDir,
        root: PathBuf,
        current: PathBuf,
        data: PathBuf,
    }
    impl Fixture {
        fn new() -> Self {
            let temp = tempfile::tempdir().unwrap();
            let root = temp.path().join("install");
            let current = bundle(&root, "v2026.12.1", "2026.12.1");
            let data = temp.path().join("user data");
            fs::create_dir_all(&data).unwrap();
            Self {
                temp,
                root,
                current,
                data,
            }
        }
        fn run(&self, protected: &[PathBuf], processes: &Processes) {
            maintain(&self.root, &self.current, &self.data, protected, processes);
        }
        fn profile(&self, pid: u32, nonce: u128) -> PathBuf {
            let path = self.data.join(format!("chromium-{pid}-{nonce}"));
            fs::create_dir_all(path.join("Default")).unwrap();
            fs::write(path.join("Local State"), "temporary profile").unwrap();
            path
        }
        fn electron(&self, tag: &str) -> PathBuf {
            let path = self.data.join("electron").join(tag).join("linux-x64");
            fs::create_dir_all(&path).unwrap();
            for name in ["electron", "icudtl.dat", "resources.pak"] {
                fs::write(path.join(name), "binary fixture").unwrap();
            }
            fs::write(path.join("version"), tag).unwrap();
            path
        }
    }
    fn bundle(root: &Path, name: &str, tag: &str) -> PathBuf {
        let path = root.join("releases").join(name);
        let player = path.join("player");
        let cef = if cfg!(windows) {
            player.clone()
        } else {
            player.join("cef")
        };
        fs::create_dir_all(cef.join("locales")).unwrap();
        for asset in [
            "icudtl.dat",
            "resources.pak",
            "chrome_100_percent.pak",
            "chrome_200_percent.pak",
            "locales/en-US.pak",
            if cfg!(windows) {
                "libcef.dll"
            } else {
                "libcef.so"
            },
        ] {
            fs::write(cef.join(asset), "runtime fixture").unwrap();
        }
        fs::write(
            path.join(if cfg!(windows) {
                "nekostream.exe"
            } else {
                "nekostream"
            }),
            "CLI fixture",
        )
        .unwrap();
        fs::write(
            player.join(if cfg!(windows) {
                "nekostream-player.exe"
            } else {
                "nekostream-player"
            }),
            "player fixture",
        )
        .unwrap();
        fs::write(
            player.join("player-bundle.json"),
            serde_json::json!({"schemaVersion":1,"cliVersion":tag,"cefVersion":"154.0.34"})
                .to_string(),
        )
        .unwrap();
        path
    }

    #[test]
    fn updater_only_sees_the_selected_complete_release() {
        let fixture = Fixture::new();
        let root = &fixture.root;
        bundle(root, "v2027.1.1", "2027.1.1");
        assert_eq!(selected_version(root), None);
        #[cfg(windows)]
        {
            fs::create_dir_all(root.join("bin")).unwrap();
            fs::write(root.join("bin/nekostream.cmd"), "rem Managed by the NekoStream installer\r\n\"%~dp0..\\releases\\v2026.12.1\\nekostream.exe\" %*\r\n").unwrap();
        }
        #[cfg(unix)]
        std::os::unix::fs::symlink("releases/v2026.12.1", root.join("current")).unwrap();
        assert_eq!(selected_version(root), Some([2026, 12, 1]));
        fs::remove_file(fixture.current.join("player/player-bundle.json")).unwrap();
        assert_eq!(selected_version(root), None);
    }
    #[test]
    fn migrates_old_bundles_and_duplicate_installs_but_retains_recovery_and_newer_versions() {
        let fixture = Fixture::new();
        let old = bundle(&fixture.root, "v2026.11.3", "2026.11.3");
        fs::create_dir_all(old.join("player/extensions/legacy/sample")).unwrap();
        fs::write(
            old.join("player/extensions/legacy/sample/manifest.json"),
            "{\"name\":\"legacy player extension\"}",
        )
        .unwrap();
        let recovery = bundle(&fixture.root, "v2026.11.10-012345abcdef-123", "2026.11.10");
        let duplicate = bundle(&fixture.root, "v2026.12.1-012345abcdef-456", "2026.12.1");
        let newer = bundle(&fixture.root, "v2027.1.1", "2027.1.1");
        let unknown = bundle(&fixture.root, "custom-important-release", "2026.11.1");
        let mismatched = bundle(&fixture.root, "v2026.11.1", "2026.10.1");
        let incomplete = bundle(&fixture.root, "v2026.11.2", "2026.11.2");
        fs::remove_file(incomplete.join(if cfg!(windows) {
            "player/libcef.dll"
        } else {
            "player/cef/libcef.so"
        }))
        .unwrap();
        fixture.run(&[], &Processes::default());
        assert!(!old.exists());
        assert!(!duplicate.exists());
        for keep in [
            &fixture.current,
            &recovery,
            &newer,
            &unknown,
            &mismatched,
            &incomplete,
        ] {
            assert!(keep.exists(), "must keep {}", keep.display());
        }
        fixture.run(&[], &Processes::default());
        assert!(recovery.exists());
    }

    #[test]
    fn interrupted_install_cleanup_requires_a_dead_owner_complete_layout_and_matching_version() {
        let fixture = Fixture::new();
        let stage = |version: &str, suffix: &str| {
            let original = bundle(&fixture.root, &format!("v{version}"), version);
            let path = original.with_file_name(format!(".v{version}.{suffix}"));
            fs::rename(original, &path).unwrap();
            path
        };
        let stale = stage("2026.11.1", "staging.100");
        let backup = stage("2026.11.2", "backup.101");
        let live = stage("2026.11.3", "staging.102");
        let leased = stage("2026.11.4", "backup.103");
        let custom = stage("2026.11.5", "backup.104");
        let mismatch = stage("2026.11.6", "staging.105");
        let mismatch_name = mismatch.with_file_name(".v2026.11.7.staging.105");
        fs::rename(mismatch, &mismatch_name).unwrap();
        let future = stage("2027.1.1", "staging.106");
        let lease = lock_file(&leased.join(".nekostream-in-use")).unwrap();
        lease.lock_shared().unwrap();
        fs::write(custom.join("important.txt"), "preserve personal file").unwrap();
        let unknown = fixture.root.join("releases/.tmp-unmarked");
        fs::create_dir(&unknown).unwrap();
        let processes = Processes {
            pids: HashSet::from([102]),
            ..Processes::default()
        };
        fixture.run(&[], &processes);
        assert!(!stale.exists());
        assert!(!backup.exists());
        for keep in [&live, &leased, &custom, &mismatch_name, &future, &unknown] {
            assert!(keep.exists(), "must keep {}", keep.display());
        }
        drop(lease);
        fixture.run(&[], &Processes::default());
        assert!(!live.exists());
        assert!(!leased.exists());
        assert_eq!(
            fs::read_to_string(custom.join("important.txt")).unwrap(),
            "preserve personal file"
        );
    }

    #[test]
    fn active_processes_overrides_user_data_and_shared_leases_protect_bundles() {
        let fixture = Fixture::new();
        let running = bundle(&fixture.root, "v2026.11.1", "2026.11.1");
        let custom = bundle(&fixture.root, "v2026.11.2", "2026.11.2");
        let leased = bundle(&fixture.root, "v2026.11.3", "2026.11.3");
        let data = bundle(&fixture.root, "v2026.11.4", "2026.11.4");
        bundle(&fixture.root, "v2026.11.5", "2026.11.5");
        let lease = lock_file(&leased.join(".nekostream-in-use")).unwrap();
        lease.lock_shared().unwrap();
        let processes = Processes {
            paths: vec![running.join("player/helper")],
            ..Processes::default()
        };
        assert!(
            processes.uses(&running),
            "running path: {:?}",
            processes.paths
        );
        let user_data = data.join("personal data");
        fs::create_dir_all(&user_data).unwrap();
        maintain(
            &fixture.root,
            &fixture.current,
            &user_data,
            &[custom.join("player")],
            &processes,
        );
        assert!(running.exists());
        assert!(custom.exists());
        assert!(leased.exists());
        assert!(data.exists());
    }

    #[test]
    fn unknown_user_files_inside_recognized_bundles_are_preserved() {
        let fixture = Fixture::new();
        let old = bundle(&fixture.root, "v2026.11.1", "2026.11.1");
        let player_data = bundle(&fixture.root, "v2026.11.2", "2026.11.2");
        bundle(&fixture.root, "v2026.11.3", "2026.11.3");
        fs::write(old.join("history.json"), "keep historical user data").unwrap();
        fs::create_dir_all(player_data.join("player/cef/154/default")).unwrap();
        fs::write(
            player_data.join("player/cef/154/default/Cookies"),
            "keep cookies",
        )
        .unwrap();
        let electron = fixture.electron("45.4.1");
        fs::write(electron.join("personal.txt"), "keep custom file").unwrap();
        fixture.run(&[], &Processes::default());
        assert_eq!(
            fs::read_to_string(old.join("history.json")).unwrap(),
            "keep historical user data"
        );
        assert_eq!(
            fs::read_to_string(player_data.join("player/cef/154/default/Cookies")).unwrap(),
            "keep cookies"
        );
        assert_eq!(
            fs::read_to_string(electron.join("personal.txt")).unwrap(),
            "keep custom file"
        );
    }

    #[test]
    fn only_dead_owned_cdp_profiles_are_disposable_and_user_profiles_are_untouched() {
        let fixture = Fixture::new();
        let stale = fixture.profile(100, 1796000000000000000);
        let live = fixture.profile(101, 1796000000000000001);
        let orphan_child = fixture.profile(102, 1796000000000000002);
        let override_profile = fixture.profile(103, 1796000000000000003);
        let unknown = fixture.data.join("chromium-104-1796000000000000004");
        fs::create_dir_all(&unknown).unwrap();
        for name in [
            "settings.json",
            "history.json",
            "auth-sessions.json",
            "domain-cache.json",
            "provider-personal.json",
        ] {
            fs::write(fixture.data.join(name), format!("preserve {name}")).unwrap();
        }
        let cef = fixture.data.join("player/cef/154/default");
        fs::create_dir_all(&cef).unwrap();
        fs::write(cef.join("Cookies"), "preserve cookies").unwrap();
        let processes = Processes {
            pids: HashSet::from([101]),
            paths: vec![orphan_child.clone()],
        };
        fixture.run(std::slice::from_ref(&override_profile), &processes);
        assert!(!stale.exists());
        for keep in [live, orphan_child, override_profile, unknown] {
            assert!(keep.exists(), "unexpectedly removed {}", keep.display());
        }
        assert_eq!(
            fs::read_to_string(cef.join("Cookies")).unwrap(),
            "preserve cookies"
        );
        assert_eq!(
            fs::read_to_string(fixture.data.join("auth-sessions.json")).unwrap(),
            "preserve auth-sessions.json"
        );
        assert!(profile_owner("chromium-4-important").is_none());
        assert!(profile_owner("chromium-0-1796000000000000000").is_none());
    }

    #[test]
    fn recognizes_legacy_electron_payloads_but_preserves_custom_or_active_runtimes() {
        let fixture = Fixture::new();
        let obsolete = fixture.electron("45.4.1");
        let running = fixture.electron("45.4.2");
        let custom = fixture.electron("45.4.3");
        let unknown = fixture.electron("45.4.4");
        fs::remove_file(unknown.join("version")).unwrap();
        let extracted = fixture.electron("45.4.5");
        let stale_extraction = extracted.with_file_name("linux-x64.tmp-999");
        fs::rename(&extracted, &stale_extraction).unwrap();
        let extracting = fixture.electron("45.4.6");
        let live_extraction = extracting.with_file_name("linux-x64.tmp-1000");
        fs::rename(&extracting, &live_extraction).unwrap();
        let sibling = obsolete.parent().unwrap().join("personal-notes.txt");
        fs::write(&sibling, "preserve unknown sibling").unwrap();
        let processes = Processes {
            paths: vec![running.join("electron")],
            pids: HashSet::from([1000]),
        };
        fixture.run(std::slice::from_ref(&custom), &processes);
        assert!(!obsolete.exists());
        assert!(!stale_extraction.exists());
        assert!(live_extraction.exists());
        assert!(sibling.exists());
        for keep in [running, custom, unknown] {
            assert!(keep.exists());
        }
    }

    #[cfg(unix)]
    #[test]
    fn symlinks_never_authorize_external_deletion_and_chromium_singleton_links_are_unlinked() {
        use std::os::unix::fs::symlink;
        let fixture = Fixture::new();
        let outside = fixture.temp.path().join("important external data");
        fs::create_dir_all(&outside).unwrap();
        fs::write(outside.join("keep"), "important").unwrap();
        let linked = fixture.data.join("chromium-1-1796000000000000000");
        symlink(&outside, &linked).unwrap();
        let profile = fixture.profile(2, 1796000000000000001);
        symlink(&outside, profile.join("unknown-link")).unwrap();
        let singleton = fixture.profile(3, 1796000000000000002);
        symlink(&outside, singleton.join("SingletonSocket")).unwrap();
        let linked_bundle = bundle(&fixture.root, "v2026.11.1", "2026.11.1");
        symlink(&outside, linked_bundle.join("custom-linked-data")).unwrap();
        bundle(&fixture.root, "v2026.11.2", "2026.11.2");
        fixture.run(&[], &Processes::default());
        assert!(linked.symlink_metadata().is_ok());
        assert!(profile.exists());
        assert!(linked_bundle.exists());
        assert!(!singleton.exists());
        assert_eq!(
            fs::read_to_string(outside.join("keep")).unwrap(),
            "important"
        );
    }

    #[test]
    fn process_paths_resolve_against_the_process_cwd_and_preserve_data_flags() {
        let fixture = Fixture::new();
        let mut processes = Processes::default();
        processes
            .arguments(
                &[
                    "chrome".into(),
                    "--user-data-dir=relative/profile".into(),
                    "--data-dir".into(),
                    "personal".into(),
                ],
                Some(fixture.temp.path()),
            )
            .unwrap();
        assert!(processes.uses(&fixture.temp.path().join("relative/profile")));
        assert!(processes.uses(&fixture.temp.path().join("personal")));
        assert!(!processes.uses(&fixture.temp.path().join("relative/other")));
        assert!(
            Processes::default()
                .arguments(&["--profile-dir=relative".into()], None)
                .is_none()
        );
    }

    #[test]
    fn windows_command_lines_decode_whole_argument_and_value_quotes_and_unicode() {
        let args = windows_arguments(r#""C:\Ứng dụng\chrome.exe" "--user-data-dir=C:\Dữ liệu\chromium-1-1796000000000000000" --profile-dir="C:\Dữ liệu\profile" --data-dir "C:\Data with spaces\\""#).unwrap();
        assert_eq!(
            args[1],
            "--user-data-dir=C:\\Dữ liệu\\chromium-1-1796000000000000000"
        );
        assert_eq!(args[2], "--profile-dir=C:\\Dữ liệu\\profile");
        assert_eq!(args[4], "C:\\Data with spaces\\");
        assert!(windows_arguments("chrome --user-data-dir=\"unterminated").is_none());
    }

    #[test]
    fn unrelated_windows_command_grammars_do_not_disable_resource_protection() {
        assert_eq!(
            windows_resource_arguments(r#"cmd /c echo "opaque command"#),
            Some(Vec::new())
        );
        let args = windows_resource_arguments(
            r#"C:\Electron\electron.exe "C:\Old release\player\player-main.js""#,
        )
        .unwrap();
        assert_eq!(args[1], r"C:\Old release\player\player-main.js");
        assert!(windows_resource_arguments("chrome --user-data-dir=\"unterminated").is_none());
    }
}
