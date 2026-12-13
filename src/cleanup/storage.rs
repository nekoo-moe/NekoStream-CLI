//! Explicit, previewable cleanup of disposable data. Persistent site storage is
//! deliberately excluded: it may contain logins, offline data and preferences.
use super::{Processes, absolute, link, overlaps, plain_directory, profile_owner, remove_tree};
use std::{
    fs,
    path::{Path, PathBuf},
};

pub const AUTO_CLEAN_LIMIT_BYTES: u64 = 120_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MaintenanceReport {
    pub total_before_bytes: u64,
    pub bytes_removed: u64,
    pub total_after_bytes: u64,
    pub target_bytes: u64,
    pub failures: u32,
    pub blocked: bool,
}

impl MaintenanceReport {
    pub fn blocked(data: &Path, target_bytes: u64) -> Self {
        let total = usage_size(data, 0);
        Self {
            total_before_bytes: total,
            bytes_removed: 0,
            total_after_bytes: total,
            target_bytes,
            failures: 0,
            blocked: true,
        }
    }
}

/// Held by the native player until it exits, excluding explicit cache cleanup.
pub fn player_lease(data: &Path) -> Result<fs::File, String> {
    let file = super::lock_file(&data.join(".cache-cleanup.lock"))
        .ok_or("cleanup: không mở được khóa dữ liệu player")?;
    file.lock_shared().map_err(|e| format!("cleanup: {e}"))?;
    Ok(file)
}

fn usage_size(path: &Path, depth: usize) -> u64 {
    let Ok(metadata) = fs::symlink_metadata(path) else {
        return 0;
    };
    if depth > 64 || link(&metadata) {
        return 0;
    }
    if metadata.is_file() {
        return metadata.len();
    }
    fs::read_dir(path)
        .map(|entries| {
            entries
                .flatten()
                .map(|entry| usage_size(&entry.path(), depth + 1))
                .sum()
        })
        .unwrap_or(0)
}

#[derive(Debug)]
pub struct StorageReport {
    pub total_bytes: u64,
    pub reclaimable_bytes: u64,
    pub candidates: Vec<PathBuf>,
    pub blocked: bool,
}

// Do not follow links, junctions or unexpectedly deep directory trees.
fn tree_size(path: &Path, depth: usize) -> Option<u64> {
    let metadata = fs::symlink_metadata(path).ok()?;
    if depth > 64 || link(&metadata) {
        return None;
    }
    if metadata.is_file() {
        return Some(metadata.len());
    }
    if !metadata.is_dir() {
        return None;
    }
    fs::read_dir(path).ok()?.try_fold(0u64, |size, entry| {
        size.checked_add(tree_size(&entry.ok()?.path(), depth + 1)?)
    })
}

fn player_running(processes: &Processes, data: &Path) -> bool {
    processes.uses(&data.join("player"))
        || processes.paths.iter().any(|path| {
            path.file_name().is_some_and(|name| {
                matches!(
                    name.to_str(),
                    Some(
                        "nekostream-player" | "nekostream-player.exe" | "electron" | "electron.exe"
                    )
                )
            })
        })
}

pub fn inspect(data: &Path) -> StorageReport {
    inspect_with(data, Processes::snapshot().as_ref())
}

