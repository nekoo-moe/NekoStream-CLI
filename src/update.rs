//! Checksummed native updates, installed beside the running version.
pub mod desktop;
use crate::storage::{Storage, now_ms};
use crate::terminal::{self, UpdateProgress, UpdateStage};
use futures_util::StreamExt;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    io::{IsTerminal, Write},
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};
use tokio::process::Command;
use tokio::sync::watch;

const REPOSITORY: &str = "nekoo-moe/NekoStream-CLI";
const MAX_ARCHIVE: u64 = 512 * 1024 * 1024;
const MAX_EXTRACTED: u64 = 1536 * 1024 * 1024;
#[derive(Debug)]
struct Release {
    tag: String,
    url: String,
    name: Option<String>,
    published_at: Option<String>,
    notes: Option<String>,
    download_size: Option<u64>,
}
#[derive(Debug)]
pub struct Installed {
    pub version: String,
    pub binary: PathBuf,
    pub player: PathBuf,
    pub root: PathBuf,
    pub bin: PathBuf,
    previous: Option<Selection>,
}
#[derive(Debug)]
struct Selection {
    launcher: PathBuf,
    contents: Option<(Vec<u8>, std::fs::Permissions)>,
    #[cfg(unix)]
    current: Option<PathBuf>,
}
fn version(value: &str) -> Option<[u64; 3]> {
    let parts: Vec<_> = value.trim_start_matches('v').split('.').collect();
    if parts.len() != 3
        || parts
            .iter()
            .any(|p| p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit()))
    {
        return None;
    }
    Some([
        parts[0].parse().ok()?,
        parts[1].parse().ok()?,
        parts[2].parse().ok()?,
    ])
}
fn repository() -> String {
    std::env::var("NEKOSTREAM_REPOSITORY").unwrap_or_else(|_| REPOSITORY.into())
}
fn endpoint() -> String {
    std::env::var("NEKOSTREAM_UPDATE_API_URL").unwrap_or_else(|_| {
        format!(
            "https://api.github.com/repos/{}/releases/latest",
            repository()
        )
    })
}
fn validate_endpoint(value: &str) -> Result<(), String> {
    let url = url::Url::parse(value).map_err(|_| "update: địa chỉ release không hợp lệ")?;
    let local = matches!(url.host_str(), Some("127.0.0.1" | "localhost" | "[::1]"));
    if !url.username().is_empty()
        || url.password().is_some()
        || !(url.scheme() == "https" || (local && url.scheme() == "http"))
    {
        return Err("update: release cần HTTPS (HTTP chỉ dùng cho kiểm thử loopback)".into());
    }
    Ok(())
}
fn client(timeout: u64) -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .user_agent("nekostream-native-updater")
        .timeout(Duration::from_secs(timeout))
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            if attempt.previous().len() >= 8 || validate_endpoint(attempt.url().as_str()).is_err() {
                attempt.error("unsafe or excessive release redirect")
            } else {
                attempt.follow()
            }
        }))
        .build()
        .map_err(|_| "update: không tạo được HTTP client".into())
}
fn gh_allowed() -> bool {
    std::env::var_os("NEKOSTREAM_UPDATE_API_URL").is_none()
        && std::env::var_os("NEKOSTREAM_RELEASE_BASE_URL").is_none()
}
async fn gh(args: &[&str], timeout: u64) -> Result<Vec<u8>, String> {
    let mut command = Command::new("gh");
    #[cfg(windows)]
    command.creation_flags(0x08000000); // CREATE_NO_WINDOW
    command
        .args(args)
        .env("GH_HOST", "github.com")
        .stdin(Stdio::null())
        .kill_on_drop(true);
    let output = tokio::time::timeout(Duration::from_secs(timeout), command.output())
        .await
        .map_err(|_| "update: GitHub CLI quá thời gian")?
        .map_err(
            |_| "update: không truy cập được release; kiểm tra kết nối hoặc phiên GitHub CLI",
        )?;
    if !output.status.success() {
        return Err(
            "update: không truy cập được release; kiểm tra kết nối hoặc quyền truy cập GitHub CLI"
                .into(),
        );
    }
    Ok(output.stdout)
}
async fn latest() -> Result<Release, String> {
    let endpoint = endpoint();
    validate_endpoint(&endpoint)?;
    let public = async {
        let response = client(4)
            .ok()?
            .get(&endpoint)
            .send()
            .await
            .ok()?
            .error_for_status()
            .ok()?;
        if response
            .content_length()
            .is_some_and(|n| n > 2 * 1024 * 1024)
        {
            return None;
        }
        response.json::<Value>().await.ok()
    }
    .await;
    let value = match public {
        Some(value) => value,
        None if gh_allowed() => {
            let repo = format!("github.com/{}", repository());
            let bytes = gh(
                &[
                    "release",
                    "view",
                    "--repo",
                    &repo,
                    "--json",
                    "tagName,url,isDraft,isPrerelease,name,publishedAt,body,assets",
                ],
                8,
            )
            .await?;
            let value: Value = serde_json::from_slice(&bytes)
                .map_err(|_| "update: GitHub trả dữ liệu không hợp lệ")?;
            json!({"tag_name":value["tagName"],"html_url":value["url"],"draft":value["isDraft"],"prerelease":value["isPrerelease"],"name":value["name"],"published_at":value["publishedAt"],"body":value["body"],"assets":value["assets"]})
        }
        None => return Err("update: không tải được thông tin release".into()),
    };
    let tag = value["tag_name"]
        .as_str()
        .filter(|v| version(v).is_some())
        .ok_or("update: version release không hợp lệ")?;
    if value["draft"] == true || value["prerelease"] == true {
        return Err("update: bỏ qua release thử nghiệm".into());
    }
    Ok(Release {
        tag: tag.into(),
        url: value["html_url"].as_str().unwrap_or("").into(),
        name: value["name"].as_str().map(str::to_owned),
        published_at: value["published_at"].as_str().map(str::to_owned),
        notes: value["body"]
            .as_str()
            .map(|text| text.chars().take(12000).collect()),
        download_size: asset_name()
            .ok()
            .and_then(|name| {
                value["assets"]
                    .as_array()?
                    .iter()
                    .find(|asset| asset["name"] == name)?["size"]
                    .as_u64()
            })
            .filter(|size| *size > 0),
    })
}
fn report(release: &Release) -> Value {
    json!({"currentVersion":env!("CARGO_PKG_VERSION"),"latestVersion":release.tag,"url":release.url,"available":version(&release.tag)>version(env!("CARGO_PKG_VERSION")),"automaticInstall":true,"checkedAt":now_ms(),"source":endpoint(),"releaseName":release.name,"publishedAt":release.published_at,"notes":release.notes,"downloadSize":release.download_size,"assetName":asset_name().ok(),"target":target().ok()})
}
pub async fn check(store: &Storage, force: bool) -> Value {
    if !force
        && let Some(value) = store.read_json("rust-update-cache.json").filter(|v| {
            v["currentVersion"] == env!("CARGO_PKG_VERSION")
                && v["source"] == endpoint()
                && now_ms().saturating_sub(v["checkedAt"].as_u64().unwrap_or(0))
                    < 6 * 60 * 60 * 1000
        })
    {
        return value;
    }
    let result = match latest().await {
        Ok(release) => report(&release),
        Err(_) => {
            json!({"currentVersion":env!("CARGO_PKG_VERSION"),"latestVersion":null,"available":false,"automaticInstall":true,"checkedAt":now_ms(),"checkFailed":true})
        }
    };
    if result["checkFailed"] != true {
        let _ = store.write_json("rust-update-cache.json", &result);
    }
    result
}
fn target() -> Result<&'static str, String> {
    if !cfg!(target_arch = "x86_64") {
        return Err("update: chưa có bản phát hành cho kiến trúc này".into());
    }
    if cfg!(windows) {
        Ok("win32-x64")
    } else if cfg!(target_os = "linux") {
        Ok("linux-x64")
    } else {
        Err("update: chưa có bản phát hành cho hệ điều hành này".into())
    }
}
fn asset_name() -> Result<String, String> {
    Ok(format!(
        "nekostream-{}.{}",
        target()?,
        if cfg!(windows) { "zip" } else { "tar.gz" }
    ))
}
async fn download(
    url: &str,
    destination: &Path,
    limit: u64,
    progress: Option<&watch::Sender<UpdateProgress>>,
    acknowledgement: &mut Option<watch::Receiver<u64>>,
) -> Result<(), String> {
    validate_endpoint(url)?;
    let response = client(180)?
        .get(url)
        .send()
        .await
        .map_err(|_| "update: tải release thất bại")?
        .error_for_status()
        .map_err(|_| "update: không tải được release asset")?;
    if response.content_length().is_some_and(|n| n > limit) {
        return Err("update: release asset quá lớn".into());
    }
    if let Some(progress) = progress {
        let total = response
            .content_length()
            .or_else(|| progress.borrow().total);
        progress.send_modify(|state| state.transfer(total, "Kết nối HTTPS · gói CLI + player CEF"));
        wait_for_progress(progress, acknowledgement).await;
    }
    let mut file = std::fs::File::create(destination).map_err(|e| format!("update: {e}"))?;
    let mut stream = response.bytes_stream();
    let mut size = 0;
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|_| "update: download bị ngắt")?;
        size += chunk.len() as u64;
        if size > limit {
            return Err("update: release asset quá lớn".into());
        }
        file.write_all(&chunk).map_err(|e| format!("update: {e}"))?;
        if let Some(progress) = progress {
            progress.send_modify(|state| state.downloaded = size);
        }
    }
    file.sync_all().map_err(|e| format!("update: {e}"))
}
fn checked_path(name: &str, package: &str) -> bool {
    let name = name
        .strip_prefix("./")
        .unwrap_or(name)
        .trim_end_matches('/');
    !name.contains('\\')
        && !name.starts_with('/')
        && name.split('/').next() == Some(package)
        && name
            .split('/')
            .all(|p| !p.is_empty() && p != ".." && p != ".")
}
fn unpack_zip(archive: &Path, directory: &Path, package: &str) -> Result<(), String> {
    let file = std::fs::File::open(archive).map_err(|e| format!("update: {e}"))?;
    let mut zip = zip::ZipArchive::new(file).map_err(|_| "update: archive ZIP không hợp lệ")?;
    let mut total = 0u64;
    for index in 0..zip.len() {
        let mut entry = zip
            .by_index(index)
            .map_err(|_| "update: archive ZIP bị lỗi")?;
        total = total
            .checked_add(entry.size())
            .ok_or("update: archive quá lớn")?;
        let name = entry
            .name()
            .map_err(|_| "update: tên file ZIP không hợp lệ")?;
        if total > MAX_EXTRACTED
            || !checked_path(name.as_ref(), package)
            || entry.unix_mode().is_some_and(|m| m & 0o170000 == 0o120000)
        {
            return Err("update: archive chứa đường dẫn hoặc kiểu file không an toàn".into());
        }
        let path = directory.join(
            entry
                .enclosed_name()
                .ok_or("update: đường dẫn ZIP không hợp lệ")?,
        );
        if entry.is_dir() {
            std::fs::create_dir_all(path).map_err(|e| format!("update: {e}"))?;
        } else {
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).map_err(|e| format!("update: {e}"))?;
            }
            let mut out = std::fs::File::create(path).map_err(|e| format!("update: {e}"))?;
            std::io::copy(&mut entry, &mut out).map_err(|e| format!("update: {e}"))?;
        }
    }
    Ok(())
}
fn unpack(archive: &Path, directory: &Path, package: &str) -> Result<(), String> {
    if cfg!(windows) {
        unpack_zip(archive, directory, package)?;
    } else {
        let list = std::process::Command::new("tar")
            .args(["-tzf"])
            .arg(archive)
            .output()
            .map_err(|_| "update: cần tar để giải nén release")?;
        let verbose = std::process::Command::new("tar")
            .arg("-tvzf")
            .arg(archive)
            .arg("--numeric-owner")
            .output()
            .map_err(|_| "update: không đọc được archive")?;
        if !list.status.success()
            || !verbose.status.success()
            || !String::from_utf8_lossy(&list.stdout)
                .lines()
                .all(|p| checked_path(p, package))
            || !String::from_utf8_lossy(&verbose.stdout)
                .lines()
                .all(|p| p.starts_with('-') || p.starts_with('d'))
        {
            return Err("update: archive chứa đường dẫn hoặc kiểu file không an toàn".into());
        }
        let expanded_size = String::from_utf8_lossy(&verbose.stdout)
            .lines()
            .try_fold(0u64, |total, line| {
                total.checked_add(line.split_whitespace().nth(2)?.parse::<u64>().ok()?)
            });
        if expanded_size.is_none_or(|size| size > MAX_EXTRACTED) {
            return Err("update: archive giải nén quá lớn".into());
        }
        let status = std::process::Command::new("tar")
            .arg("-xzf")
            .arg(archive)
            .arg("--no-same-owner")
            .arg("--no-same-permissions")
            .arg("-C")
            .arg(directory)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map_err(|_| "update: giải nén thất bại")?;
        if !status.success() {
            return Err("update: giải nén thất bại".into());
        }
    }
    Ok(())
}
fn package_valid(directory: &Path, release: &str) -> bool {
    let executable = if cfg!(windows) {
        "nekostream.exe"
    } else {
        "nekostream"
    };
    let helper = if cfg!(windows) {
        "nekostream-player.exe"
    } else {
        "nekostream-player"
    };
    let player = directory.join("player");
    let cef = if cfg!(windows) {
        player.clone()
    } else {
        player.join("cef")
    };
    let library = if cfg!(windows) {
        "libcef.dll"
    } else {
        "libcef.so"
    };
    let manifest = std::fs::read(player.join("player-bundle.json"))
        .ok()
        .filter(|bytes| bytes.len() <= 16 * 1024)
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok());
    let valid_manifest = manifest.is_some_and(|value| {
        value["schemaVersion"] == 1
            && value["cliVersion"]
                .as_str()
                .is_some_and(|v| version(v) == version(release))
            && value["cefVersion"].as_str().is_some_and(|v| !v.is_empty())
    });
    directory.join(executable).is_file()
        && player.join(helper).is_file()
        && (!cfg!(windows)
            || ["nekostream-player.dll", "nekostream-player.exe.manifest"]
                .iter()
                .all(|asset| player.join(asset).is_file()))
        && valid_manifest
        && [
            library,
            "icudtl.dat",
            "resources.pak",
            "chrome_100_percent.pak",
            "chrome_200_percent.pak",
            "locales/en-US.pak",
        ]
        .iter()
        .all(|path| cef.join(path).is_file())
}

