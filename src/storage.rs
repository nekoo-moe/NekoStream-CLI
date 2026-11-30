//! Local JSON persistence compatible with the TypeScript CLI.
use rand::RngCore;
use serde_json::{Map, Value, json};
use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

#[path = "compat/storage_codec.rs"]
pub mod codec;

#[derive(Clone, Debug)]
pub struct Storage {
    data_dir: PathBuf,
    hostname: String,
    username: String,
}

pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |v| v.as_millis().min(u128::from(u64::MAX)) as u64)
}

pub fn default_settings() -> Value {
    json!({"defaultProvider":"animevietsub","defaultQuality":"1080p","autoPlayNext":false,
        "debugMode":false,"developerMode":false,"providerDomains":{},"discordRpcEnabled":true})
}

fn identity() -> (String, String) {
    let host = hostname::get()
        .map(|v| v.to_string_lossy().into_owned())
        .unwrap_or_default();
    (host, whoami::fallible::username().unwrap_or_default())
}

impl Storage {
    pub fn new(data_dir: PathBuf) -> Self {
        let (hostname, username) = identity();
        Self {
            data_dir,
            hostname,
            username,
        }
    }
    pub fn with_identity(data_dir: PathBuf, hostname: String, username: String) -> Self {
        Self {
            data_dir,
            hostname,
            username,
        }
    }
    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }
    fn read(&self, name: &str) -> Option<Value> {
        fs::read(self.data_dir.join(name))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
    }
    pub fn read_json(&self, name: &str) -> Option<Value> {
        if Path::new(name).components().count() != 1 {
            return None;
        }
        self.read(name)
    }
    pub fn write_json(&self, name: &str, value: &Value) -> Result<(), String> {
        if Path::new(name).components().count() != 1 || name == "." || name == ".." {
            return Err("Invalid storage filename".into());
        }
        fs::create_dir_all(&self.data_dir)
            .map_err(|e| format!("Cannot create data directory: {e}"))?;
        let destination = self.data_dir.join(name);
        let mut random = [0u8; 8];
        rand::rngs::OsRng
            .try_fill_bytes(&mut random)
            .map_err(|_| "Cannot obtain storage nonce")?;
        let temporary = self.data_dir.join(format!(
            ".{name}.{}.{}.tmp",
            std::process::id(),
            hex::encode(random)
        ));
        let result = (|| {
            let mut options = OpenOptions::new();
            options.create_new(true).write(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                options.mode(0o600);
            }
            let mut file = options
                .open(&temporary)
                .map_err(|e| format!("Cannot open temporary storage file: {e}"))?;
            let bytes = serde_json::to_vec_pretty(value)
                .map_err(|e| format!("Cannot serialize storage: {e}"))?;
            file.write_all(&bytes)
                .map_err(|e| format!("Cannot write storage: {e}"))?;
            file.sync_all()
                .map_err(|e| format!("Cannot flush storage: {e}"))?;
            drop(file);
            fs::rename(&temporary, &destination)
                .map_err(|e| format!("Cannot replace storage: {e}"))?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                fs::set_permissions(&destination, fs::Permissions::from_mode(0o600))
                    .map_err(|e| format!("Cannot protect storage: {e}"))?;
            }
            Ok(())
        })();
        if result.is_err() {
            let _ = fs::remove_file(&temporary);
        }
        result
    }
    pub fn settings(&self) -> Value {
        let mut result = default_settings();
        if let Some(Value::Object(stored)) = self.read("settings.json")
            && let Some(target) = result.as_object_mut()
        {
            target.extend(stored);
        }
        result
    }
    pub fn save_settings(&self, patch: &Value) -> Result<Value, String> {
        let Some(patch) = patch.as_object() else {
            return Err("Settings must be an object".into());
        };
        let mut settings = self.settings();
        if let Some(target) = settings.as_object_mut() {
            target.extend(patch.clone());
        }
        self.write_json("settings.json", &settings)?;
        Ok(settings)
    }
    pub fn history(&self) -> Value {
        self.read("history.json")
            .filter(Value::is_array)
            .unwrap_or_else(|| json!([]))
    }
    pub fn save_history_entry(&self, mut entry: Value) -> Result<(), String> {
        let Some(object) = entry.as_object_mut() else {
            return Err("History entry must be an object".into());
        };
        for field in [
            "provider",
            "animeId",
            "animeTitle",
            "episodeId",
            "episodeTitle",
        ] {
            if !object.get(field).is_some_and(Value::is_string) {
                return Err(format!("History entry requires {field}"));
            }
        }
        object.insert("timestamp".into(), now_ms().into());
        let mut history: Vec<Value> = self
            .history()
            .as_array()
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .filter(|old| {
                old["animeId"] != entry["animeId"] || old["provider"] != entry["provider"]
            })
            .collect();
        history.insert(0, entry);
        history.truncate(100);
        self.write_json("history.json", &Value::Array(history))
    }
    pub fn clear_history(&self) -> Result<(), String> {
        match fs::remove_file(self.data_dir.join("history.json")) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(format!("Cannot clear history: {e}")),
        }
    }
    pub fn auth_session(&self, provider: &str) -> Option<Value> {
        let sessions = self.read("auth-sessions.json")?;
        let encoded = sessions.get(provider)?.as_str()?;
        serde_json::from_str(&codec::decrypt_payload(
            encoded,
            &self.hostname,
            &self.username,
        )?)
        .ok()
    }
    pub fn save_auth_session(&self, provider: &str, mut session: Value) -> Result<(), String> {
        if !["animevietsub", "anime47", "animehay", "animetvn"].contains(&provider) {
            return Err("Invalid session provider".into());
        }
        let Some(object) = session.as_object_mut() else {
            return Err("Session must be an object".into());
        };
        object.insert("provider".into(), provider.into());
        if self.hostname.is_empty() || self.username.is_empty() {
            return Err("Cannot determine machine identity for session encryption".into());
        }
        let mut sessions = self
            .read("auth-sessions.json")
            .and_then(|v| v.as_object().cloned())
            .unwrap_or_default();
        let mut iv = [0u8; 12];
        rand::rngs::OsRng
            .try_fill_bytes(&mut iv)
            .map_err(|_| "Cannot obtain encryption nonce")?;
        let encoded =
            codec::encrypt_payload(&session.to_string(), &self.hostname, &self.username, &iv)?;
        sessions.insert(provider.into(), Value::String(encoded));
        self.write_json("auth-sessions.json", &Value::Object(sessions))
    }
    pub fn clear_auth_session(&self, provider: &str) -> Result<(), String> {
        let mut sessions = self
            .read("auth-sessions.json")
            .and_then(|v| v.as_object().cloned())
            .unwrap_or_default();
        sessions.remove(provider);
        self.write_json("auth-sessions.json", &Value::Object(sessions))
    }
    pub fn cookie_header(&self, provider: &str) -> Option<String> {
        let session = self.auth_session(provider)?;
        cookie_header(&session, now_ms())
    }
    pub fn home_cache(&self, provider: &str, max_age_ms: u64) -> Option<Value> {
        let cache = self.read("home-cache.json")?;
        let entry = cache.get(provider)?;
        if now_ms().saturating_sub(entry["timestamp"].as_u64()?) >= max_age_ms {
            return None;
        }
        entry.get("data").cloned()
    }
    pub fn save_home_cache(&self, provider: &str, data: Value) -> Result<(), String> {
        let mut cache: Map<String, Value> = self
            .read("home-cache.json")
            .and_then(|v| v.as_object().cloned())
            .unwrap_or_default();
        cache.insert(provider.into(), json!({"data":data,"timestamp":now_ms()}));
        self.write_json("home-cache.json", &Value::Object(cache))
    }
}