fn inspect_with(data: &Path, processes: Option<&Processes>) -> StorageReport {
    let data = absolute(data);
    let mut report = StorageReport {
        total_bytes: usage_size(&data, 0),
        reclaimable_bytes: 0,
        candidates: Vec::new(),
        blocked: processes.is_none_or(|p| player_running(p, &data)),
    };
    if report.blocked || !plain_directory(&data) {
        return report;
    }
    let processes = processes.expect("checked process snapshot");
    let mut consider = |path: PathBuf| {
        if plain_directory(&path)
            && !processes.uses(&path)
            && let Some(bytes) = tree_size(&path, 0)
        {
            report.reclaimable_bytes += bytes;
            report.candidates.push(path);
        }
    };
    if let Ok(entries) = fs::read_dir(&data) {
        for entry in entries.flatten() {
            let path = entry.path();
            if entry
                .file_name()
                .to_str()
                .and_then(profile_owner)
                .is_some_and(|pid| !processes.pids.contains(&pid))
                && (plain_directory(&path.join("Default")) || path.join("Local State").is_file())
            {
                consider(path);
            }
        }
    }
    let cef = data.join("player/cef");
    if plain_directory(&data.join("player"))
        && plain_directory(&cef)
        && let Ok(versions) = fs::read_dir(&cef)
    {
        for version in versions.flatten() {
            if !version
                .file_name()
                .to_str()
                .is_some_and(|name| !name.is_empty() && name.bytes().all(|b| b.is_ascii_digit()))
                || !plain_directory(&version.path())
            {
                continue;
            }
            // Only regenerable caches; never Cookies, Local Storage, IndexedDB,
            // WebStorage, Service Worker or the whole persistent profile.
            for profile in ["default", "Default", "player"] {
                let profile = version.path().join(profile);
                if !plain_directory(&profile) {
                    continue;
                }
                for cache in [
                    "Cache",
                    "Code Cache",
                    "GPUCache",
                    "DawnGraphiteCache",
                    "DawnWebGPUCache",
                ] {
                    consider(profile.join(cache));
                }
            }
            for cache in [
                "component_crx_cache",
                "extensions_crx_cache",
                "GPUPersistentCache",
            ] {
                consider(version.path().join(cache));
            }
        }
    }
    report
}

// Older CLI versions let Chromium download component installers. These are
// redundant copies, separate from the installed components and browser state.
// On Windows we can exclude any reader or writer while validating each file.
#[cfg(windows)]
fn trim_component_archives(data: &Path, protected: &[PathBuf]) {
    use sha2::{Digest, Sha256};
    use std::{io::Read, os::windows::fs::OpenOptionsExt, time::Duration};

    const FILE_SHARE_DELETE: u32 = 4;
    const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
    let Ok(entries) = fs::read_dir(data) else {
        return;
    };
    for entry in entries.flatten() {
        let profile = entry.path();
        let cache = profile.join("component_crx_cache");
        if entry.file_name().to_str().and_then(profile_owner).is_none()
            || overlaps(&profile, protected)
            || !plain_directory(&profile)
            || !super::regular_file(&profile.join("DevToolsActivePort"))
            || !plain_directory(&cache)
        {
            continue;
        }
        let Ok(archives) = fs::read_dir(cache) else {
            continue;
        };
        for archive in archives.flatten() {
            let name = archive.file_name();
            let Some(hash) = name
                .to_str()
                .filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
            else {
                continue;
            };
            let path = archive.path();
            let Ok(mut file) = fs::File::options()
                .read(true)
                .share_mode(FILE_SHARE_DELETE)
                .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
                .open(&path)
            else {
                continue;
            };
            let Ok(meta) = file.metadata() else { continue };
            if !meta.is_file()
                || link(&meta)
                || meta.len() > 64 * 1024 * 1024
                || !meta
                    .modified()
                    .ok()
                    .and_then(|t| t.elapsed().ok())
                    .is_some_and(|age| age >= Duration::from_secs(900))
            {
                continue;
            }
            let mut magic = [0u8; 4];
            if file.read_exact(&mut magic).is_err() || &magic != b"Cr24" {
                continue;
            }
            let mut digest = Sha256::new_with_prefix(magic);
            if std::io::copy(&mut file, &mut digest).is_ok()
                && hex::encode(digest.finalize()) == hash
            {
                let _ = fs::remove_file(&path);
            }
        }
    }
}