fn absolute(path: PathBuf) -> Result<PathBuf, String> {
    std::path::absolute(path).map_err(|e| format!("update: {e}"))
}
fn configured_paths() -> Result<(PathBuf, PathBuf), String> {
    let existing = std::env::current_exe().ok().and_then(|p| {
        let release = p.parent()?;
        (release.parent()?.file_name()? == "releases")
            .then(|| release.parent()?.parent().map(Path::to_owned))
            .flatten()
    });
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
        .map(PathBuf::from)
        .ok_or("update: không tìm được thư mục người dùng")?;
    let root = std::env::var_os("NEKOSTREAM_INSTALL_DIR")
        .map(PathBuf::from)
        .or(existing)
        .unwrap_or_else(|| {
            if cfg!(windows) {
                std::env::var_os("LOCALAPPDATA")
                    .map(PathBuf::from)
                    .unwrap_or_else(|| home.join("AppData/Local"))
                    .join("Programs/NekoStream")
            } else {
                std::env::var_os("XDG_DATA_HOME")
                    .map(PathBuf::from)
                    .unwrap_or_else(|| home.join(".local/share"))
                    .join("nekostream")
            }
        });
    let bin = std::env::var_os("NEKOSTREAM_BIN_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            if cfg!(windows) {
                root.join("bin")
            } else {
                home.join(".local/bin")
            }
        });
    Ok((absolute(root)?, absolute(bin)?))
}

