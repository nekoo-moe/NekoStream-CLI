//! Local SQLite persistence with one-time import from the TypeScript CLI JSON files.
use rand::RngCore;
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use serde_json::{Map, Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

const DATABASE: &str = "nekostream.db";
const SCHEMA_VERSION: i64 = 1;
const LEGACY_JSON: &[&str] = &[
    "settings.json",
    "history.json",
    "auth-sessions.json",
    "home-cache.json",
    "domain-cache.json",
    "probe-cooldown.json",
    "rust-update-cache.json",
];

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

pub fn default_data_dir() -> PathBuf {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".nekostream-cli")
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
    fn connection(&self) -> Result<Connection, String> {
        fs::create_dir_all(&self.data_dir)
            .map_err(|e| format!("Cannot create data directory: {e}"))?;
        let path = self.data_dir.join(DATABASE);
        let mut connection =
            Connection::open(&path).map_err(|e| format!("Cannot open local database: {e}"))?;
        connection
            .busy_timeout(std::time::Duration::from_secs(10))
            .map_err(|e| format!("Cannot configure local database: {e}"))?;
        connection
            .pragma_update(None, "journal_mode", "DELETE")
            .map_err(|e| format!("Cannot configure local database: {e}"))?;
        connection
            .pragma_update(None, "synchronous", "FULL")
            .map_err(|e| format!("Cannot configure local database: {e}"))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&path, fs::Permissions::from_mode(0o600))
                .map_err(|e| format!("Cannot protect local database: {e}"))?;
        }
        self.initialize(&mut connection)?;
        Ok(connection)
    }
    fn initialize(&self, connection: &mut Connection) -> Result<(), String> {
        let version: i64 = connection
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .map_err(|e| format!("Cannot read local database version: {e}"))?;
        if version > SCHEMA_VERSION {
            return Err("Local database was created by a newer NekoStream version".into());
        }
        if version == SCHEMA_VERSION {
            return Ok(());
        }
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| format!("Cannot start local database migration: {e}"))?;
        // A different CLI may have finished importing while we waited for the lock.
        let locked_version: i64 = transaction
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .map_err(|e| format!("Cannot read local database version: {e}"))?;
        if locked_version == SCHEMA_VERSION {
            return Ok(());
        }
        if locked_version > SCHEMA_VERSION {
            return Err("Local database was created by a newer NekoStream version".into());
        }
        transaction
            .execute_batch(
                "CREATE TABLE IF NOT EXISTS json_documents (
                    name TEXT PRIMARY KEY NOT NULL,
                    value TEXT NOT NULL
                ) WITHOUT ROWID;
                CREATE TABLE IF NOT EXISTS auth_sessions (
                    provider TEXT PRIMARY KEY NOT NULL,
                    encrypted_payload TEXT NOT NULL
                ) WITHOUT ROWID;
                CREATE TABLE IF NOT EXISTS app_state (
                    key TEXT PRIMARY KEY NOT NULL,
                    value TEXT NOT NULL
                ) WITHOUT ROWID;",
            )
            .map_err(|e| format!("Cannot create local database schema: {e}"))?;
        // Remember the bytes so only the exact imported legacy files are removed
        // after SQLite has committed them durably.
        let mut imported = Vec::new();
        for name in LEGACY_JSON {
            let path = self.data_dir.join(name);
            let bytes = match fs::read(&path) {
                Ok(bytes) => bytes,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                Err(e) => return Err(format!("Cannot read legacy {name}: {e}")),
            };
            let Ok(value) = serde_json::from_slice::<Value>(&bytes) else {
                continue;
            };
            if *name == "auth-sessions.json" {
                let Some(sessions) = value.as_object() else {
                    continue;
                };
                let mut complete = true;
                for (provider, encoded) in sessions {
                    let Some(encoded) = encoded.as_str() else {
                        complete = false;
                        continue;
                    };
                    transaction
                        .execute(
                            "INSERT INTO auth_sessions(provider, encrypted_payload) VALUES (?1, ?2)",
                            params![provider, encoded],
                        )
                        .map_err(|e| format!("Cannot migrate encrypted sessions: {e}"))?;
                }
                if !complete {
                    // Keep the source if it contains any unrecognized session data.
                    continue;
                }
            } else {
                transaction
                    .execute(
                        "INSERT INTO json_documents(name, value) VALUES (?1, ?2)",
                        params![
                            name,
                            serde_json::to_string(&value).map_err(|e| e.to_string())?
                        ],
                    )
                    .map_err(|e| format!("Cannot migrate legacy data: {e}"))?;
            }
            imported.push((path, bytes));
        }
        // The pre-SQLite updater may have already rewritten
        // rust-update-cache.currentVersion to this release before starting it.
        // Legacy user data proves this is an upgrade, so preserve one pending
        // notice cycle independently of that cache value. Fresh installs import
        // no recognized files and remain silent.
        if !imported.is_empty() {
            transaction
                .execute(
                    "INSERT INTO app_state(key, value) VALUES ('cleanup_notice_version', ?1)
                     ON CONFLICT(key) DO NOTHING",
                    [env!("CARGO_PKG_VERSION")],
                )
                .map_err(|e| format!("Cannot record migrated update version: {e}"))?;
            transaction
                .execute(
                    "INSERT INTO app_state(key, value) VALUES ('cleanup_notice_count', '0')
                     ON CONFLICT(key) DO NOTHING",
                    [],
                )
                .map_err(|e| format!("Cannot record migrated cleanup notice: {e}"))?;
        }
        transaction
            .pragma_update(None, "user_version", SCHEMA_VERSION)
            .map_err(|e| format!("Cannot record local database version: {e}"))?;
        transaction
            .commit()
            .map_err(|e| format!("Cannot commit local database migration: {e}"))?;
        for (path, imported_bytes) in imported {
            if fs::read(&path).is_ok_and(|current| current == imported_bytes) {
                let _ = fs::remove_file(path);
            }
        }
        Ok(())
    }
    fn read(&self, name: &str) -> Option<Value> {
        if name == "auth-sessions.json" {
            let connection = self.connection().ok()?;
            let mut statement = connection
                .prepare("SELECT provider, encrypted_payload FROM auth_sessions ORDER BY provider")
                .ok()?;
            let sessions = statement
                .query_map([], |row| {
                    Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
                })
                .ok()?;
            let mut result = Map::new();
            for session in sessions {
                let (provider, encoded) = session.ok()?;
                result.insert(provider, Value::String(encoded));
            }
            return Some(Value::Object(result));
        }
        Self::read_document(&self.connection().ok()?, name)
            .ok()
            .flatten()
    }
    fn read_document(connection: &Connection, name: &str) -> Result<Option<Value>, String> {
        let serialized = connection
            .query_row(
                "SELECT value FROM json_documents WHERE name = ?1",
                [name],
                |row| row.get::<_, String>(0),
            )
            .optional()
            .map_err(|e| format!("Cannot read local database: {e}"))?;
        serialized
            .map(|text| serde_json::from_str(&text).map_err(|e| format!("Cannot read {name}: {e}")))
            .transpose()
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
        if name == "auth-sessions.json" {
            return Err(
                "Use save_auth_session or clear_auth_session for encrypted sessions".into(),
            );
        }
        Self::write_document(&self.connection()?, name, value)
    }
    fn write_document(connection: &Connection, name: &str, value: &Value) -> Result<(), String> {
        let serialized =
            serde_json::to_string(value).map_err(|e| format!("Cannot serialize storage: {e}"))?;
        connection
            .execute(
                "INSERT INTO json_documents(name, value) VALUES (?1, ?2)
                 ON CONFLICT(name) DO UPDATE SET value = excluded.value",
                params![name, serialized],
            )
            .map_err(|e| format!("Cannot write local database: {e}"))?;
        Ok(())
    }
    pub fn settings(&self) -> Value {
        self.connection()
            .and_then(|connection| Self::read_settings(&connection))
            .map(Value::Object)
            .unwrap_or_else(|_| default_settings())
    }
    fn read_settings(connection: &Connection) -> Result<Map<String, Value>, String> {
        let Value::Object(mut result) = default_settings() else {
            return Err("Default settings must be an object".into());
        };
        if let Some(value) = Self::read_document(connection, "settings.json")? {
            let Value::Object(stored) = value else {
                return Err("Cannot read settings.json: expected an object".into());
            };
            result.extend(stored);
        }
        Ok(result)
    }
    pub fn save_settings(&self, patch: &Value) -> Result<Value, String> {
        let Some(patch) = patch.as_object() else {
            return Err("Settings must be an object".into());
        };
        self.update_settings(|settings| {
            settings.extend(patch.clone());
            Ok(())
        })
    }
    /// Change just one provider, even when the other app has a newer domain map.
    /// Passing `None` resumes automatic domain discovery for this provider.
    pub fn save_provider_domain(
        &self,
        provider: &str,
        value: Option<&str>,
    ) -> Result<Value, String> {
        if !crate::provider::ProviderClient::SUPPORTED.contains(&provider) {
            return Err("Invalid domain provider".into());
        }
        let origin = value.map(crate::domains::normalize).transpose()?;
        self.update_settings(|settings| {
            let domains = settings
                .get_mut("providerDomains")
                .and_then(Value::as_object_mut)
                .ok_or("Cannot read settings.json: expected providerDomains to be an object")?;
            if let Some(origin) = origin {
                domains.insert(provider.into(), Value::String(origin));
            } else {
                domains.remove(provider);
            }
            Ok(())
        })
    }
    fn update_settings(
        &self,
        edit: impl FnOnce(&mut Map<String, Value>) -> Result<(), String>,
    ) -> Result<Value, String> {
        // Lock before reading so simultaneous CLI and desktop edits merge in order.
        let mut connection = self.connection()?;
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| format!("Cannot start settings update: {e}"))?;
        let mut settings = Self::read_settings(&transaction)?;
        edit(&mut settings)?;
        let settings = Value::Object(settings);
        Self::write_document(&transaction, "settings.json", &settings)?;
        transaction
            .commit()
            .map_err(|e| format!("Cannot commit settings update: {e}"))?;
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
        let mut connection = self.connection()?;
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| format!("Cannot start history update: {e}"))?;
        let mut history = match Self::read_document(&transaction, "history.json")? {
            Some(Value::Array(history)) => history,
            Some(_) => return Err("Cannot read history.json: expected an array".into()),
            None => Vec::new(),
        };
        object.insert("timestamp".into(), now_ms().into());
        history.retain(|old| {
            old["animeId"] != entry["animeId"] || old["provider"] != entry["provider"]
        });
        history.insert(0, entry);
        history.truncate(100);
        Self::write_document(&transaction, "history.json", &Value::Array(history))?;
        transaction
            .commit()
            .map_err(|e| format!("Cannot commit history update: {e}"))
    }
    pub fn clear_history(&self) -> Result<(), String> {
        self.write_json("history.json", &json!([]))
    }
    pub fn auth_session(&self, provider: &str) -> Option<Value> {
        self.read_auth_session(&self.connection().ok()?, provider)
            .ok()
            .flatten()
    }
    fn read_auth_session(
        &self,
        connection: &Connection,
        provider: &str,
    ) -> Result<Option<Value>, String> {
        let encoded = connection
            .query_row(
                "SELECT encrypted_payload FROM auth_sessions WHERE provider = ?1",
                [provider],
                |row| row.get::<_, String>(0),
            )
            .optional()
            .map_err(|e| format!("Cannot read encrypted session: {e}"))?;
        encoded
            .map(|encoded| {
                let payload = codec::decrypt_payload(&encoded, &self.hostname, &self.username)
                    .ok_or("Cannot decrypt stored session")?;
                serde_json::from_str(&payload).map_err(|_| "Cannot decode stored session".into())
            })
            .transpose()
    }
    pub fn save_auth_session(&self, provider: &str, session: Value) -> Result<(), String> {
        let encoded = self.encode_auth_session(provider, session)?;
        Self::write_auth_session(&self.connection()?, provider, &encoded)
    }
    pub(crate) fn save_auth_session_if_unchanged(
        &self,
        provider: &str,
        expected: Option<&Value>,
        session: Value,
    ) -> Result<bool, String> {
        let mut connection = self.connection()?;
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| format!("Cannot start encrypted session update: {e}"))?;
        if self.read_auth_session(&transaction, provider)?.as_ref() != expected {
            return Ok(false);
        }
        let encoded = self.encode_auth_session(provider, session)?;
        Self::write_auth_session(&transaction, provider, &encoded)?;
        transaction
            .commit()
            .map_err(|e| format!("Cannot commit encrypted session update: {e}"))?;
        Ok(true)
    }
    fn encode_auth_session(&self, provider: &str, mut session: Value) -> Result<String, String> {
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
        let mut iv = [0u8; 12];
        rand::rngs::OsRng
            .try_fill_bytes(&mut iv)
            .map_err(|_| "Cannot obtain encryption nonce")?;
        codec::encrypt_payload(&session.to_string(), &self.hostname, &self.username, &iv)
    }
    fn write_auth_session(
        connection: &Connection,
        provider: &str,
        encoded: &str,
    ) -> Result<(), String> {
        connection
            .execute(
                "INSERT INTO auth_sessions(provider, encrypted_payload) VALUES (?1, ?2)
             ON CONFLICT(provider) DO UPDATE SET encrypted_payload = excluded.encrypted_payload",
                params![provider, encoded],
            )
            .map_err(|e| format!("Cannot save encrypted session: {e}"))?;
        Ok(())
    }
    pub fn clear_auth_session(&self, provider: &str) -> Result<(), String> {
        self.connection()?
            .execute("DELETE FROM auth_sessions WHERE provider = ?1", [provider])
            .map_err(|e| format!("Cannot clear encrypted session: {e}"))?;
        Ok(())
    }
    /// Record that this installed app version has started a fresh notice cycle.
    /// Notice counters are version-scoped so an update gets its own allowance.
    pub fn mark_update_version(&self, version: &str) -> Result<(), String> {
        if version.trim().is_empty() || version.len() > 64 {
            return Err("Invalid update version".into());
        }
        let connection = self.connection()?;
        let mut connection = connection;
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| format!("Cannot update local database: {e}"))?;
        let previous: Option<String> = transaction
            .query_row(
                "SELECT value FROM app_state WHERE key = 'cleanup_notice_version'",
                [],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| format!("Cannot read update version: {e}"))?;
        if previous.as_deref() == Some(version) {
            return transaction
                .commit()
                .map_err(|e| format!("Cannot commit update version: {e}"));
        }
        transaction
            .execute(
                "INSERT INTO app_state(key, value) VALUES ('cleanup_notice_version', ?1)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                [version],
            )
            .map_err(|e| format!("Cannot record update version: {e}"))?;
        transaction
            .execute(
                "INSERT INTO app_state(key, value) VALUES ('cleanup_notice_count', '0')
                 ON CONFLICT(key) DO UPDATE SET value = '0'",
                [],
            )
            .map_err(|e| format!("Cannot reset cleanup notices: {e}"))?;
        transaction
            .commit()
            .map_err(|e| format!("Cannot commit update version: {e}"))
    }
    /// Claim one cleanup notice for this run. Returns the 1-based notice number
    /// while below `max_runs`; repeated invocations cannot exceed the cap.
    pub fn take_cleanup_notice(&self, version: &str, max_runs: u32) -> Result<Option<u32>, String> {
        if version.trim().is_empty() || version.len() > 64 || max_runs == 0 {
            return if max_runs == 0 {
                Ok(None)
            } else {
                Err("Invalid update version".into())
            };
        }
        let mut connection = self.connection()?;
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| format!("Cannot update cleanup notice state: {e}"))?;
        let stored_version: Option<String> = transaction
            .query_row(
                "SELECT value FROM app_state WHERE key = 'cleanup_notice_version'",
                [],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| format!("Cannot read cleanup notice version: {e}"))?;
        let had_stored_version = stored_version.is_some();
        let previous_version = match stored_version.as_deref() {
            Some(previous) => Some(previous.to_owned()),
            None => transaction
                .query_row(
                    "SELECT value FROM json_documents WHERE name = 'rust-update-cache.json'",
                    [],
                    |row| row.get::<_, String>(0),
                )
                .optional()
                .map_err(|e| format!("Cannot read previous update version: {e}"))?
                .and_then(|value| serde_json::from_str::<Value>(&value).ok())
                .and_then(|cache| cache["currentVersion"].as_str().map(str::to_owned)),
        };
        let count = if had_stored_version && previous_version.as_deref() == Some(version) {
            transaction
                .query_row(
                    "SELECT value FROM app_state WHERE key = 'cleanup_notice_count'",
                    [],
                    |row| row.get::<_, String>(0),
                )
                .optional()
                .map_err(|e| format!("Cannot read cleanup notice count: {e}"))?
                .and_then(|value| value.parse::<u32>().ok())
                .unwrap_or(0)
        } else if !had_stored_version
            && (previous_version.is_none() || previous_version.as_deref() == Some(version))
        {
            // Fresh install or no usable upgrade history: initialize silently.
            transaction
                .execute(
                    "INSERT INTO app_state(key, value) VALUES ('cleanup_notice_version', ?1)
                     ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                    [version],
                )
                .map_err(|e| format!("Cannot initialize cleanup notice version: {e}"))?;
            transaction
                .execute(
                    "INSERT INTO app_state(key, value) VALUES ('cleanup_notice_count', ?1)
                     ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                    [max_runs.to_string()],
                )
                .map_err(|e| format!("Cannot initialize cleanup notice count: {e}"))?;
            transaction
                .commit()
                .map_err(|e| format!("Cannot commit cleanup notice state: {e}"))?;
            return Ok(None);
        } else {
            transaction
                .execute(
                    "INSERT INTO app_state(key, value) VALUES ('cleanup_notice_version', ?1)
                     ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                    [version],
                )
                .map_err(|e| format!("Cannot reset cleanup notice version: {e}"))?;
            0
        };
        if count >= max_runs {
            transaction
                .commit()
                .map_err(|e| format!("Cannot commit cleanup notice state: {e}"))?;
            return Ok(None);
        }
        let next = count.saturating_add(1);
        transaction
            .execute(
                "INSERT INTO app_state(key, value) VALUES ('cleanup_notice_count', ?1)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                [next.to_string()],
            )
            .map_err(|e| format!("Cannot record cleanup notice: {e}"))?;
        transaction
            .commit()
            .map_err(|e| format!("Cannot commit cleanup notice state: {e}"))?;
        Ok(Some(next))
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
    fn concurrent_history_preserves_both() -> Result<(), String> {
        let store = temporary_storage()?;
        store.clear_history()?;
        let barrier = std::sync::Barrier::new(2);
        std::thread::scope(|scope| {
            let workers = ["anime47", "animevietsub"].map(|provider| {
                let store = store.clone();
                let barrier = &barrier;
                scope.spawn(move || {
                    barrier.wait();
                    store.save_history_entry(json!({
                        "provider":provider, "animeId":"same-id", "animeTitle":"Title",
                        "episodeId":"1", "episodeTitle":"Tập 1"
                    }))
                })
            });
            for worker in workers {
                worker.join().unwrap()?;
            }
            Ok::<_, String>(())
        })?;
        assert_eq!(store.history().as_array().unwrap().len(), 2);
        Ok(())
    }

    #[test]
    fn unreadable_history_is_preserved() -> Result<(), String> {
        let store = temporary_storage()?;
        let connection = store.connection()?;
        let sql = "SELECT value FROM json_documents WHERE name = 'history.json'";
        for invalid in ["{", "{}"] {
            connection
                .execute(
                    "INSERT OR REPLACE INTO json_documents(name, value) VALUES ('history.json', ?1)",
                    [invalid],
                )
                .map_err(|error| error.to_string())?;
            assert!(
                store
                    .save_history_entry(json!({
                        "provider":"anime47", "animeId":"id", "animeTitle":"Title",
                        "episodeId":"1", "episodeTitle":"Tập 1"
                    }))
                    .is_err()
            );
            let stored = connection
                .query_row(sql, [], |row| row.get::<_, String>(0))
                .map_err(|error| error.to_string())?;
            assert_eq!(stored, invalid);
        }
        Ok(())
    }

    #[test]
    fn settings_patches_preserve_concurrent_cli_and_desktop_changes() -> Result<(), String> {
        let temp = tempfile::tempdir().unwrap();
        let store = Storage::new(temp.path().to_owned());
        store.write_json("settings.json", &json!({"custom":"keep"}))?;
        let patches = [
            json!({"defaultProvider":"anime47"}),
            json!({"desktopReducedMotion":true}),
        ];
        let start = std::sync::Barrier::new(patches.len());
        std::thread::scope(|scope| {
            for patch in &patches {
                scope.spawn(|| {
                    start.wait();
                    store.save_settings(patch).unwrap();
                });
            }
        });
        let saved = store.read_json("settings.json").unwrap();
        assert_eq!(saved["custom"], "keep");
        assert_eq!(saved["defaultProvider"], "anime47");
        assert_eq!(saved["desktopReducedMotion"], true);
        assert_eq!(
            saved["defaultQuality"],
            default_settings()["defaultQuality"]
        );
        Ok(())
    }

    #[test]
    fn provider_domain_edits_merge_and_clear_only_the_selected_source() -> Result<(), String> {
        let temp = tempfile::tempdir().unwrap();
        let store = Storage::new(temp.path().to_owned());
        store.save_settings(&json!({
            "desktopReducedMotion": true,
            "providerDomains": {"animehay": "https://hay.test"}
        }))?;
        let start = std::sync::Barrier::new(2);
        std::thread::scope(|scope| {
            for provider in ["anime47", "animetvn"] {
                let start = &start;
                let store = &store;
                scope.spawn(move || {
                    start.wait();
                    store
                        .save_provider_domain(provider, Some(&format!("{provider}.test/path")))
                        .unwrap();
                });
            }
        });
        let saved = store.save_provider_domain("animehay", None)?;
        assert_eq!(saved, store.settings());
        assert_eq!(saved["desktopReducedMotion"], true);
        assert_eq!(
            saved["providerDomains"],
            json!({"anime47":"https://anime47.test", "animetvn":"https://animetvn.test"})
        );
        Ok(())
    }

    #[test]
    fn provider_domain_rejects_invalid_input_and_preserves_malformed_maps() -> Result<(), String> {
        let temp = tempfile::tempdir().unwrap();
        let store = Storage::new(temp.path().to_owned());
        let saved = store.save_provider_domain("anime47", Some("http://127.0.0.1:9432/"))?;
        assert_eq!(saved["providerDomains"]["anime47"], "http://127.0.0.1:9432");
        assert!(store.save_provider_domain("unsupported", None).is_err());
        assert!(
            store
                .save_provider_domain("anime47", Some("http://example.test"))
                .is_err()
        );
        assert_eq!(saved, store.settings());
        let invalid = store.save_settings(&json!({"providerDomains":["bad"]}))?;
        assert!(store.save_provider_domain("anime47", None).is_err());
        assert_eq!(invalid, store.settings());
        Ok(())
    }

    #[test]
    fn settings_patches_preserve_unreadable_documents() -> Result<(), String> {
        let temp = tempfile::tempdir().unwrap();
        let store = Storage::new(temp.path().to_owned());
        let connection = store.connection()?;
        for invalid in ["{", "[]", "null"] {
            connection
                .execute(
                    "INSERT OR REPLACE INTO json_documents(name, value) VALUES ('settings.json', ?1)",
                    [invalid],
                )
                .unwrap();
            assert_eq!(store.settings(), default_settings());
            assert!(store.save_settings(&json!({"debugMode":true})).is_err());
            let stored: String = connection
                .query_row(
                    "SELECT value FROM json_documents WHERE name = 'settings.json'",
                    [],
                    |row| row.get(0),
                )
                .unwrap();
            assert_eq!(stored, invalid);
        }
        Ok(())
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
                fs::metadata(storage.data_dir().join(DATABASE))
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
        let disk =
            fs::read(storage.data_dir().join(DATABASE)).map_err(|error| error.to_string())?;
        assert!(
            !disk
                .windows("private-animetvn-marker".len())
                .any(|window| window == b"private-animetvn-marker")
        );
        assert!(
            !disk
                .windows("private-other-marker".len())
                .any(|window| window == b"private-other-marker")
        );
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

    #[test]
    fn only_uses_sqlite_after_migration_and_preserves_unrecognized_data() -> Result<(), String> {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("auth-sessions.json");
        let legacy = r#"{"animehay":"encrypted","other":{"unknown":true}}"#;
        fs::write(&path, legacy).unwrap();
        let store = Storage::new(temp.path().to_owned());
        assert_eq!(
            store.read_json("auth-sessions.json").unwrap()["animehay"],
            "encrypted"
        );
        assert_eq!(fs::read_to_string(path).unwrap(), legacy);
        fs::write(temp.path().join("history.json"), r#"["old"]"#).unwrap();
        fs::write(temp.path().join("probe-cooldown.json"), r#"{"animehay":4}"#).unwrap();
        let reopened = Storage::new(temp.path().to_owned());
        assert_eq!(reopened.history(), json!([]));
        assert_eq!(reopened.read_json("probe-cooldown.json"), None);
        Ok(())
    }

    #[test]
    fn simultaneous_provider_logins_do_not_replace_each_other() {
        let temp = tempfile::tempdir().unwrap();
        let storage = Storage::with_identity(temp.path().to_owned(), "host".into(), "user".into());
        let providers = ["animetvn", "animehay", "anime47", "animevietsub"];
        let start = std::sync::Barrier::new(providers.len());
        std::thread::scope(|scope| {
            for provider in providers {
                let storage = storage.clone();
                let start = &start;
                scope.spawn(move || {
                    start.wait();
                    storage
                        .save_auth_session(provider, json!({"marker":provider}))
                        .unwrap();
                });
            }
        });
        for provider in providers {
            assert_eq!(storage.auth_session(provider).unwrap()["marker"], provider);
        }
    }

    #[test]
    fn imports_legacy_json_once_and_preserves_encrypted_sessions() -> Result<(), String> {
        let storage = temporary_storage()?;
        let data_dir = storage.data_dir().to_owned();
        let encrypted = codec::encrypt_payload(
            r#"{"cookies":[{"name":"session","value":"legacy-secret"}]}"#,
            "fixture-host",
            "fixture-user",
            &[5; 12],
        )?;
        let legacy = [
            ("settings.json", json!({"defaultProvider":"animehay"})),
            ("history.json", json!([{"animeId":"legacy-id"}])),
            (
                "auth-sessions.json",
                json!({"animehay":encrypted,"anime47":"not-decryptable"}),
            ),
            (
                "home-cache.json",
                json!({"animehay":{"timestamp":123,"data":[1]}}),
            ),
            (
                "domain-cache.json",
                json!({"animehay":{"baseUrl":"https://example.test"}}),
            ),
            ("probe-cooldown.json", json!({"animehay":123})),
            (
                "rust-update-cache.json",
                json!({"currentVersion":env!("CARGO_PKG_VERSION")}),
            ),
        ];
        for (name, value) in &legacy {
            fs::write(
                data_dir.join(name),
                serde_json::to_vec(value).map_err(|error| error.to_string())?,
            )
            .map_err(|error| error.to_string())?;
        }
        fs::write(data_dir.join("unknown.json"), b"keep unknown file")
            .map_err(|error| error.to_string())?;

        assert_eq!(storage.settings()["defaultProvider"], "animehay");
        assert_eq!(storage.history()[0]["animeId"], "legacy-id");
        assert_eq!(
            storage.auth_session("animehay").unwrap()["cookies"][0]["value"],
            "legacy-secret"
        );
        assert_eq!(
            storage.read_json("home-cache.json").unwrap()["animehay"]["data"],
            json!([1])
        );
        assert_eq!(
            storage.read_json("domain-cache.json").unwrap()["animehay"]["baseUrl"],
            "https://example.test"
        );
        assert_eq!(
            storage.read_json("probe-cooldown.json").unwrap()["animehay"],
            123
        );
        assert_eq!(
            storage.read_json("rust-update-cache.json").unwrap()["currentVersion"],
            env!("CARGO_PKG_VERSION")
        );
        assert_eq!(
            storage.take_cleanup_notice(env!("CARGO_PKG_VERSION"), 5)?,
            Some(1),
            "legacy data import should survive the old updater's currentVersion rewrite"
        );
        for (name, _) in legacy {
            assert!(
                !data_dir.join(name).exists(),
                "{name} should be migrated out of JSON files"
            );
        }
        assert!(data_dir.join(DATABASE).is_file());
        assert_eq!(
            fs::read(data_dir.join("unknown.json")).unwrap(),
            b"keep unknown file"
        );

        // A second Storage instance reads the same database and does not reimport stale data.
        let second = Storage::with_identity(
            data_dir.clone(),
            "fixture-host".into(),
            "fixture-user".into(),
        );
        assert_eq!(second.settings()["defaultProvider"], "animehay");
        assert_eq!(
            second.auth_session("animehay").unwrap()["cookies"][0]["value"],
            "legacy-secret"
        );
        fs::remove_dir_all(data_dir).map_err(|error| error.to_string())?;
        Ok(())
    }

    #[test]
    fn cleanup_notice_is_version_scoped_bounded_and_marking_is_idempotent() -> Result<(), String> {
        let storage = temporary_storage()?;
        storage.mark_update_version("2026.12.6")?;
        for expected in 1..=5 {
            assert_eq!(storage.take_cleanup_notice("2026.12.6", 5)?, Some(expected));
        }
        assert_eq!(storage.take_cleanup_notice("2026.12.6", 5)?, None);
        storage.mark_update_version("2026.12.6")?;
        assert_eq!(storage.take_cleanup_notice("2026.12.6", 5)?, None);
        assert_eq!(storage.take_cleanup_notice("2026.12.7", 5)?, Some(1));
        assert_eq!(storage.take_cleanup_notice("2026.12.7", 0)?, None);
        assert!(storage.take_cleanup_notice("", 5).is_err());
        fs::remove_dir_all(storage.data_dir()).map_err(|error| error.to_string())?;
        Ok(())
    }

    #[test]
    fn cleanup_notice_bootstrap_uses_previous_version_and_suppresses_fresh_installs()
    -> Result<(), String> {
        let upgraded = temporary_storage()?;
        upgraded.write_json(
            "rust-update-cache.json",
            &json!({"currentVersion":"2026.12.5"}),
        )?;
        assert_eq!(upgraded.take_cleanup_notice("2026.12.6", 5)?, Some(1));
        assert_eq!(upgraded.take_cleanup_notice("2026.12.6", 5)?, Some(2));
        fs::remove_dir_all(upgraded.data_dir()).map_err(|error| error.to_string())?;

        let current = temporary_storage()?;
        current.write_json(
            "rust-update-cache.json",
            &json!({"currentVersion":"2026.12.6"}),
        )?;
        assert_eq!(current.take_cleanup_notice("2026.12.6", 5)?, None);
        assert_eq!(current.take_cleanup_notice("2026.12.6", 5)?, None);
        fs::remove_dir_all(current.data_dir()).map_err(|error| error.to_string())?;

        let fresh = temporary_storage()?;
        assert_eq!(fresh.take_cleanup_notice("2026.12.6", 5)?, None);
        assert_eq!(fresh.take_cleanup_notice("2026.12.6", 5)?, None);
        fs::remove_dir_all(fresh.data_dir()).map_err(|error| error.to_string())?;
        Ok(())
    }

    #[test]
    fn concurrent_cleanup_notice_claims_never_exceed_the_cap() -> Result<(), String> {
        let storage = temporary_storage()?;
        storage.mark_update_version("2026.12.6")?;
        let threads: Vec<_> = (0..16)
            .map(|_| {
                let storage = storage.clone();
                std::thread::spawn(move || storage.take_cleanup_notice("2026.12.6", 5).unwrap())
            })
            .collect();
        let mut notices: Vec<u32> = threads
            .into_iter()
            .filter_map(|thread| thread.join().unwrap())
            .collect();
        notices.sort_unstable();
        assert_eq!(notices, vec![1, 2, 3, 4, 5]);
        fs::remove_dir_all(storage.data_dir()).map_err(|error| error.to_string())?;
        Ok(())
    }
}