/// Always prune abandoned temporary browser profiles, then trim regenerable
/// player caches while the data directory exceeds the requested soft limit.
/// User state such as cookies, sessions, settings, history and site storage is
/// never a candidate, even when that means the directory stays above the limit.
pub(super) fn maintain_to_limit(
    data: &Path,
    processes: &Processes,
    protected: &[PathBuf],
    target_bytes: u64,
) -> MaintenanceReport {
    let protected: Vec<_> = protected.iter().map(|path| absolute(path)).collect();
    let before = usage_size(data, 0);
    let mut result = MaintenanceReport {
        total_before_bytes: before,
        bytes_removed: 0,
        total_after_bytes: before,
        target_bytes,
        failures: 0,
        blocked: false,
    };
    if !plain_directory(data) {
        result.blocked = true;
        return result;
    }
    let Some(lock) = super::lock_file(&data.join(".cache-cleanup.lock")) else {
        result.blocked = true;
        return result;
    };
    if lock.try_lock().is_err() {
        result.blocked = true;
        return result;
    }
    let data = absolute(data);
    if player_running(processes, &data) {
        // Legacy Electron runtimes have their own executable/path checks.
        super::clean_electron(&data, &protected, processes);
        result.blocked = true;
        result.total_after_bytes = usage_size(&data, 0);
        result.bytes_removed = before.saturating_sub(result.total_after_bytes);
        return result;
    }
    // Hold the same lock for both steps. Remove obsolete data before deciding
    // whether any current player cache needs to be evicted.
    result.failures = super::clean_obsolete_data(&data, &protected, processes);
    result.total_after_bytes = usage_size(&data, 0);
    #[cfg(windows)]
    if result.total_after_bytes > target_bytes {
        trim_component_archives(&data, &protected);
        result.total_after_bytes = usage_size(&data, 0);
    }
    result.bytes_removed = before.saturating_sub(result.total_after_bytes);
    if result.total_after_bytes <= target_bytes {
        return result;
    }
    let report = inspect_with(&data, Some(processes));
    let mut candidates: Vec<_> = report
        .candidates
        .into_iter()
        .filter(|path| path.starts_with(data.join("player/cef")))
        .filter(|path| !overlaps(path, &protected))
        .filter_map(|path| tree_size(&path, 0).map(|bytes| (bytes, path)))
        .collect();
    // Remove the largest safe candidates first to minimize filesystem churn.
    candidates.sort_by(|(left, _), (right, _)| right.cmp(left));
    for (bytes, path) in candidates {
        if result.total_after_bytes <= target_bytes {
            break;
        }
        remove_tree(&path, false);
        if !path.exists() {
            result.total_after_bytes = result.total_after_bytes.saturating_sub(bytes);
        } else {
            result.failures = result.failures.saturating_add(1);
        }
    }
    result.total_after_bytes = usage_size(&data, 0);
    result.bytes_removed = before.saturating_sub(result.total_after_bytes);
    result
}

