//! Explicit, previewable cleanup of disposable data. Persistent site storage is
//! deliberately excluded: it may contain logins, offline data and preferences.
use super::{Processes, absolute, link, plain_directory, profile_owner, remove_tree};
use std::{
    fs,
    path::{Path, PathBuf},
};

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
    #[test]
    fn player_lease_excludes_cleanup_lock() {
        let dir = tempfile::tempdir().unwrap();
        let lease = player_lease(dir.path()).unwrap();
        let cleanup = super::super::lock_file(&dir.path().join(".cache-cleanup.lock")).unwrap();
        assert!(cleanup.try_lock().is_err());
        drop(lease);
        assert!(cleanup.try_lock().is_ok());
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
