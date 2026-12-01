//! Interrupted updater downloads have explicit ownership. Unmarked historical
//! tempfile directories are never inferred to be disposable from their names.
use super::{
    Processes, bundle_inventory, only_entries, overlaps, plain_directory, regular_file,
    remove_tree, small_file, version,
};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
};

const MARKER: &str = ".nekostream-update.json";
const PREFIX: &str = ".nekostream-update-";

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Owner {
    schema_version: u8,
    owner_pid: u32,
    cli_version: String,
    tag: String,
    target: String,
}

fn target() -> Option<&'static str> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("linux", "x86_64") => Some("linux-x64"),
        ("windows", "x86_64") => Some("win32-x64"),
        _ => None,
    }
}

pub(super) fn new_update_directory(
    releases: &Path,
    tag: &str,
) -> Result<tempfile::TempDir, String> {
    let target = target().ok_or("update: chưa có bản phát hành cho hệ điều hành/kiến trúc này")?;
    version(tag).ok_or("update: phiên bản tải xuống không hợp lệ")?;
    let owner = Owner {
        schema_version: 1,
        owner_pid: std::process::id(),
        cli_version: env!("CARGO_PKG_VERSION").into(),
        tag: tag.into(),
        target: target.into(),
    };
    let temporary = tempfile::Builder::new()
        .prefix(&format!("{PREFIX}{}-", owner.owner_pid))
        .tempdir_in(releases)
        .map_err(|e| format!("update: không tạo được thư mục tải xuống: {e}"))?;
    fs::write(
        temporary.path().join(MARKER),
        serde_json::to_vec(&owner).map_err(|e| format!("update: {e}"))?,
    )
    .map_err(|e| format!("update: không ghi được thông tin sở hữu thư mục tải xuống: {e}"))?;
    Ok(temporary)
}

fn directory_owner(name: &str) -> Option<u32> {
    let (pid, nonce) = name.strip_prefix(PREFIX)?.split_once('-')?;
    if nonce.len() < 6 || !nonce.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return None;
    }
    pid.parse().ok().filter(|pid| *pid != 0)
}

pub(super) fn clean(
    root: &Path,
    current_version: [u64; 3],
    data_dir: &Path,
    protected: &[PathBuf],
    processes: &Processes,
) {
    let Some(target) = target() else { return };
    let Ok(entries) = fs::read_dir(root.join("releases")) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(pid) = entry.file_name().to_str().and_then(directory_owner) else {
            continue;
        };
        if processes.pids.contains(&pid)
            || data_dir.starts_with(&path)
            || overlaps(&path, protected)
            || processes.uses(&path)
            || !plain_directory(&path)
        {
            continue;
        }
        let Some(owner) = small_file(&path.join(MARKER))
            .and_then(|bytes| serde_json::from_slice::<Owner>(&bytes).ok())
        else {
            continue;
        };
        // Do not interpret a staging format created by a newer CLI when the
        // user deliberately starts an older release.
        if owner.schema_version != 1
            || owner.owner_pid != pid
            || owner.target != target
            || version(&owner.tag).is_none()
            || version(&owner.cli_version).is_none_or(|v| v > current_version)
        {
            continue;
        }
        let package = format!("nekostream-{target}");
        let archive = format!("{package}.{}", if cfg!(windows) { "zip" } else { "tar.gz" });
        let checksum = format!("{archive}.sha256");
        if only_entries(&path, |name, path| {
            if name == "unpacked" {
                plain_directory(path)
                    && only_entries(path, |name, path| {
                        name == package && plain_directory(path) && bundle_inventory(path)
                    })
            } else {
                [MARKER, &archive, &checksum].contains(&name) && regular_file(path)
            }
        }) {
            remove_tree(&path, false);
        }
    }
}

#[cfg(all(test, target_arch = "x86_64", any(target_os = "linux", windows)))]
mod tests {
    use super::*;

    fn abandoned(root: &Path, pid: u32) -> PathBuf {
        let releases = root.join("releases");
        fs::create_dir_all(&releases).unwrap();
        let temporary = new_update_directory(&releases, "v2027.1.1").unwrap();
        let mut owner: Owner =
            serde_json::from_slice(&fs::read(temporary.path().join(MARKER)).unwrap()).unwrap();
        owner.owner_pid = pid;
        fs::write(
            temporary.path().join(MARKER),
            serde_json::to_vec(&owner).unwrap(),
        )
        .unwrap();
        let path = releases.join(format!("{PREFIX}{pid}-abcdef"));
        fs::rename(temporary.keep(), &path).unwrap();
        path
    }

    fn run(root: &Path, protected: &[PathBuf], processes: &Processes) {
        clean(
            root,
            version(env!("CARGO_PKG_VERSION")).unwrap(),
            &root.join("data"),
            protected,
            processes,
        );
    }