pub fn cookie_header(session: &Value, timestamp_ms: u64) -> Option<String> {
    let now = timestamp_ms as f64 / 1000.0;
    let values: Vec<String> = session["cookies"]
        .as_array()?
        .iter()
        .filter(|c| {
            c["expirationDate"]
                .as_f64()
                .is_none_or(|expiry| expiry == 0.0 || expiry > now)
        })
        .filter_map(|c| Some(format!("{}={}", c["name"].as_str()?, c["value"].as_str()?)))
        .collect();
    if values.is_empty() {
        None
    } else {
        Some(values.join("; "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn temporary_storage() -> Result<Storage, String> {
        let mut bytes = [0u8; 8];
        rand::thread_rng().fill_bytes(&mut bytes);
        let root = std::env::temp_dir().join(format!(
            "nekostream-storage-test-{}-{}",
            std::process::id(),
            hex::encode(bytes)
        ));
        fs::create_dir(&root).map_err(|e| e.to_string())?;
        Ok(Storage::with_identity(
            root,
            "fixture-host".into(),
            "fixture-user".into(),
        ))
    }
    #[test]
    fn settings_history_and_session_preserve_other_provider_data() -> Result<(), String> {
        let storage = temporary_storage()?;
        storage.save_settings(&json!({"custom":"keep","defaultProvider":"anime47"}))?;
        storage.save_settings(&json!({"debugMode":true}))?;
        assert_eq!(storage.settings()["custom"], "keep");
        for i in 0..105 {
            storage.save_history_entry(json!({"provider":"anime47","animeId":i.to_string(),"animeTitle":"Old","episodeId":"1","episodeTitle":"Tập 1"}))?;
        }
        storage.save_history_entry(json!({"provider":"animevietsub","animeId":"104","animeTitle":"New","episodeId":"2","episodeTitle":"Tập 2"}))?;
        let history = storage.history();
        let entries = history.as_array().ok_or("Missing history array")?;
        assert_eq!(entries.len(), 100);
        assert_eq!(entries[0]["provider"], "animevietsub");
        assert_eq!(entries[1]["provider"], "anime47");
        storage.save_auth_session("anime47", json!({"cookies":[],"accessToken":"synthetic"}))?;
        let old = storage
            .read_json("auth-sessions.json")
            .ok_or("Missing sessions")?["anime47"]
            .clone();
        storage.save_auth_session(
            "animevietsub",
            json!({"cookies":[{"name":"auth","value":"synthetic","expirationDate":9999999999u64}]}),
        )?;
        assert_eq!(
            storage
                .read_json("auth-sessions.json")
                .ok_or("Missing sessions")?["anime47"],
            old
        );
        assert_eq!(
            storage.cookie_header("animevietsub").as_deref(),
            Some("auth=synthetic")
        );
        storage.clear_auth_session("animevietsub")?;
        assert!(storage.auth_session("anime47").is_some());
        assert!(storage.auth_session("animevietsub").is_none());
        storage.save_home_cache("anime47", json!([1, 2]))?;
        storage.save_home_cache("animevietsub", json!([3]))?;
        assert_eq!(storage.home_cache("anime47", 10000), Some(json!([1, 2])));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                fs::metadata(storage.data_dir().join("auth-sessions.json"))
                    .map_err(|e| e.to_string())?
                    .permissions()
                    .mode()
                    & 0o777,
                0o600
            );
        }
        fs::remove_dir_all(storage.data_dir()).map_err(|e| e.to_string())?;
        Ok(())
    }
    #[test]
    fn animetvn_sessions_are_encrypted_and_isolated_from_other_providers() -> Result<(), String> {
        let storage = temporary_storage()?;
        let session = json!({"cookies":[{"name":"animetvn_session","value":"private-animetvn-marker"}],"authConfirmed":true});
        storage.save_auth_session("anime47", json!({"accessToken":"private-other-marker"}))?;
        storage.save_auth_session("animetvn", session.clone())?;
        let saved = storage
            .auth_session("animetvn")
            .ok_or("Missing AnimeTVN session")?;
        assert_eq!(saved["provider"], "animetvn");
        assert_eq!(saved["cookies"], session["cookies"]);
        let disk = fs::read_to_string(storage.data_dir().join("auth-sessions.json"))
            .map_err(|error| error.to_string())?;
        assert!(!disk.contains("private-animetvn-marker"));
        assert!(!disk.contains("private-other-marker"));
        assert!(
            storage
                .save_auth_session("animetvn.attacker", session)
                .is_err()
        );
        storage.clear_auth_session("animetvn")?;
        assert!(storage.auth_session("animetvn").is_none());
        assert_eq!(
            storage
                .auth_session("anime47")
                .ok_or("Other session removed")?["accessToken"],
            "private-other-marker"
        );
        fs::remove_dir_all(storage.data_dir()).map_err(|error| error.to_string())?;
        Ok(())
    }
    #[test]
    fn expired_cookie_filter_and_invalid_path() -> Result<(), String> {
        assert_eq!(
            cookie_header(
                &json!({"cookies":[{"name":"a","value":"b","expirationDate":1},{"name":"c","value":"d"}]}),
                2000
            ),
            Some("c=d".into())
        );
        let storage = temporary_storage()?;
        assert!(storage.write_json("../escape.json", &json!({})).is_err());
        fs::remove_dir_all(storage.data_dir()).map_err(|e| e.to_string())?;
        Ok(())
    }
}
