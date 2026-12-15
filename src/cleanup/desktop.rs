//! Maintenance for portable and per-user Desktop installations.
use super::*;
use std::time::SystemTime;

pub fn maintain(data: &Path, player: Option<&Path>) -> (storage::MaintenanceReport, usize) {
    let limit = storage::AUTO_CLEAN_LIMIT_BYTES;
    let Some(processes) = Processes::snapshot() else {
        return (storage::MaintenanceReport::blocked(data, limit), 0);
    };
    let mut protected: Vec<_> = player.into_iter().map(absolute).collect();
    for key in [
        "NEKOSTREAM_PLAYER_PATH",
        "NEKOSTREAM_PLAYER_DIR",
        "NEKOSTREAM_CEF_DIR",
    ] {
        if let Some(path) = std::env::var_os(key) {
            protected.push(absolute(Path::new(&path)));
        }
    }
    let report = storage::maintain_to_limit(data, &processes, &protected, limit);
    if report.blocked {
        return (report, 0);
    }
    protected.push(absolute(data));
    let count = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|root| prune(root, &protected, &processes)))
        .unwrap_or_default();
    (report, count)
}

fn managed(dir: &Path) -> Option<SystemTime> {
    let name = dir.file_name()?.to_str()?;
    let suffix = name.strip_prefix(".desktop-backup-")?;
    let marker = dir.join(".desktop-backup");
    if suffix.is_empty()
        || !plain_directory(dir)
        || small_file(&marker)?.as_slice() != name.as_bytes()
        || !regular_file(&dir.join(if cfg!(windows) {
            "nekostream-desktop.exe"
        } else {
            "nekostream-desktop"
        }))
        || !regular_file(&dir.join("player/player-bundle.json"))
        || !only_entries(dir, |name, path| match name {
            "player" => {
                plain_directory(path)
                    && only_entries(path, |key, child| match key {
                        "cef" => plain_directory(child) && cef_inventory(child),
                        "locales" => locales_inventory(child),
                        "nekostream-player"
                        | "nekostream-player.exe"
                        | "nekostream-player.dll"
                        | "nekostream-player.exe.manifest"
                        | "player-bundle.json" => regular_file(child),
                        _ => cef_file(key, child),
                    })
            }
            "nekostream-desktop"
            | "nekostream-desktop.exe"
            | "LICENSE.txt"
            | "Nunito-OFL.txt"
            | "Phosphor-LICENSE.txt"
            | ".desktop-backup" => regular_file(path),
            _ => false,
        })
    {
        return None;
    }
    fs::metadata(marker).ok()?.modified().ok()
}

fn prune(root: &Path, protected: &[PathBuf], processes: &Processes) -> usize {
    let Ok(entries) = fs::read_dir(root) else {
        return 0;
    };
    let mut backups: Vec<_> = entries
        .flatten()
        .filter_map(|e| {
            let path = e.path();
            Some((managed(&path)?, path))
        })
        .collect();
    if backups.len() < 2 {
        return 0;
    }
    let Some(lock) = lock_file(&root.join(".desktop-update.lock")) else {
        return 0;
    };
    if lock.try_lock().is_err() {
        return 0;
    }
    backups.sort();
    backups.pop();
    let mut count = 0;
    for (_, dir) in backups {
        if !overlaps(&dir, protected) && !processes.uses(&dir) && managed(&dir).is_some() {
            remove_tree(&dir, false);
            count += usize::from(!dir.exists());
        }
    }
    count
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn retain_newest_and_never_delete_foreign_or_active_files() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let create = |id: &str| {
            let name = format!(".desktop-backup-{id}");
            let dir = root.join(&name);
            fs::create_dir_all(dir.join("player")).unwrap();
            fs::write(dir.join(".desktop-backup"), name).unwrap();
            fs::write(
                dir.join(if cfg!(windows) {
                    "nekostream-desktop.exe"
                } else {
                    "nekostream-desktop"
                }),
                "exe",
            )
            .unwrap();
            fs::write(dir.join("player/player-bundle.json"), "{}").unwrap();
            dir
        };
        let old = create("1");
        let protected = create("2");
        let active = create("3");
        let custom = create("4");
        fs::write(custom.join("player/notes"), "private").unwrap();
        let new = create("5");
        let processes = Processes {
            paths: vec![active.join("app")],
            ..Default::default()
        };
        assert_eq!(prune(root, std::slice::from_ref(&protected), &processes), 1);
        assert!(!old.exists());
        for dir in [protected, active, custom, new] {
            assert!(dir.exists());
        }
    }
}