/// Unlike the CLI itself, desktop must compare releases against the managed
/// installation. Reading the manifest avoids invoking a command from PATH.
#[derive(Debug)]
pub struct CliRelease {
    pub installed: Option<String>,
    pub latest: String,
    pub download_size: Option<u64>,
    pub available: bool,
    pub destination: PathBuf,
}

fn cli_release(root: PathBuf, release: &Release) -> CliRelease {
    let current = crate::cleanup::selected_version(&root);
    CliRelease {
        installed: current.map(|[a, b, c]| format!("v{a}.{b}.{c}")),
        latest: release.tag.clone(),
        download_size: release.download_size,
        available: version(&release.tag) > current,
        destination: root,
    }
}

pub async fn check_cli() -> Result<CliRelease, String> {
    target()?;
    let (root, _) = configured_paths()?;
    Ok(cli_release(root, &latest().await?))
}

/// Install precisely the release the desktop user approved. Run the same
/// post-install health check and rollback as a non-interactive CLI update.
pub async fn update_cli(store: &Storage, expected: &str, provider: &str) -> Result<bool, String> {
    let (progress, _) = watch::channel(UpdateProgress::default());
    let Some(installed) = apply_inner(store, &progress, &mut None, Some(expected)).await? else {
        return Ok(false);
    };
    restart_with_mode(&installed, store, provider, false)?;
    Ok(true)
}

