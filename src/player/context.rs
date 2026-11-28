//! A bounded private handoff, owned by the CLI for the lifetime of its child.
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    fmt,
    fs::File,
    io::{Read, Write},
    path::{Path, PathBuf},
};

pub const MAX_STREAM_BYTES: usize = 256 * 1024;
pub const MAX_SESSION_BYTES: usize = 1024 * 1024;
pub const MAX_CONTEXT_BYTES: usize = MAX_STREAM_BYTES + MAX_SESSION_BYTES + 4096;

#[derive(Clone, Serialize, Deserialize)]
pub struct PlayerContext {
    pub version: u32,
    pub stream: Value,
    pub sessions: Vec<Value>,
    #[serde(rename = "dataDir")]
    pub data_dir: PathBuf,
    #[serde(default)]
    pub debug: bool,
}

impl fmt::Debug for PlayerContext {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PlayerContext")
            .field("version", &self.version)
            .field("provider", &self.stream["provider"])
            .field("sessions", &self.sessions.len())
            .field("debug", &self.debug)
            .finish_non_exhaustive()
    }
}

impl PlayerContext {
    pub fn new(
        stream: &Value,
        session: Option<Value>,
        data_dir: &Path,
        debug: bool,
    ) -> Result<Self, String> {
        let data_dir = if data_dir.is_absolute() {
            data_dir.to_owned()
        } else {
            std::env::current_dir()
                .map_err(|e| format!("player_context: {e}"))?
                .join(data_dir)
        };
        let context = Self {
            version: 1,
            stream: stream.clone(),
            sessions: session
                .filter(|s| s["cookies"].is_array())
                .into_iter()
                .collect(),
            data_dir,
            debug,
        };
        context.validate()?;
        Ok(context)
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.version != 1 {
            return Err("player_context: unsupported version".into());
        }
        crate::playback::validate_stream(&self.stream)?;
        if !self.data_dir.is_absolute() {
            return Err("player_context: dataDir must be absolute".into());
        }
        if self.sessions.iter().any(|s| !s["cookies"].is_array()) {
            return Err("player_context: session cookies must be an array".into());
        }
        let bounded = |value: &Value, limit, name| {
            let bytes = serde_json::to_vec(value).map_err(|e| format!("player_context: {e}"))?;
            if bytes.len() > limit {
                return Err(format!("player_context: {name} exceeds {limit} bytes"));
            }
            Ok(())
        };
        bounded(&self.stream, MAX_STREAM_BYTES, "stream")?;
        bounded(&json!(self.sessions), MAX_SESSION_BYTES, "sessions")
    }
}

pub fn read_context(path: &Path) -> Result<PlayerContext, String> {
    let file = File::open(path).map_err(|e| format!("player_context: {e}"))?;
    let metadata = file
        .metadata()
        .map_err(|e| format!("player_context: {e}"))?;
    if !metadata.is_file() || metadata.len() > MAX_CONTEXT_BYTES as u64 {
        return Err("player_context: invalid context file".into());
    }
    let mut bytes = Vec::with_capacity(metadata.len() as usize);
    file.take((MAX_CONTEXT_BYTES + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("player_context: {e}"))?;
    if bytes.len() > MAX_CONTEXT_BYTES {
        return Err("player_context: context file grew beyond its limit".into());
    }
    let context: PlayerContext = serde_json::from_slice(&bytes)
        .map_err(|_| "player_context: invalid context JSON".to_owned())?;
    context.validate()?;
    Ok(context)
}

pub struct PreparedContext(tempfile::NamedTempFile);
impl PreparedContext {
    pub fn new(context: &PlayerContext) -> Result<Self, String> {
        context.validate()?;
        let mut file =
            tempfile::NamedTempFile::new().map_err(|e| format!("player_context: {e}"))?;
        let bytes = serde_json::to_vec(context).map_err(|e| format!("player_context: {e}"))?;
        if bytes.len() > MAX_CONTEXT_BYTES {
            return Err("player_context: context exceeds file limit".into());
        }
        file.write_all(&bytes)
            .and_then(|()| file.flush())
            .map_err(|e| format!("player_context: {e}"))?;
        Ok(Self(file))
    }
    pub fn path(&self) -> &Path {
        self.0.path()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn private_handoff_preserves_namespaces_and_is_removed_after_child_lifetime() {
        let session = json!({"cookies":[],"sessionStorageState":{"access_token":"private-access"},"localStorageState":{"refresh_token":"private-refresh"}});
        let context = PlayerContext::new(
            &json!({"url":"https://abyss.to/player","type":"iframe","provider":"anime47","episodeNumber":1.0}),
            Some(session.clone()),
            Path::new("relative data"),
            false,
        )
        .unwrap();
        let prepared = PreparedContext::new(&context).unwrap();
        let path = prepared.path().to_owned();
        let decoded = read_context(&path).unwrap();
        assert_eq!(decoded.sessions[0], session);
        assert_eq!(decoded.stream["episodeNumber"], 1.0);
        assert!(decoded.data_dir.is_absolute());
        let diagnostic = format!("{decoded:?}");
        assert!(!diagnostic.contains("private-access"));
        assert!(!diagnostic.contains("private-refresh"));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                std::fs::metadata(&path).unwrap().permissions().mode() & 0o777,
                0o600
            );
        }
        drop(prepared);
        assert!(!path.exists());
    }
    #[test]
    fn rejects_oversized_or_invalid_handoff_before_browser_start() {
        let context = PlayerContext::new(
            &json!({"url":"https://abyss.to/player","type":"iframe"}),
            None,
            Path::new("data"),
            false,
        )
        .unwrap();
        let mut invalid = context.clone();
        invalid.version = 2;
        assert!(PreparedContext::new(&invalid).is_err());
        invalid = context.clone();
        invalid.stream["url"] = json!("file:///private");
        assert!(PreparedContext::new(&invalid).is_err());
        invalid = context;
        invalid.sessions = vec![json!({"cookies":[],"padding":"x".repeat(MAX_SESSION_BYTES)})];
        assert!(PreparedContext::new(&invalid).is_err());
        let file = tempfile::NamedTempFile::new().unwrap();
        file.as_file()
            .set_len(MAX_CONTEXT_BYTES as u64 + 1)
            .unwrap();
        assert!(read_context(file.path()).is_err());
    }
}