/// Rebuild the plan immediately before deletion; never trust stale UI paths.
pub fn clean(data: &Path) -> Result<u64, String> {
    let lock = super::lock_file(&data.join(".cache-cleanup.lock"))
        .ok_or("cleanup: không mở được khóa dữ liệu")?;
    lock.try_lock()
        .map_err(|_| "cleanup: player hoặc thao tác dọn khác đang sử dụng dữ liệu".to_owned())?;
    let report = inspect(data);
    if report.blocked {
        return Err(
            "cleanup: hãy đóng player rồi thử lại; chưa xác minh được dữ liệu đang sử dụng".into(),
        );
    }
    let mut reclaimed = 0;
    let mut failed = false;
    for path in report.candidates {
        let bytes = tree_size(&path, 0).unwrap_or(0);
        remove_tree(&path, false);
        if !path.exists() {
            reclaimed += bytes;
        } else {
            failed = true;
        }
    }
    if failed {
        return Err(format!(
            "cleanup: đã dọn {:.1} MiB; một số mục chưa xóa được, hãy kiểm tra lại",
            reclaimed as f64 / 1048576.0
        ));
    }
    Ok(reclaimed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sized_file(path: &Path, bytes: u64) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::File::create(path).unwrap().set_len(bytes).unwrap();
    }

    #[test]
    fn player_lease_excludes_cleanup_lock() {
        let dir = tempfile::tempdir().unwrap();
        let lease = player_lease(dir.path()).unwrap();
        let cleanup = super::super::lock_file(&dir.path().join(".cache-cleanup.lock")).unwrap();
        assert!(cleanup.try_lock().is_err());
        drop(lease);
        assert!(cleanup.try_lock().is_ok());
    }
    #[cfg(windows)]
    #[test]
    fn over_budget_live_profile_can_only_lose_verified_idle_component_downloads() {
        use sha2::{Digest, Sha256};
        use std::time::{Duration, SystemTime};
        let dir = tempfile::tempdir().unwrap();
        let profile = dir.path().join("chromium-101-1796000000000000001");
        let cache = profile.join("component_crx_cache");
        fs::create_dir_all(&cache).unwrap();
        sized_file(&profile.join("DevToolsActivePort"), 8);
        sized_file(&profile.join("Default/Cookies"), 80);
        let create = |bytes: &[u8], old: bool| {
            let path = cache.join(hex::encode(Sha256::digest(bytes)));
            fs::write(&path, bytes).unwrap();
            if old {
                fs::File::options()
                    .write(true)
                    .open(&path)
                    .unwrap()
                    .set_modified(SystemTime::now() - Duration::from_secs(1800))
                    .unwrap();
            }
            path
        };
        let idle = create(b"Cr24idle", true);
        let recent = create(b"Cr24recent", false);
        let unrelated = create(b"data", true);
        let locked = create(b"Cr24busy", true);
        let handle = fs::File::open(&locked).unwrap();
        let processes = Processes {
            pids: [101].into_iter().collect(),
            ..Processes::default()
        };
        let run = |limit, protected: &[PathBuf]| {
            maintain_to_limit(dir.path(), &processes, protected, limit)
        };
        assert_eq!(run(1000, &[]).bytes_removed, 0);
        assert_eq!(run(1, std::slice::from_ref(&profile)).bytes_removed, 0);
        assert_eq!(run(1, &[]).bytes_removed, 8);
        assert!(!idle.exists());
        assert!(recent.exists() && unrelated.exists() && locked.exists());
        assert!(profile.join("Default/Cookies").exists());
        drop(handle);
        assert_eq!(run(1, &[]).bytes_removed, 8);
    }
    #[test]
    fn previews_then_removes_only_disposable_data() {
        let dir = tempfile::tempdir().unwrap();
        let cache = dir.path().join("player/cef/154/player/Cache");
        fs::create_dir_all(&cache).unwrap();
        fs::write(cache.join("video"), b"cached video").unwrap();
        for file in [
            "settings.json",
            "history.json",
            "auth-sessions.json",
            "player/cef/154/player/Cookies",
            "player/cef/154/player/Local Storage/login",
            "player/cef/154/player/WebStorage/offline",
        ] {
            let path = dir.path().join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, b"keep").unwrap();
        }
        let report = inspect_with(dir.path(), Some(&Processes::default()));
        assert_eq!(report.reclaimable_bytes, 12);
        assert_eq!(report.candidates, vec![absolute(&cache)]);
        assert!(cache.exists(), "preview must not delete");
        for path in report.candidates {
            remove_tree(&path, false);
        }
        assert!(!cache.exists());
        assert!(dir.path().join("auth-sessions.json").exists());
        assert!(
            dir.path()
                .join("player/cef/154/player/Local Storage/login")
                .exists()
        );
        assert!(
            dir.path()
                .join("player/cef/154/player/WebStorage/offline")
                .exists()
        );
    }
    #[test]
    fn active_players_and_failed_inspection_block_cleanup() {
        let dir = tempfile::tempdir().unwrap();
        let cache = dir.path().join("player/cef/154/player/Cache");
        fs::create_dir_all(cache).unwrap();
        let processes = Processes {
            paths: vec![PathBuf::from("/app/nekostream-player")],
            ..Processes::default()
        };
        for processes in [None, Some(&processes)] {
            let report = inspect_with(dir.path(), processes);
            assert!(report.blocked);
            assert!(report.candidates.is_empty());
        }
    }

    #[test]
    fn automatic_trim_prunes_dead_profiles_under_the_limit_and_preserves_live_user_state() {
        let dir = tempfile::tempdir().unwrap();
        let dead_a = dir.path().join("chromium-100-1796000000000000000");
        let dead_b = dir.path().join("chromium-101-1796000000000000001");
        let active = dir.path().join("chromium-102-1796000000000000002");
        for (profile, bytes) in [(&dead_a, 100), (&dead_b, 100), (&active, 60)] {
            sized_file(&profile.join("Default/Cache/chunks"), bytes);
        }
        for (name, value) in [
            ("settings.json", b"settings".as_slice()),
            ("history.json", b"history".as_slice()),
            ("auth-sessions.json", b"encrypted session".as_slice()),
            (
                "player/cef/154/default/Cookies",
                b"player cookie".as_slice(),
            ),
            (
                "player/cef/154/player/Local Storage/session",
                b"persistent site state".as_slice(),
            ),
        ] {
            let path = dir.path().join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, value).unwrap();
        }
        let processes = Processes {
            pids: [102].into_iter().collect(),
            ..Processes::default()
        };
        let report = maintain_to_limit(dir.path(), &processes, &[], 150);
        assert!(!report.blocked);
        assert_eq!(report.failures, 0);
        assert!(report.bytes_removed >= 200);
        assert!(report.total_after_bytes <= 150);
        assert!(!dead_a.exists());
        assert!(!dead_b.exists());
        assert!(active.exists(), "live Chromium profile must be preserved");
        for name in [
            "settings.json",
            "history.json",
            "auth-sessions.json",
            "player/cef/154/default/Cookies",
            "player/cef/154/player/Local Storage/session",
        ] {
            assert!(dir.path().join(name).exists(), "must preserve {name}");
        }
    }

    #[test]
    fn dead_chromium_profiles_are_pruned_even_when_usage_is_below_the_limit() {
        let dir = tempfile::tempdir().unwrap();
        let dead = dir.path().join("chromium-100-1796000000000000000");
        let active = dir.path().join("chromium-101-1796000000000000001");
        sized_file(&dead.join("Local State"), 40);
        sized_file(&active.join("Local State"), 30);
        fs::write(dir.path().join("settings.json"), b"settings").unwrap();

        let processes = Processes {
            pids: [101].into_iter().collect(),
            ..Processes::default()
        };
        let report = maintain_to_limit(dir.path(), &processes, &[], AUTO_CLEAN_LIMIT_BYTES);
        assert!(!report.blocked);
        assert!(report.total_before_bytes < AUTO_CLEAN_LIMIT_BYTES);
        assert_eq!(report.bytes_removed, 40);
        assert!(!dead.exists());
        assert!(
            active.exists(),
            "active profile owner PID must be preserved"
        );
        assert!(dir.path().join("settings.json").exists());
    }

    #[test]
    fn locked_cleanup_defers_stale_profiles_then_prunes_them_before_player_cache() {
        let dir = tempfile::tempdir().unwrap();
        let dead = dir.path().join("chromium-100-1796000000000000000");
        let cache = dir.path().join("player/cef/154/player/Cache/chunks");
        sized_file(&dead.join("DevToolsActivePort"), 35);
        sized_file(&cache, 110);
        let lease = player_lease(dir.path()).unwrap();
        let run = || maintain_to_limit(dir.path(), &Processes::default(), &[], 120);
        assert!(run().blocked);
        assert!(dead.exists());
        drop(lease);
        assert_eq!(run().bytes_removed, 35);
        assert!(!dead.exists());
        assert!(cache.exists());
    }

    #[test]
    fn automatic_trim_removes_only_allowlisted_cef_cache_and_honors_overrides() {
        let dir = tempfile::tempdir().unwrap();
        let cache = dir.path().join("player/cef/154/player/Cache");
        sized_file(&cache.join("chunks"), 140);
        fs::write(
            dir.path().join("player/cef/154/player/Cookies"),
            b"persistent cookie",
        )
        .unwrap();
        sized_file(&dir.path().join("Downloads/video.mkv"), 20);

        let report = maintain_to_limit(dir.path(), &Processes::default(), &[], 120);
        assert!(!report.blocked);
        assert_eq!(report.bytes_removed, 140);
        assert!(report.total_after_bytes <= 120);
        assert!(!cache.exists());
        assert!(dir.path().join("player/cef/154/player/Cookies").exists());
        assert!(dir.path().join("Downloads/video.mkv").exists());

        let protected = dir.path().join("player/cef/154/player");
        sized_file(&protected.join("Cache/chunks"), 140);
        let report = maintain_to_limit(
            dir.path(),
            &Processes::default(),
            std::slice::from_ref(&protected),
            120,
        );
        assert!(!report.blocked);
        assert_eq!(report.bytes_removed, 0, "{report:?}");
        assert!(report.total_after_bytes > 120);
        assert!(protected.join("Cache").exists());
    }
    #[cfg(unix)]
    #[test]
    fn linked_cache_never_authorizes_external_deletion() {
        let dir = tempfile::tempdir().unwrap();
        let external = tempfile::tempdir().unwrap();
        fs::write(external.path().join("important"), b"keep").unwrap();
        let profile = dir.path().join("player/cef/154/player");
        fs::create_dir_all(&profile).unwrap();
        std::os::unix::fs::symlink(external.path(), profile.join("Cache")).unwrap();
        assert!(
            inspect_with(dir.path(), Some(&Processes::default()))
                .candidates
                .is_empty()
        );
        assert!(external.path().join("important").exists());
    }
}