fn install_paths() -> Result<(PathBuf, PathBuf), String> {
    let (root, bin) = configured_paths()?;
    if cfg!(windows) {
        // Relative launcher paths preserve Unicode without embedding user
        // directory names in a batch file's code page.
        std::fs::create_dir_all(root.join("bin")).map_err(|e| format!("update: {e}"))?;
        let actual = std::fs::canonicalize(&bin)
            .map_err(|_| "update: Windows cần launcher trong thư mục install/bin")?;
        let expected =
            std::fs::canonicalize(root.join("bin")).map_err(|e| format!("update: {e}"))?;
        if actual != expected {
            return Err("update: Windows cần launcher trong thư mục install/bin".into());
        }
    }
    Ok((root, bin))
}
fn shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}
fn selection(installed: &Installed) -> Result<Selection, String> {
    let launcher = installed.bin.join(if cfg!(windows) {
        "nekostream.cmd"
    } else {
        "nekostream"
    });
    let contents = match std::fs::read(&launcher) {
        Ok(bytes) => Some((
            bytes,
            std::fs::metadata(&launcher)
                .map_err(|e| format!("update: {e}"))?
                .permissions(),
        )),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => return Err(format!("update: không đọc được launcher hiện tại: {error}")),
    };
    #[cfg(unix)]
    let current = match std::fs::symlink_metadata(installed.root.join("current")) {
        Ok(metadata) if metadata.file_type().is_symlink() => Some(
            std::fs::read_link(installed.root.join("current"))
                .map_err(|e| format!("update: {e}"))?,
        ),
        Ok(_) => return Err("update: current phải là symlink do installer quản lý".into()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => return Err(format!("update: {error}")),
    };
    Ok(Selection {
        launcher,
        contents,
        #[cfg(unix)]
        current,
    })
}
fn remove_if_present(path: &Path) -> Result<(), String> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(format!("update rollback: {error}")),
    }
}
fn restore(installed: &Installed) -> Result<(), String> {
    let _maintenance = crate::cleanup::lock_installation(&installed.root)?;
    restore_locked(installed)
}
fn restore_locked(installed: &Installed) -> Result<(), String> {
    let previous = installed
        .previous
        .as_ref()
        .ok_or("update rollback: thiếu trạng thái cài đặt trước")?;
    #[cfg(unix)]
    {
        let current = installed.root.join("current");
        if let Some(target) = &previous.current {
            let temporary = installed
                .root
                .join(format!(".rollback-current.{}", std::process::id()));
            remove_if_present(&temporary)?;
            std::os::unix::fs::symlink(target, &temporary)
                .map_err(|e| format!("update rollback: {e}"))?;
            std::fs::rename(temporary, current).map_err(|e| format!("update rollback: {e}"))?;
        } else {
            remove_if_present(&current)?;
        }
    }
    if let Some((bytes, permissions)) = &previous.contents {
        let mut temporary = tempfile::NamedTempFile::new_in(&installed.bin)
            .map_err(|e| format!("update rollback: {e}"))?;
        temporary
            .write_all(bytes)
            .map_err(|e| format!("update rollback: {e}"))?;
        temporary
            .as_file()
            .set_permissions(permissions.clone())
            .map_err(|e| format!("update rollback: {e}"))?;
        temporary
            .as_file()
            .sync_all()
            .map_err(|e| format!("update rollback: {e}"))?;
        temporary
            .persist(&previous.launcher)
            .map_err(|e| format!("update rollback: {}", e.error))?;
    } else {
        remove_if_present(&previous.launcher)?;
    }
    Ok(())
}
fn rolled_back(installed: &Installed, error: String) -> String {
    rollback_message(error, restore(installed))
}
fn rollback_message(error: String, restored: Result<(), String>) -> String {
    match restored {
        Ok(()) => format!("{error}; đã khôi phục global command trước cập nhật"),
        Err(rollback) => format!("{error}; không khôi phục hoàn toàn được: {rollback}"),
    }
}
fn select(installed: &mut Installed) -> Result<(), String> {
    select_with(installed, |temporary, launcher| {
        temporary
            .persist(launcher)
            .map(|_| ())
            .map_err(|e| format!("update: không thay được global command: {}", e.error))
    })
}
fn select_with(
    installed: &mut Installed,
    finish: impl FnOnce(tempfile::NamedTempFile, &Path) -> Result<(), String>,
) -> Result<(), String> {
    let _maintenance = crate::cleanup::lock_installation(&installed.root)?;
    // A second updater could have selected a newer CLI during the download.
    if crate::cleanup::selected_version(&installed.root) > version(&installed.version) {
        return Err("update: đã có bản CLI mới hơn, hãy kiểm tra lại".into());
    }
    let previous = selection(installed)?;
    if previous.contents.as_ref().is_some_and(|(bytes, _)| {
        !String::from_utf8_lossy(bytes).contains("Managed by the NekoStream installer")
    }) {
        return Err("update: global command hiện tại không thuộc installer NekoStream".into());
    }
    installed.previous = Some(previous);
    activate(installed, finish).map_err(|error| rollback_message(error, restore_locked(installed)))
}
fn activate(
    installed: &Installed,
    finish: impl FnOnce(tempfile::NamedTempFile, &Path) -> Result<(), String>,
) -> Result<(), String> {
    std::fs::create_dir_all(&installed.bin).map_err(|e| format!("update: {e}"))?;
    let launcher = installed.bin.join(if cfg!(windows) {
        "nekostream.cmd"
    } else {
        "nekostream"
    });
    if launcher.exists()
        && !std::fs::read_to_string(&launcher)
            .is_ok_and(|text| text.contains("Managed by the NekoStream installer"))
    {
        return Err("update: global command hiện tại không thuộc installer NekoStream".into());
    }
    let relative = installed
        .binary
        .parent()
        .and_then(Path::file_name)
        .and_then(|s| s.to_str())
        .ok_or("update: đường dẫn cài đặt không hợp lệ")?;
    let text = if cfg!(windows) {
        // Parse the exit with the invocation before an update replaces this running batch file.
        // CALL expands the exit code after the child returns, with delayed expansion still off.
        format!(
            "@echo off\r\nsetlocal DisableDelayedExpansion\r\nrem Managed by the NekoStream installer.\r\nset \"ERRORLEVEL=\"\r\nset \"NEKOSTREAM_INSTALL_DIR=%~dp0..\"\r\nset \"NEKOSTREAM_BIN_DIR=%~dp0\"\r\nif not defined NEKOSTREAM_PLAYER_DIR set \"NEKOSTREAM_PLAYER_DIR=%~dp0..\\releases\\{relative}\\player\"\r\n(\r\n  \"%~dp0..\\releases\\{relative}\\nekostream.exe\" %*\r\n  call exit /b %%errorlevel%%\r\n)\r\n"
        )
    } else {
        format!(
            "#!/bin/sh\n# Managed by the NekoStream installer.\napp_root={}\nexport NEKOSTREAM_INSTALL_DIR=\"$app_root\"\nexport NEKOSTREAM_BIN_DIR={}\nexport NEKOSTREAM_PLAYER_DIR=\"${{NEKOSTREAM_PLAYER_DIR:-$app_root/current/player}}\"\nexec \"$app_root/current/nekostream\" \"$@\"\n",
            shell_quote(&installed.root.to_string_lossy()),
            shell_quote(&installed.bin.to_string_lossy())
        )
    };
    let mut temporary =
        tempfile::NamedTempFile::new_in(&installed.bin).map_err(|e| format!("update: {e}"))?;
    temporary
        .write_all(text.as_bytes())
        .map_err(|e| format!("update: {e}"))?;
    temporary
        .as_file()
        .sync_all()
        .map_err(|e| format!("update: {e}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        temporary
            .as_file()
            .set_permissions(std::fs::Permissions::from_mode(0o755))
            .map_err(|e| format!("update: {e}"))?;
        let new_link = installed
            .root
            .join(format!(".current.{}", std::process::id()));
        let _ = std::fs::remove_file(&new_link);
        std::os::unix::fs::symlink(Path::new("releases").join(relative), &new_link)
            .map_err(|e| format!("update: {e}"))?;
        std::fs::rename(new_link, installed.root.join("current"))
            .map_err(|e| format!("update: {e}"))?;
    }
    finish(temporary, &launcher)
}
pub async fn apply(store: &Storage, show_progress: bool) -> Result<Option<Installed>, String> {
    let (progress, receiver) = watch::channel(UpdateProgress::default());
    let visible = show_progress
        && std::io::stdout().is_terminal()
        && std::io::stderr().is_terminal()
        && !std::env::var("TERM").is_ok_and(|term| term == "dumb")
        && !std::env::var("CI").is_ok_and(|value| value == "true" || value == "1");
    let (rendered, acknowledgement) = watch::channel(0);
    let renderer =
        visible.then(|| tokio::spawn(terminal::render_update_progress(receiver, rendered)));
    let mut acknowledgement = visible.then_some(acknowledgement);
    let result = apply_inner(store, &progress, &mut acknowledgement, None).await;
    match &result {
        Ok(Some(_)) => {
            update_stage(
                &progress,
                &mut acknowledgement,
                UpdateStage::Ready,
                "Đã xác minh và cài bản mới · chuẩn bị khởi động lại CLI",
            )
            .await;
        }
        Ok(None) => {
            update_stage(
                &progress,
                &mut acknowledgement,
                UpdateStage::Current,
                "Không cần tải hoặc thay đổi cài đặt",
            )
            .await;
        }
        Err(error) => {
            update_stage(&progress, &mut acknowledgement, UpdateStage::Failed, error).await;
        }
    }
    drop(progress);
    if let Some(renderer) = renderer {
        let _ = renderer.await;
    }
    result
}
// A watch channel intentionally coalesces frequent byte counts. Stage changes
// need a paint acknowledgement so even fast verification/install steps appear,
// without sleeping or slowing non-interactive/JSON updates.
async fn update_stage(
    progress: &watch::Sender<UpdateProgress>,
    acknowledgement: &mut Option<watch::Receiver<u64>>,
    stage: UpdateStage,
    detail: &str,
) {
    progress.send_modify(|state| state.stage(stage, detail));
    wait_for_progress(progress, acknowledgement).await;
}
async fn wait_for_progress(
    progress: &watch::Sender<UpdateProgress>,
    acknowledgement: &mut Option<watch::Receiver<u64>>,
) {
    let revision = progress.borrow().revision;
    if let Some(acknowledgement) = acknowledgement {
        // A closed renderer (e.g. a failed terminal write) must not block install.
        let _ = acknowledgement
            .wait_for(|painted| *painted >= revision)
            .await;
    }
}
async fn apply_inner(
    store: &Storage,
    progress: &watch::Sender<UpdateProgress>,
    acknowledgement: &mut Option<watch::Receiver<u64>>,
    expected_cli: Option<&str>,
) -> Result<Option<Installed>, String> {
    let release = latest().await?;
    progress.send_modify(|state| state.release = report(&release));
    if let Some(tag) = expected_cli {
        if tag != release.tag {
            return Err("update: phiên bản đã thay đổi, hãy kiểm tra lại".into());
        }
        if !cli_release(configured_paths()?.0, &release).available {
            return Ok(None);
        }
    } else if version(&release.tag) <= version(env!("CARGO_PKG_VERSION")) {
        return Ok(None);
    }
    let target = target()?;
    let (root, bin) = install_paths()?;
    let releases = root.join("releases");
    std::fs::create_dir_all(&releases).map_err(|e| format!("update: {e}"))?;
    let temporary = crate::cleanup::new_update_directory(&releases, &release.tag)?;
    let asset = asset_name()?;
    let archive = temporary.path().join(&asset);
    let sums = temporary.path().join(format!("{asset}.sha256"));
    let base = std::env::var("NEKOSTREAM_RELEASE_BASE_URL")
        .unwrap_or_else(|_| format!("https://github.com/{}/releases", repository()));
    let base = format!("{}/download/{}", base.trim_end_matches('/'), release.tag);
    let direct = async {
        update_stage(
            progress,
            acknowledgement,
            UpdateStage::Checksum,
            "Đang tải mã kiểm tra của gói phát hành",
        )
        .await;
        download(
            &format!("{base}/{asset}.sha256"),
            &sums,
            65536,
            None,
            acknowledgement,
        )
        .await?;
        progress.send_modify(|state| {
            state.transfer(release.download_size, "Đang kết nối máy chủ tải xuống…")
        });
        wait_for_progress(progress, acknowledgement).await;
        download(
            &format!("{base}/{asset}"),
            &archive,
            MAX_ARCHIVE,
            Some(progress),
            acknowledgement,
        )
        .await
    }
    .await;
    if direct.is_err() && gh_allowed() {
        let _ = std::fs::remove_file(&archive);
        let _ = std::fs::remove_file(&sums);
        let repo = format!("github.com/{}", repository());
        let directory = temporary
            .path()
            .to_str()
            .ok_or("update: đường dẫn cài đặt không phải Unicode")?;
        progress.send_modify(|state| {
            state.transfer(
                release.download_size,
                "HTTPS chưa tải được · đang thử lại bằng GitHub CLI",
            )
        });
        wait_for_progress(progress, acknowledgement).await;
        let checksum_asset = format!("{asset}.sha256");
        let args = [
            "release",
            "download",
            &release.tag,
            "--repo",
            &repo,
            "--pattern",
            &asset,
            "--pattern",
            &checksum_asset,
            "--dir",
            directory,
        ];
        let fallback = gh(&args, 180);
        tokio::pin!(fallback);
        let mut ticker = tokio::time::interval(Duration::from_millis(200));
        loop {
            tokio::select! {
                result = &mut fallback => { result?; break; },
                _ = ticker.tick() => {
                    let size = std::fs::metadata(&archive).map(|file| file.len()).unwrap_or(0);
                    progress.send_modify(|state| state.downloaded = size);
                }
            }
        }
    } else {
        direct?;
    }
    let archive_size = std::fs::metadata(&archive)
        .map_err(|e| format!("update: {e}"))?
        .len();
    if archive_size > MAX_ARCHIVE {
        return Err("update: archive quá lớn".into());
    }
    progress.send_modify(|state| state.downloaded = archive_size);
    update_stage(
        progress,
        acknowledgement,
        UpdateStage::Downloading,
        "Đã tải xong gói cập nhật",
    )
    .await;
    update_stage(
        progress,
        acknowledgement,
        UpdateStage::Verifying,
        "Đối chiếu toàn bộ gói với SHA-256 của bản phát hành",
    )
    .await;
    let checksum = std::fs::read_to_string(&sums).map_err(|e| format!("update: {e}"))?;
    let expected = checksum
        .split_whitespace()
        .next()
        .filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or("update: SHA-256 không hợp lệ")?;
    let hash_archive = archive.clone();
    let hash = tokio::task::spawn_blocking(move || -> Result<String, String> {
        use std::io::Read;
        let mut file = std::fs::File::open(hash_archive).map_err(|e| format!("update: {e}"))?;
        let mut hash = Sha256::new();
        let mut buffer = [0; 65536];
        loop {
            let n = file.read(&mut buffer).map_err(|e| format!("update: {e}"))?;
            if n == 0 {
                break;
            }
            hash.update(&buffer[..n]);
        }
        Ok(hex::encode(hash.finalize()))
    })
    .await
    .map_err(|_| "update: không xác minh được gói cập nhật")??;
    if !hash.eq_ignore_ascii_case(expected) {
        return Err("update: SHA-256 không khớp; giữ nguyên phiên bản hiện tại".into());
    }
    let unpacked = temporary.path().join("unpacked");
    std::fs::create_dir(&unpacked).map_err(|e| format!("update: {e}"))?;
    let package = format!("nekostream-{target}");
    update_stage(
        progress,
        acknowledgement,
        UpdateStage::Extracting,
        "SHA-256 hợp lệ · đang giải nén CLI và player CEF",
    )
    .await;
    let archive_path = archive.clone();
    let unpacked_path = unpacked.clone();
    let package_name = package.clone();
    tokio::task::spawn_blocking(move || unpack(&archive_path, &unpacked_path, &package_name))
        .await
        .map_err(|_| "update: không giải nén được gói cập nhật")??;
    let package = unpacked.join(package);
    update_stage(
        progress,
        acknowledgement,
        UpdateStage::Validating,
        "Kiểm tra tài nguyên CEF và chạy thử version binary mới",
    )
    .await;
    if !package_valid(&package, &release.tag) {
        return Err(
            "update: archive thiếu Rust player hoặc CEF bundle; giữ nguyên phiên bản hiện tại"
                .into(),
        );
    }
    let executable = package.join(if cfg!(windows) {
        "nekostream.exe"
    } else {
        "nekostream"
    });
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&executable, std::fs::Permissions::from_mode(0o755))
            .map_err(|e| format!("update: {e}"))?;
    }
    let mut probe = Command::new(&executable);
    #[cfg(windows)]
    probe.creation_flags(0x08000000); // CREATE_NO_WINDOW
    let probe = tokio::time::timeout(
        Duration::from_secs(10),
        probe
            .arg("--version")
            .stdin(Stdio::null())
            .kill_on_drop(true)
            .output(),
    )
    .await
    .map_err(|_| "update: binary mới không phản hồi")?
    .map_err(|_| "update: không chạy được binary mới")?;
    let wanted = format!("nekostream v{}", release.tag.trim_start_matches('v'));
    if !probe.status.success() || String::from_utf8_lossy(&probe.stdout).trim() != wanted {
        return Err("update: version binary không khớp release".into());
    }
    let destination = releases.join(format!(
        "{}-{}-{}",
        release.tag,
        &hash[..12],
        std::process::id()
    ));
    if destination.exists() {
        return Err("update: thư mục phiên bản mới đã tồn tại; hãy thử lại".into());
    }
    update_stage(
        progress,
        acknowledgement,
        UpdateStage::Installing,
        "Đang chuyển launcher sang bản mới · có khôi phục khi thất bại",
    )
    .await;
    std::fs::rename(package, &destination).map_err(|e| format!("update: {e}"))?;
    let mut installed = Installed {
        version: release.tag,
        binary: destination.join(if cfg!(windows) {
            "nekostream.exe"
        } else {
            "nekostream"
        }),
        player: destination.join("player"),
        root,
        bin,
        previous: None,
    };
    select(&mut installed)?;
    // The new interactive launch should explain the cleanup pass at most five
    // times. Failure to persist a notice must not undo a successful install.
    let _ = store.mark_update_version(installed.version.trim_start_matches('v'));
    let _ = store.write_json(
        "rust-update-cache.json",
        &json!({"currentVersion":installed.version.trim_start_matches('v'),"checkedAt":now_ms()}),
    );
    Ok(Some(installed))
}
pub fn restart(installed: &Installed, store: &Storage, provider: &str) -> Result<(), String> {
    let interactive = std::io::stdin().is_terminal() && std::io::stdout().is_terminal();
    restart_with_mode(installed, store, provider, interactive)
}
fn restart_with_mode(
    installed: &Installed,
    store: &Storage,
    provider: &str,
    interactive: bool,
) -> Result<(), String> {
    let mut command = std::process::Command::new(&installed.binary);
    command
        .env("NEKOSTREAM_PLAYER_DIR", &installed.player)
        .env("NEKOSTREAM_INSTALL_DIR", &installed.root)
        .env("NEKOSTREAM_BIN_DIR", &installed.bin)
        .args(["--provider", provider, "--data-dir"])
        .arg(absolute(store.data_dir().to_owned()).map_err(|error| rolled_back(installed, error))?);
    if !interactive {
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(&mut command, 0x08000000);
        command
            .arg("doctor")
            .arg("--json")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
    }
    #[cfg(unix)]
    if interactive {
        use std::os::unix::process::CommandExt;
        return Err(rolled_back(
            installed,
            format!("update: khởi động lại thất bại: {}", command.exec()),
        ));
    }
    let status = command
        .status()
        .map_err(|e| rolled_back(installed, format!("update: không khởi động lại được: {e}")))?;
    if status.success() {
        Ok(())
    } else {
        Err(rolled_back(
            installed,
            "update: phiên bản mới thoát với lỗi".into(),
        ))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn terminal_write_failure_cannot_block_the_update_stage() {
        let (progress, _state) = watch::channel(UpdateProgress::default());
        let (rendered, acknowledgement) = watch::channel(0);
        drop(rendered);
        tokio::time::timeout(
            Duration::from_secs(1),
            update_stage(
                &progress,
                &mut Some(acknowledgement),
                UpdateStage::Installing,
                "fixture",
            ),
        )
        .await
        .expect("an unavailable terminal must not stall installation");
        assert_eq!(progress.borrow().stage, UpdateStage::Installing);
    }

    #[cfg(windows)]
    #[test]
    fn launcher_preserves_exit_code_when_replaced_during_update() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("installed (test)");
        let mut installed = Installed {
            version: "v1.0.10".into(),
            binary: root.join("releases/v1.0.10/nekostream.exe"),
            player: root.join("releases/v1.0.10/player"),
            bin: root.join("bin"),
            root,
            previous: None,
        };
        std::fs::create_dir_all(&installed.player).unwrap();
        let cmd = std::env::var_os("ComSpec").unwrap();
        std::fs::copy(&cmd, &installed.binary).unwrap();
        // The fixture replaces its caller with a launcher two bytes shorter.
        // Reading the next command at the previous offset would skip 'ex' in 'exit'.
        std::fs::write(
            installed.root.join("swap.cmd"),
            "@move /y bin\\next.cmd bin\\nekostream.cmd >nul\r\n@exit /b %1\r\n",
        )
        .unwrap();
        let launcher = installed.bin.join("nekostream.cmd");
        for code in [0, 37] {
            select(&mut installed).unwrap();
            let original = std::fs::read_to_string(&launcher).unwrap();
            let next = original.replace("v1.0.10", "v1.1.0");
            std::fs::write(installed.bin.join("next.cmd"), &next).unwrap();
            let output = std::process::Command::new(&cmd)
                .current_dir(&installed.root)
                .env("ERRORLEVEL", "99")
                .args(["/d", "/c", "bin\\nekostream.cmd", "/d", "/c", "swap.cmd"])
                .arg(code.to_string())
                .output()
                .unwrap();
            assert_eq!(std::fs::read_to_string(&launcher).unwrap(), next);
            assert_eq!(output.status.code(), Some(code), "{output:?}");
            assert!(output.stderr.is_empty(), "{output:?}");
        }
    }
    #[test]
    fn selection_and_spawn_failures_restore_the_previous_managed_install() {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path().join("installed");
        let bin = root.join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::create_dir_all(root.join("releases/old")).unwrap();
        let launcher = bin.join(if cfg!(windows) {
            "nekostream.cmd"
        } else {
            "nekostream"
        });
        let old = "# Managed by the NekoStream installer.\nprevious launcher bytes\n";
        std::fs::write(&launcher, old).unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink("releases/old", root.join("current")).unwrap();
        let mut installed = Installed {
            version: "v9999.1.0".into(),
            binary: root.join("releases/new").join(if cfg!(windows) {
                "nekostream.exe"
            } else {
                "nekostream"
            }),
            player: root.join("releases/new/player"),
            root,
            bin,
            previous: None,
        };
        #[cfg(unix)]
        let current = installed.root.join("current");
        let error = select_with(&mut installed, |_, _| {
            // This is the actual activation point immediately after switching
            // current and before committing the prepared launcher.
            #[cfg(unix)]
            assert_eq!(
                std::fs::read_link(&current).unwrap(),
                Path::new("releases/new")
            );
            Err("fixture: launcher commit failed".into())
        })
        .unwrap_err();
        assert!(error.contains("đã khôi phục"));
        assert_eq!(std::fs::read_to_string(&launcher).unwrap(), old);
        #[cfg(unix)]
        assert_eq!(
            std::fs::read_link(installed.root.join("current")).unwrap(),
            Path::new("releases/old")
        );
        select(&mut installed).unwrap();
        assert_ne!(std::fs::read_to_string(&launcher).unwrap(), old);
        let store = Storage::new(directory.path().join("data"));
        assert!(
            restart(&installed, &store, "anime47")
                .unwrap_err()
                .contains("đã khôi phục")
        );
        assert_eq!(std::fs::read_to_string(&launcher).unwrap(), old);
        #[cfg(unix)]
        assert_eq!(
            std::fs::read_link(installed.root.join("current")).unwrap(),
            Path::new("releases/old")
        );
    }
    #[test]
    fn stable_versions_are_ordered_numerically() {
        assert!(version("v2026.11.10") > version("2026.11.2"));
        for bad in [
            "v../evil",
            "v2026.11.3-beta",
            "2026.11",
            "-1.2.3",
            "1.2.3/evil",
        ] {
            assert!(version(bad).is_none());
        }
    }
    #[test]
    fn archives_cannot_escape_package_or_create_links() {
        assert!(checked_path(
            "nekostream-linux-x64/player/player.html",
            "nekostream-linux-x64"
        ));
        for bad in [
            "/nekostream-linux-x64/file",
            "nekostream-linux-x64/../outside",
            "nekostream-linux-x64/./file",
            "other/file",
            "nekostream-linux-x64/..\\outside",
        ] {
            assert!(!checked_path(bad, "nekostream-linux-x64"));
        }
        assert!(validate_endpoint("http://127.0.0.1:1234/test").is_ok());
        assert!(validate_endpoint("http://example.com/test").is_err());
        assert!(validate_endpoint("https://token@example.com/test").is_err());
    }
    #[test]
    fn zip_unpack_accepts_package_files_and_rejects_traversal_and_links() {
        use zip::{ZipWriter, write::SimpleFileOptions};

        let directory = tempfile::tempdir().unwrap();
        let package = "nekostream-win32-x64";
        let safe_archive = directory.path().join("safe.zip");
        let mut writer = ZipWriter::new(std::fs::File::create(&safe_archive).unwrap());
        writer
            .start_file(
                format!("{package}/nekostream.exe"),
                SimpleFileOptions::default(),
            )
            .unwrap();
        writer.write_all(b"native binary fixture").unwrap();
        writer.finish().unwrap();

        let output = directory.path().join("safe-output");
        std::fs::create_dir(&output).unwrap();
        unpack_zip(&safe_archive, &output, package).unwrap();
        assert_eq!(
            std::fs::read(output.join(package).join("nekostream.exe")).unwrap(),
            b"native binary fixture"
        );

        let traversal_archive = directory.path().join("traversal.zip");
        let mut writer = ZipWriter::new(std::fs::File::create(&traversal_archive).unwrap());
        writer
            .start_file(
                format!("{package}/../outside"),
                SimpleFileOptions::default(),
            )
            .unwrap();
        writer.write_all(b"must not escape").unwrap();
        writer.finish().unwrap();
        let output = directory.path().join("traversal-output");
        std::fs::create_dir(&output).unwrap();
        assert!(unpack_zip(&traversal_archive, &output, package).is_err());
        assert!(!directory.path().join("outside").exists());

        let link_archive = directory.path().join("link.zip");
        let mut writer = ZipWriter::new(std::fs::File::create(&link_archive).unwrap());
        writer
            .start_file(
                format!("{package}/link"),
                SimpleFileOptions::default()
                    .system(zip::System::Unix)
                    .external_attributes(0o120777 << 16),
            )
            .unwrap();
        writer.write_all(b"../outside").unwrap();
        writer.finish().unwrap();
        let output = directory.path().join("link-output");
        std::fs::create_dir(&output).unwrap();
        assert!(unpack_zip(&link_archive, &output, package).is_err());
        assert!(!directory.path().join("outside").exists());
    }
    #[tokio::test]
    async fn redirects_cannot_downgrade_to_remote_http() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut request = [0; 2048];
            let _ = stream.read(&mut request).await;
            stream.write_all(b"HTTP/1.1 302 Found\r\nLocation: http://example.invalid/unsigned\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").await.unwrap();
        });
        let result = client(2)
            .unwrap()
            .get(format!("http://{address}/release"))
            .send()
            .await;
        assert!(result.unwrap_err().is_redirect());
        server.await.unwrap();
    }
    #[cfg(unix)]
    #[test]
    fn linked_tar_entries_are_rejected_before_extraction() {
        let source = tempfile::tempdir().unwrap();
        let output = tempfile::tempdir().unwrap();
        let package = "nekostream-linux-x64";
        std::fs::create_dir(source.path().join(package)).unwrap();
        std::os::unix::fs::symlink("/tmp", source.path().join(package).join("escape")).unwrap();
        let archive = source.path().join("linked.tar.gz");
        assert!(
            std::process::Command::new("tar")
                .arg("-czf")
                .arg(&archive)
                .arg("-C")
                .arg(source.path())
                .arg(package)
                .status()
                .unwrap()
                .success()
        );
        assert!(unpack(&archive, output.path(), package).is_err());
        assert_eq!(std::fs::read_dir(output.path()).unwrap().count(), 0);
    }
}
