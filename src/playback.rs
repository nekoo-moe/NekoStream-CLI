//! Launches the retained Electron iframe player. HDX/DU remain browser embeds.
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    io::Write,
    path::{Path, PathBuf},
    process::Stdio,
};
use tokio::process::Command;

pub const ELECTRON_VERSION: &str = "45.4.1";
pub fn player_directory(explicit: Option<&Path>) -> Option<PathBuf> {
    let contains_player = |path: &Path| {
        path.join("player-main.js").is_file() && path.join("player-context.cjs").is_file()
    };
    // An explicit override must never silently launch another player's assets.
    if let Some(path) = explicit {
        return contains_player(path).then(|| path.to_owned());
    }
    if let Some(path) = std::env::var_os("NEKOSTREAM_PLAYER_DIR") {
        let path = PathBuf::from(path);
        return contains_player(&path).then_some(path);
    }
    let mut paths = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        for parent in exe.ancestors().skip(1).take(4) {
            paths.push(parent.join("player"));
            paths.push(parent.join("share/nekostream/player"));
            paths.push(parent.to_owned());
        }
    }
    paths.push(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("player"));
    paths.into_iter().find(|p| contains_player(p))
}

fn is_executable(path: &Path) -> bool {
    let Ok(metadata) = path.metadata() else {
        return false;
    };
    if !metadata.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        metadata.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        true
    }
}

fn executable_in(root: &Path) -> PathBuf {
    if cfg!(windows) {
        root.join("electron.exe")
    } else if cfg!(target_os = "macos") {
        root.join("Electron.app/Contents/MacOS/Electron")
    } else {
        root.join("electron")
    }
}
fn platform() -> &'static str {
    if cfg!(windows) {
        "win32"
    } else if cfg!(target_os = "macos") {
        "darwin"
    } else {
        "linux"
    }
}
fn arch() -> &'static str {
    if cfg!(target_arch = "aarch64") {
        "arm64"
    } else {
        "x64"
    }
}
pub fn runtime_path(data_dir: &Path, player_dir: Option<&Path>) -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Some(path) = std::env::var_os("NEKOSTREAM_ELECTRON_PATH") {
        candidates.push(PathBuf::from(path));
    }
    if let Some(dir) = player_dir {
        candidates.push(executable_in(&dir.join("node_modules/electron/dist")));
    }
    candidates.push(executable_in(
        &data_dir
            .join("electron")
            .join(ELECTRON_VERSION)
            .join(format!("{}-{}", platform(), arch())),
    ));
    if let Some(path) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path) {
            candidates.push(dir.join(if cfg!(windows) {
                "electron.exe"
            } else {
                "electron"
            }));
        }
    }
    candidates.into_iter().find(|p| is_executable(p))
}

pub fn validate_stream(stream: &Value) -> Result<(), String> {
    let url = stream["url"]
        .as_str()
        .ok_or("stream_not_found: player URL is missing")?;
    let parsed = url::Url::parse(url).map_err(|_| "stream_not_found: invalid player URL")?;
    if !matches!(parsed.scheme(), "http" | "https" | "nekostream-media") {
        return Err("stream_not_found: unsupported player URL scheme".into());
    }
    if parsed.scheme() == "nekostream-media" {
        let targets: Vec<_> = parsed.query_pairs().filter(|(k, _)| k == "url").collect();
        let valid = parsed.host_str() == Some("proxy")
            && parsed.username().is_empty()
            && parsed.password().is_none()
            && parsed.port().is_none()
            && parsed.fragment().is_none()
            && matches!(parsed.path(), "" | "/")
            && targets.len() == 1
            && url::Url::parse(&targets[0].1).is_ok_and(|u| {
                let host = u.host_str().unwrap_or("");
                let known = crate::domains::matches_label(host)
                    || [
                        "abyss.to",
                        "abysscdn.com",
                        "abyssplayer.com",
                        "abysshost.com",
                        "abysscss.com",
                        "hydrax.net",
                        "playhydrax.com",
                        "short.ink",
                        "iamcdn.net",
                        "googleapiscdn.com",
                        "googleapis.com",
                        "gstatic.com",
                        "pl.vlogphim.net",
                        "nonprofitimgs.asia",
                        "animevui.com",
                    ]
                    .iter()
                    .any(|h| host == *h || host.ends_with(&format!(".{h}")));
                matches!(u.scheme(), "http" | "https")
                    && u.username().is_empty()
                    && u.password().is_none()
                    && known
            });
        if !valid {
            return Err("stream_not_found: invalid media proxy URL".into());
        }
    }
    if stream["type"] == "iframe" && !matches!(parsed.scheme(), "http" | "https") {
        return Err("stream_not_found: iframe needs an HTTP(S) embed page".into());
    }
    Ok(())
}

