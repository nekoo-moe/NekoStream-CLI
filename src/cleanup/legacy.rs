//! Native CLI bundles published before the CEF player carried a README marker,
//! JavaScript player assets and three copied npm dependency trees. They did not
//! have player-bundle.json; never treat arbitrary node_modules as disposable.
use super::{only_entries, plain_directory, regular_file, release_name, small_file, version};
use serde_json::Value;
use std::{collections::HashSet, path::Path};

const PLAYER_FILES: &[&str] = &[
    "player-main.js",
    "player-context.cjs",
    "player-proxy.cjs",
    "player.html",
    "webview-preload.js",
    "isolate.js",
    "isolate.css",
];
const README_SUFFIX: &str = "\n\nRun ./nekostream help (Windows: nekostream.exe help).\nHDX/DU use iframe in the bundled player.\nInstall the external Electron runtime with: nekostream runtime install\nScraping browser: set NEKOSTREAM_CHROMIUM or install Chrome/Chromium.\nPlayer discovery: ./player next to executable; NEKOSTREAM_PLAYER_DIR overrides.\nNo Node CLI/npm runtime or local website is required.\nData remains in ~/.nekostream-cli/.\n";

pub(super) fn release_version(path: &Path) -> Option<[u64; 3]> {
    let tag = release_name(path.file_name()?.to_str()?)?;
    (bundle_version(path)? == tag).then_some(tag)
}

pub(super) fn bundle_version(path: &Path) -> Option<[u64; 3]> {
    if !plain_directory(path) || !plain_directory(&path.join("player")) {
        return None;
    }
    let readme = String::from_utf8(small_file(&path.join("README.txt"))?).ok()?;
    let tag = version(
        readme
            .strip_prefix("NekoStream CLI ")?
            .strip_suffix(README_SUFFIX)?,
    )?;
    // These are the only native CLI versions packaged with this layout. A
    // future/custom JavaScript player must not become a historical candidate.
    if !([2026, 11, 1]..=[2026, 11, 2]).contains(&tag) {
        return None;
    }
    if readme
        != format!(
            "NekoStream CLI {}.{}.{}{README_SUFFIX}",
            tag[0], tag[1], tag[2]
        )
    {
        return None;
    }
    let cli = if cfg!(windows) {
        "nekostream.exe"
    } else {
        "nekostream"
    };
    let player = path.join("player");
    (regular_file(&path.join(cli))
        && PLAYER_FILES.iter().all(|f| regular_file(&player.join(f)))
        && ["player-policy.cjs", "adblock-policy.cjs"]
            .iter()
            .all(|f| regular_file(&player.join("player-runtime").join(f)))
        && [
            ("artplayer", "5.4.0", "dist/artplayer.js"),
            ("hls.js", "1.7.4", "dist/hls.min.js"),
            ("eruda", "3.4.3", "eruda.js"),
        ]
        .iter()
        .all(|(name, version, entry)| {
            let dependency = player.join("node_modules").join(name);
            let manifest = small_file(&dependency.join("package.json"))
                .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok());
            plain_directory(&dependency)
                && regular_file(&dependency.join(entry))
                && manifest.is_some_and(|m| m["name"] == *name && m["version"] == *version)
        }))
    .then_some(tag)
}

pub(super) fn bundle_inventory(path: &Path) -> bool {
    only_entries(path, |name, path| match name {
        "nekostream" | "nekostream.exe" | "README.txt" | ".nekostream-in-use" => regular_file(path),
        "player" if plain_directory(path) => only_entries(path, |name, path| match name {
            "player-runtime" => {
                plain_directory(path)
                    && only_entries(path, |name, path| {
                        matches!(name, "player-policy.cjs" | "adblock-policy.cjs")
                            && regular_file(path)
                    })
            }
            "node_modules" => dependencies_inventory(path),
            _ => PLAYER_FILES.contains(&name) && regular_file(path),
        }),
        _ => false,
    })
}