    #[test]
    fn drops_normal_temporary_downloads_and_marks_owned_paths() {
        let temp = tempfile::tempdir().unwrap();
        let path = {
            let stage = new_update_directory(temp.path(), "v2027.1.1").unwrap();
            let owner: Owner =
                serde_json::from_slice(&fs::read(stage.path().join(MARKER)).unwrap()).unwrap();
            assert_eq!(owner.owner_pid, std::process::id());
            assert_eq!(
                directory_owner(stage.path().file_name().unwrap().to_str().unwrap()),
                Some(std::process::id())
            );
            stage.path().to_owned()
        };
        assert!(!path.exists());
        assert!(new_update_directory(temp.path(), "../not-a-version").is_err());
    }

    #[test]
    fn removes_only_owned_dead_downloads_including_partial_extraction() {
        let temp = tempfile::tempdir().unwrap();
        let stage = abandoned(temp.path(), 4000);
        let package = format!("nekostream-{}", target().unwrap());
        let archive = format!("{package}.{}", if cfg!(windows) { "zip" } else { "tar.gz" });
        fs::write(stage.join(&archive), "partial download").unwrap();
        fs::write(stage.join(format!("{archive}.sha256")), "checksum").unwrap();
        let extracted = stage.join("unpacked").join(package);
        fs::create_dir_all(extracted.join("player")).unwrap();
        fs::write(
            extracted.join(if cfg!(windows) {
                "nekostream.exe"
            } else {
                "nekostream"
            }),
            "partial binary",
        )
        .unwrap();
        fs::write(
            extracted.join("player/player-bundle.json"),
            "partial manifest",
        )
        .unwrap();
        run(temp.path(), &[], &Processes::default());
        assert!(!stage.exists());
        run(temp.path(), &[], &Processes::default());
    }

    #[test]
    fn preserves_live_overridden_process_paths_and_user_files() {
        let temp = tempfile::tempdir().unwrap();
        let live = abandoned(temp.path(), 4000);
        let overridden = abandoned(temp.path(), 4001);
        let active = abandoned(temp.path(), 4002);
        let custom = abandoned(temp.path(), 4003);
        let custom_package = custom
            .join("unpacked")
            .join(format!("nekostream-{}", target().unwrap()));
        fs::create_dir_all(&custom_package).unwrap();
        fs::write(custom_package.join("history.json"), "important user data").unwrap();
        let processes = Processes {
            pids: std::collections::HashSet::from([4000]),
            paths: vec![active.join("archive")],
        };
        run(temp.path(), std::slice::from_ref(&overridden), &processes);
        for keep in [live, overridden, active, custom] {
            assert!(keep.exists());
        }
    }

    #[test]
    fn preserves_unmarked_malformed_or_newer_ownership() {
        let temp = tempfile::tempdir().unwrap();
        let unmarked = abandoned(temp.path(), 4000);
        fs::remove_file(unmarked.join(MARKER)).unwrap();
        let malformed = abandoned(temp.path(), 4001);
        fs::write(malformed.join(MARKER), "{invalid}").unwrap();
        let mismatch = abandoned(temp.path(), 4002);
        let mut marker: Owner =
            serde_json::from_slice(&fs::read(mismatch.join(MARKER)).unwrap()).unwrap();
        marker.owner_pid = 4003;
        fs::write(mismatch.join(MARKER), serde_json::to_vec(&marker).unwrap()).unwrap();
        let newer = abandoned(temp.path(), 4004);
        marker.owner_pid = 4004;
        marker.cli_version = "9999.1.1".into();
        fs::write(newer.join(MARKER), serde_json::to_vec(&marker).unwrap()).unwrap();
        let historical = temp.path().join("releases/.tmpabcdef");
        fs::create_dir(&historical).unwrap();
        run(temp.path(), &[], &Processes::default());
        for keep in [unmarked, malformed, mismatch, newer, historical] {
            assert!(keep.exists());
        }
    }

    #[cfg(unix)]
    #[test]
    fn preserves_linked_staging_data_and_external_targets() {
        let temp = tempfile::tempdir().unwrap();
        let stage = abandoned(temp.path(), 4000);
        let outside = temp.path().join("important.txt");
        fs::write(&outside, "important external data").unwrap();
        let package = stage
            .join("unpacked")
            .join(format!("nekostream-{}", target().unwrap()));
        fs::create_dir_all(&package).unwrap();
        std::os::unix::fs::symlink(&outside, package.join("nekostream")).unwrap();
        run(temp.path(), &[], &Processes::default());
        assert!(stage.exists());
        assert_eq!(
            fs::read_to_string(outside).unwrap(),
            "important external data"
        );
    }
}
