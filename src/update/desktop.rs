//! Portable desktop bundles have their own tag stream and installation layout.
use super::*;
use std::{fs, io, process::Command as Process};

const EXE: &str = if cfg!(windows) {
    "nekostream-desktop.exe"
} else {
    "nekostream-desktop"
};
const PARTS: [&str; 5] = [
    "LICENSE.txt",
    "Nunito-OFL.txt",
    "Phosphor-LICENSE.txt",
    "player",
    EXE,
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesktopRelease {
    pub tag: String,
    digest: String,
}
impl DesktopRelease {
    pub fn newer_than(&self, current: &str) -> bool {
        version(&self.tag["desktop-v".len()..]) > version(current)
    }
}

fn select(items: &Value, name: &str) -> Option<DesktopRelease> {
    items
        .as_array()?
        .iter()
        .filter_map(|item| {
            let tag = item["tag_name"].as_str()?;
            let number = tag.strip_prefix("desktop-v")?;
            if item["draft"] != false || number.starts_with('v') {
                return None;
            }
            let key = version(number)?;
            let assets = item["assets"].as_array()?;
            let asset = assets.iter().find(|a| a["name"] == name)?;
            let digest = asset["digest"].as_str()?.strip_prefix("sha256:")?;
            if digest.len() != 64
                || !digest.bytes().all(|b| b.is_ascii_hexdigit())
                || !assets.iter().any(|a| a["name"] == format!("{name}.sha256"))
            {
                return None;
            }
            Some((
                key,
                DesktopRelease {
                    tag: tag.into(),
                    digest: digest.into(),
                },
            ))
        })
        .max_by_key(|v| v.0)
        .map(|v| v.1)
}
fn asset() -> Result<String, String> {
    Ok(asset_name()?.replacen("nekostream-", "nekostream-desktop-", 1))
}

pub async fn latest() -> Result<DesktopRelease, String> {
    // GitHub's /latest endpoint excludes preview tags and normally returns the CLI.
    let path = format!("repos/{REPOSITORY}/releases?per_page=100");
    let public = async {
        client(10)
            .ok()?
            .get(format!("https://api.github.com/{path}"))
            .send()
            .await
            .ok()?
            .error_for_status()
            .ok()?
            .json::<Value>()
            .await
            .ok()
    }
    .await;
    let items = match public {
        Some(v) => v,
        None => serde_json::from_slice(&gh(&["api", &path], 15).await?)
            .map_err(|_| "GitHub trả dữ liệu không hợp lệ.")?,
    };
    select(&items, &asset()?).ok_or_else(|| "Chưa có bản Desktop tương thích.".into())
}

fn verify(path: &Path, checksum: &str, name: &str, digest: &str) -> Result<(), String> {
    let mut words = checksum.split_whitespace();
    if words.next() != Some(digest) || words.next() != Some(name) || words.next().is_some() {
        return Err("Tệp xác minh không khớp GitHub.".into());
    }
    let mut f = fs::File::open(path).map_err(|_| "Không đọc được gói.")?;
    let mut hash = Sha256::new();
    if io::copy(&mut f, &mut hash).map_err(|_| "Không đọc được gói.")? > MAX_ARCHIVE
        || hex::encode(hash.finalize()) != digest
    {
        return Err("SHA-256 của gói Desktop không khớp.".into());
    }
    Ok(())
}
async fn stage(release: &DesktopRelease, dir: &Path) -> Result<PathBuf, String> {
    let name = asset()?;
    let archive = dir.join(&name);
    let url = format!(
        "https://github.com/{REPOSITORY}/releases/download/{}/{}",
        release.tag, name
    );
    let sum = dir.join(format!("{name}.sha256"));
    download(&format!("{url}.sha256"), &sum, 4096, None, &mut None).await?;
    download(&url, &archive, MAX_ARCHIVE, None, &mut None).await?;
    let checksum = fs::read_to_string(sum).map_err(|_| "Thiếu mã SHA-256.")?;
    verify(&archive, &checksum, &name, &release.digest)?;
    let package = format!("nekostream-desktop-{}", target()?);
    unpack(&archive, dir, &package)?;
    let staged = dir.join(package);
    if !layout(&staged) {
        return Err("Gói Desktop thiếu thành phần.".into());
    }
    Ok(staged)
}
fn layout(root: &Path) -> bool {
    PARTS.iter().all(|name| {
        let path = root.join(name);
        !path.is_symlink()
            && if *name == "player" {
                path.join("player-bundle.json").is_file()
            } else {
                path.is_file()
            }
    })
}
// Keep the backup on disk even if the process is interrupted during activation.
fn activate(
    root: &Path,
    staged: &Path,
    launch: impl FnOnce() -> io::Result<()>,
) -> io::Result<PathBuf> {
    let backup = tempfile::Builder::new()
        .prefix(".desktop-backup-")
        .tempdir_in(root)?
        .keep();
    let mut moved = Vec::new();
    let result = (|| {
        for name in PARTS {
            let dest = root.join(name);
            let previous = backup.join(name);
            fs::rename(&dest, &previous)?;
            moved.push((dest.clone(), previous, staged.join(name)));
            fs::rename(staged.join(name), dest)?;
        }
        launch()
    })();
    if let Err(err) = result {
        for (dest, previous, new) in moved.into_iter().rev() {
            if dest.exists() {
                fs::rename(&dest, new)?;
            }
            fs::rename(previous, dest)?;
        }
        return Err(err);
    }
    // Only completed backups are eligible for later housekeeping.
    if let Some(name) = backup.file_name() {
        let _ = fs::write(backup.join(".desktop-backup"), name.as_encoded_bytes());
    }
    Ok(backup)
}
pub async fn install(expected: &DesktopRelease, current: &str) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|_| "Không tìm thấy ứng dụng.")?;
    let root = exe.parent().ok_or("Không tìm thấy thư mục ứng dụng.")?;
    if exe != root.join(EXE)
        || !layout(root)
        || root
            .join(if cfg!(windows) {
                "nekostream.exe"
            } else {
                "nekostream"
            })
            .exists()
    {
        return Err(
            "Chỉ cập nhật gói Desktop đã giải nén riêng, đầy đủ player và giấy phép.".into(),
        );
    }
    let lock = fs::File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(root.join(".desktop-update.lock"))
        .map_err(|_| "Không có quyền ghi thư mục.")?;
    lock.try_lock()
        .map_err(|_| "Đang cập nhật ở cửa sổ khác.")?;
    if !expected.newer_than(current) || latest().await? != *expected {
        return Err("Bản phát hành đã thay đổi. Hãy kiểm tra lại.".into());
    }
    let temp = tempfile::tempdir_in(root).map_err(|_| "Không tạo được thư mục tạm.")?;
    let staged = stage(expected, temp.path()).await?;
    let check = Command::new(staged.join(EXE))
        .arg("--verify-desktop-bundle")
        .arg(&expected.tag)
        .kill_on_drop(true)
        .status();
    if !matches!(tokio::time::timeout(Duration::from_secs(20),check).await,Ok(Ok(s)) if s.success())
    {
        return Err("Phiên bản hoặc player của gói mới không hợp lệ.".into());
    }
    activate(root, &staged, || Process::new(&exe).spawn().map(|_| ())).map_err(
        |_| "Không kích hoạt được bản mới. Kiểm tra thư mục .desktop-backup- trong gói.",
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn separate_channel_and_digest() {
        let tag = |t: &str| json!({"tag_name":t,"draft":false,"prerelease":true,"assets":[{"name":"a","digest":format!("sha256:{}","a".repeat(64))},{"name":"a.sha256"}]});
        let mut draft = tag("desktop-v1.0.0");
        draft["draft"] = json!(true);
        let r = select(
            &json!([
                tag("v2026.1.1"),
                tag("desktop-v0.9.0"),
                draft,
                tag("desktop-v0.10.0")
            ]),
            "a",
        )
        .unwrap();
        assert!(r.newer_than("0.9.0"));
        assert!(!r.newer_than("0.10.0"));
        let file = tempfile::NamedTempFile::new().unwrap();
        fs::write(file.path(), b"abc").unwrap();
        let digest = hex::encode(Sha256::digest(b"abc"));
        let sum = format!("{digest}  a");
        verify(file.path(), &sum, "a", &digest).unwrap();
        fs::write(file.path(), b"bad").unwrap();
        assert!(verify(file.path(), &sum, "a", &digest).is_err());
    }
    #[test]
    fn activation_rolls_back_partial_move_and_failed_restart() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let staged = root.join("new");
        fs::create_dir(&staged).unwrap();
        for name in PARTS {
            fs::write(root.join(name), "old").unwrap();
            fs::write(staged.join(name), "new").unwrap();
        }
        assert!(activate(root, &staged, || Err(io::Error::other("spawn"))).is_err());
        for name in PARTS {
            assert_eq!(fs::read(root.join(name)).unwrap(), b"old");
        }
        fs::remove_file(staged.join(EXE)).unwrap();
        assert!(activate(root, &staged, || Ok(())).is_err());
        for name in PARTS {
            assert_eq!(fs::read(root.join(name)).unwrap(), b"old");
        }
        fs::write(staged.join(EXE), "new").unwrap();
        let backup = activate(root, &staged, || Ok(())).unwrap();
        for name in PARTS {
            assert_eq!(fs::read(root.join(name)).unwrap(), b"new");
            assert_eq!(fs::read(backup.join(name)).unwrap(), b"old");
        }
    }
    #[tokio::test]
    #[ignore = "downloads the official Desktop bundle for this OS without installing"]
    async fn live_desktop_package() {
        let release = latest().await.unwrap();
        let temp = tempfile::tempdir().unwrap();
        let dir = stage(&release, temp.path()).await.unwrap();
        assert!(layout(&dir));
    }
}