pub async fn launch(
    stream: &Value,
    session: Option<Value>,
    settings: &Value,
    data_dir: &Path,
    explicit: Option<&Path>,
) -> Result<(), String> {
    validate_stream(stream)?;
    let player_dir = player_directory(explicit).ok_or("player_missing: set --player-dir to the packaged iframe player folder; run nekostream doctor")?;
    for asset in [
        "player.html",
        "webview-preload.js",
        "isolate.js",
        "isolate.css",
        "player-runtime/player-policy.cjs",
    ] {
        if !player_dir.join(asset).is_file() {
            return Err(format!(
                "player_missing: missing {asset}; rebuild/package the iframe player"
            ));
        }
    }
    let runtime = runtime_path(data_dir, Some(&player_dir))
        .ok_or("player_missing: run nekostream runtime install, or set NEKOSTREAM_ELECTRON_PATH")?;
    let mut context = tempfile::NamedTempFile::new().map_err(|e| e.to_string())?;
    let snapshot = json!({"version":1,"sessions":session.into_iter().collect::<Vec<_>>()});
    serde_json::to_writer(&mut context, &snapshot).map_err(|e| e.to_string())?;
    context.flush().map_err(|e| e.to_string())?;
    let payload = serde_json::to_vec(stream).map_err(|e| e.to_string())?;
    if payload.len() > 256 * 1024 {
        return Err("player_context: stream payload exceeds 256 KiB".into());
    }
    let debug = settings["debugMode"].as_bool() == Some(true);
    let mut child = Command::new(runtime)
        .arg(player_dir.join("player-main.js"))
        .env_remove("ELECTRON_RUN_AS_NODE")
        .env("NEKOSTREAM_CLI_STREAM", STANDARD.encode(payload))
        .env("NEKOSTREAM_CLI_CONTEXT_FILE", context.path())
        .env("NEKOSTREAM_DATA_DIR", data_dir)
        .env("NEKOSTREAM_CLI_DEBUG", if debug { "1" } else { "0" })
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(if debug {
            Stdio::inherit()
        } else {
            Stdio::null()
        })
        .kill_on_drop(true)
        .spawn()
        .map_err(|e| format!("player_launch: {e}"))?;
    let status = child
        .wait()
        .await
        .map_err(|e| format!("player_exit: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!(
            "player_exit: {status}; enable debugMode for player diagnostics"
        ))
    }
}

/// Explicit installation; checks GitHub's release checksum before extracting.
pub async fn install_runtime(data_dir: &Path) -> Result<Value, String> {
    let filename = format!("electron-v{ELECTRON_VERSION}-{}-{}.zip", platform(), arch());
    let base =
        format!("https://github.com/electron/electron/releases/download/v{ELECTRON_VERSION}");
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(180))
        .build()
        .map_err(|e| e.to_string())?;
    let sums = client
        .get(format!("{base}/SHASUMS256.txt"))
        .send()
        .await
        .map_err(|e| e.to_string())?
        .error_for_status()
        .map_err(|e| e.to_string())?
        .text()
        .await
        .map_err(|e| e.to_string())?;
    let expected = sums
        .lines()
        .find_map(|l| {
            let mut fields = l.split_whitespace();
            let hash = fields.next()?;
            (fields.next()?.trim_start_matches('*') == filename).then_some(hash.to_owned())
        })
        .ok_or("runtime_install: checksum missing")?;
    let bytes = client
        .get(format!("{base}/{filename}"))
        .send()
        .await
        .map_err(|e| e.to_string())?
        .error_for_status()
        .map_err(|e| e.to_string())?
        .bytes()
        .await
        .map_err(|e| e.to_string())?;
    if hex::encode(Sha256::digest(&bytes)) != expected {
        return Err("runtime_install: SHA256 mismatch".into());
    }
    let parent = data_dir.join("electron").join(ELECTRON_VERSION);
    std::fs::create_dir_all(&parent).map_err(|e| e.to_string())?;
    let temp = tempfile::tempdir_in(&parent).map_err(|e| e.to_string())?;
    let mut archive =
        zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|e| e.to_string())?;
    archive.extract(temp.path()).map_err(|e| e.to_string())?;
    let binary = executable_in(temp.path());
    if !binary.is_file() {
        return Err("runtime_install: archive contains no Electron executable".into());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&binary, std::fs::Permissions::from_mode(0o755))
            .map_err(|e| e.to_string())?;
    }
    let destination = parent.join(format!("{}-{}", platform(), arch()));
    if destination.exists() {
        std::fs::remove_dir_all(&destination).map_err(|e| e.to_string())?;
    }
    std::fs::rename(temp.path(), &destination).map_err(|e| e.to_string())?;
    Ok(json!({"version":ELECTRON_VERSION,"path":executable_in(&destination)}))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn explicit_player_directory_never_falls_back() {
        let dir = tempfile::tempdir().unwrap();
        assert!(player_directory(Some(dir.path())).is_none());
        std::fs::write(dir.path().join("player-main.js"), "").unwrap();
        assert!(player_directory(Some(dir.path())).is_none());
        std::fs::write(dir.path().join("player-context.cjs"), "").unwrap();
        assert_eq!(
            player_directory(Some(dir.path())),
            Some(dir.path().to_owned())
        );
    }

    #[test]
    #[cfg(unix)]
    fn runtime_candidate_needs_execute_permission() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let binary = dir.path().join("electron");
        std::fs::write(&binary, "#!/bin/sh\n").unwrap();
        std::fs::set_permissions(&binary, std::fs::Permissions::from_mode(0o644)).unwrap();
        assert!(!is_executable(&binary));
        std::fs::set_permissions(&binary, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert!(is_executable(&binary));
        assert!(!is_executable(dir.path()));
    }

    #[test]
    fn iframe_and_proxy_contracts() {
        assert!(
            validate_stream(&json!({"type":"iframe","url":"https://abyss.to/embed/abc"})).is_ok()
        );
        assert!(
            validate_stream(
                &json!({"type":"iframe","url":"https://stream.googleapiscdn.com/?id=abc"})
            )
            .is_ok()
        );
        assert!(validate_stream(&json!({"type":"hls","url":"nekostream-media://proxy?url=https%3A%2F%2Fstorage.googleapiscdn.com%2Fv.m3u8"})).is_ok());
        assert!(validate_stream(&json!({"type":"iframe","url":"file:///etc/passwd"})).is_err());
        assert!(
            validate_stream(
                &json!({"type":"hls","url":"nekostream-media://proxy?url=file:///etc/passwd"})
            )
            .is_err()
        );
    }
}