fn dependencies_inventory(path: &Path) -> bool {
    let files: HashSet<_> = include_str!("legacy-dependency-files.txt")
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .collect();
    let mut directories = HashSet::new();
    for file in &files {
        let mut components = file.rmatch_indices('/');
        for (index, _) in &mut components {
            directories.insert(&file[..index]);
        }
    }
    fn visit(
        path: &Path,
        relative: &str,
        files: &HashSet<&str>,
        directories: &HashSet<&str>,
    ) -> bool {
        plain_directory(path)
            && only_entries(path, |name, path| {
                let name = if relative.is_empty() {
                    name.to_owned()
                } else {
                    format!("{relative}/{name}")
                };
                if directories.contains(name.as_str()) {
                    visit(path, &name, files, directories)
                } else {
                    files.contains(name.as_str()) && regular_file(path)
                }
            })
    }
    visit(path, "", &files, &directories)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, path::PathBuf};

    fn fixture(root: &Path, name: &str, version: &str) -> PathBuf {
        let release = root.join(name);
        let player = release.join("player");
        fs::create_dir_all(player.join("player-runtime")).unwrap();
        fs::write(
            release.join(if cfg!(windows) {
                "nekostream.exe"
            } else {
                "nekostream"
            }),
            "legacy CLI fixture",
        )
        .unwrap();
        fs::write(
            release.join("README.txt"),
            format!("NekoStream CLI {version}{README_SUFFIX}"),
        )
        .unwrap();
        for file in PLAYER_FILES {
            fs::write(player.join(file), "player fixture").unwrap();
        }
        for file in ["player-policy.cjs", "adblock-policy.cjs"] {
            fs::write(player.join("player-runtime").join(file), "policy fixture").unwrap();
        }
        for file in include_str!("legacy-dependency-files.txt")
            .lines()
            .filter(|line| !line.is_empty() && !line.starts_with('#'))
        {
            let path = player.join("node_modules").join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, "dependency fixture").unwrap();
        }
        for (name, version) in [
            ("artplayer", "5.4.0"),
            ("hls.js", "1.7.4"),
            ("eruda", "3.4.3"),
        ] {
            fs::write(
                player.join("node_modules").join(name).join("package.json"),
                serde_json::json!({"name":name,"version":version}).to_string(),
            )
            .unwrap();
        }
        release
    }

    #[test]
    fn recognizes_the_actual_pre_cef_package_inventory() {
        let temp = tempfile::tempdir().unwrap();
        for name in ["v2026.11.1", "v2026.11.2-012345abcdef-123"] {
            let version = if name.contains("11.1") {
                "2026.11.1"
            } else {
                "2026.11.2"
            };
            let release = fixture(temp.path(), name, version);
            assert!(release_version(&release).is_some());
            assert!(bundle_inventory(&release));
        }
    }

    #[test]
    fn identifies_complete_staging_and_backup_bundles_without_trusting_names() {
        let temp = tempfile::tempdir().unwrap();
        for name in [".v2026.11.1.staging.123", ".v2026.11.1.backup.456"] {
            let release = fixture(temp.path(), name, "2026.11.1");
            assert_eq!(bundle_version(&release), Some([2026, 11, 1]));
            assert!(release_version(&release).is_none());
            assert!(bundle_inventory(&release));
        }
        let malformed = fixture(temp.path(), ".v2026.11.2.backup.789", "2026.11.2");
        fs::write(
            malformed.join("README.txt"),
            format!("NekoStream CLI v2026.11.2{README_SUFFIX}"),
        )
        .unwrap();
        assert!(bundle_version(&malformed).is_none());
    }

    #[test]
    fn mismatched_unknown_modified_or_incomplete_metadata_is_preserved() {
        let temp = tempfile::tempdir().unwrap();
        let mismatch = fixture(temp.path(), "v2026.11.1", "2026.11.2");
        let custom = fixture(temp.path(), "custom-player", "2026.11.2");
        let future = fixture(temp.path(), "v2026.11.4", "2026.11.4");
        for path in [mismatch, custom, future] {
            assert!(release_version(&path).is_none());
        }
        let incomplete = fixture(temp.path(), "v2026.11.2", "2026.11.2");
        fs::remove_file(incomplete.join("player/player-proxy.cjs")).unwrap();
        assert!(release_version(&incomplete).is_none());
        let modified = fixture(temp.path(), "v2026.11.2-012345abcdef-123", "2026.11.2");
        fs::write(modified.join("README.txt"), "personal notes").unwrap();
        assert!(release_version(&modified).is_none());
    }

    #[test]
    fn custom_data_at_every_level_prevents_bundle_deletion() {
        let temp = tempfile::tempdir().unwrap();
        let release = fixture(temp.path(), "v2026.11.2", "2026.11.2");
        for relative in [
            "history.json",
            "player/important-notes.txt",
            "player/player-runtime/saved-session.json",
            "player/node_modules/eruda/personal.json",
            "player/node_modules/hls.js/src/user-data.json",
        ] {
            let path = release.join(relative);
            fs::write(&path, "important user data").unwrap();
            assert!(!bundle_inventory(&release), "must keep {relative}");
            fs::remove_file(path).unwrap();
        }
        assert!(bundle_inventory(&release));
    }

    #[test]
    fn maintenance_migrates_obsolete_electron_bundles_and_keeps_user_data() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("install");
        let releases = root.join("releases");
        let old = fixture(&releases, "v2026.11.1", "2026.11.1");
        let staging = fixture(&releases, ".v2026.11.1.staging.123", "2026.11.1");
        let backup = fixture(&releases, ".v2026.11.2.backup.456", "2026.11.2");
        let custom = fixture(&releases, "v2026.11.2", "2026.11.2");
        fs::write(custom.join("player/user-session.json"), "important session").unwrap();
        let current = releases.join("v2026.12.1");
        let player = current.join("player");
        let cef = if cfg!(windows) {
            player.clone()
        } else {
            player.join("cef")
        };
        fs::create_dir_all(cef.join("locales")).unwrap();
        fs::write(
            current.join(if cfg!(windows) {
                "nekostream.exe"
            } else {
                "nekostream"
            }),
            "native CLI fixture",
        )
        .unwrap();
        fs::write(
            player.join(if cfg!(windows) {
                "nekostream-player.exe"
            } else {
                "nekostream-player"
            }),
            "native player fixture",
        )
        .unwrap();
        fs::write(
            player.join("player-bundle.json"),
            r#"{"schemaVersion":1,"cliVersion":"2026.12.1"}"#,
        )
        .unwrap();
        for asset in [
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
            fs::write(cef.join(asset), "native runtime fixture").unwrap();
        }
        let data = temp.path().join("user data");
        fs::create_dir_all(&data).unwrap();
        fs::write(data.join("auth-sessions.json"), "important saved sessions").unwrap();
        super::super::maintain(
            &root,
            &current,
            &data,
            &[],
            &super::super::Processes::default(),
        );
        assert!(!old.exists());
        assert!(!staging.exists());
        assert!(!backup.exists());
        assert!(current.exists());
        assert_eq!(
            fs::read_to_string(custom.join("player/user-session.json")).unwrap(),
            "important session"
        );
        assert_eq!(
            fs::read_to_string(data.join("auth-sessions.json")).unwrap(),
            "important saved sessions"
        );
    }

    #[cfg(unix)]
    #[test]
    fn linked_dependency_assets_are_preserved() {
        let temp = tempfile::tempdir().unwrap();
        let release = fixture(temp.path(), "v2026.11.2", "2026.11.2");
        let asset = release.join("player/node_modules/eruda/eruda.js");
        fs::remove_file(&asset).unwrap();
        let outside = temp.path().join("important.js");
        fs::write(&outside, "important linked asset").unwrap();
        std::os::unix::fs::symlink(&outside, asset).unwrap();
        assert!(release_version(&release).is_none());
        assert!(!bundle_inventory(&release));
        assert_eq!(
            fs::read_to_string(outside).unwrap(),
            "important linked asset"
        );
    }
}
