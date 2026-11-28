//! AnimeVietsub identity, explicit override, and independently persisted discovery.
use crate::transport::{Transport, is_challenge, is_origin_down};
use futures_util::{StreamExt, stream};
use serde_json::{Value, json};
use std::{path::PathBuf, time::Duration};
use tokio::sync::RwLock;
use url::Url;
const TLDS: [&str; 10] = [
    "zone", "site", "news", "tv", "fan", "love", "bz", "pro", "net", "cc",
];
pub struct Domains {
    provider: &'static str,
    current: RwLock<String>,
    manual: bool,
    data_dir: PathBuf,
    verified_at: Option<chrono::DateTime<chrono::Utc>>,
}
pub fn matches_label(host: &str) -> bool {
    let parts: Vec<_> = host.trim_end_matches('.').split('.').collect();
    parts.len() >= 2 && parts[parts.len() - 2].eq_ignore_ascii_case("animevietsub")
}
pub fn normalize(value: &str) -> Result<String, String> {
    let value = value.trim();
    let u = Url::parse(&if value.contains("://") {
        value.into()
    } else {
        format!("https://{value}")
    })
    .map_err(|e| e.to_string())?;
    let local = matches!(
        u.host_str(),
        Some("localhost" | "127.0.0.1" | "[::1]" | "::1")
    );
    if u.scheme() != "https" && !(u.scheme() == "http" && local) {
        return Err("domain phải dùng HTTPS (HTTP chỉ cho localhost)".into());
    }
    if u.host_str().is_none() || !u.username().is_empty() || u.password().is_some() {
        return Err("domain không hợp lệ".into());
    }
    Ok(u.origin().ascii_serialization())
}
pub fn verify_html(html: &str) -> bool {
    let s = html.to_lowercase();
    html.len() >= 2000
        && !is_challenge(html)
        && !is_origin_down(html)
        && s.contains("/phim/")
        && s.contains("tpost")
        && ![
            "domain for sale",
            "buy this domain",
            "sedoparking",
            "afternic",
            "expired domain",
            "access to this website has been blocked",
        ]
        .iter()
        .any(|m| s.contains(m))
}
pub fn matches_provider(host: &str, provider: &str) -> bool {
    let parts: Vec<_> = host.trim_end_matches('.').split('.').collect();
    parts.len() >= 2 && parts[parts.len() - 2].eq_ignore_ascii_case(provider)
}
pub fn verify_for(html: &str, provider: &str) -> bool {
    if provider == "animevietsub" {
        return verify_html(html);
    }
    let lower = html.to_lowercase();
    html.len() >= 2000
        && !is_challenge(html)
        && !is_origin_down(html)
        && lower.contains("anime47")
        && (lower.contains("/phim/") || (lower.contains("id=q-app") && lower.contains("/assets/")))
        && ![
            "domain for sale",
            "sedoparking",
            "afternic",
            "expired domain",
        ]
        .iter()
        .any(|m| lower.contains(m))
}
impl Domains {
    pub fn new(settings: &Value, data_dir: PathBuf) -> Result<Self, String> {
        Self::for_provider("animevietsub", settings, data_dir)
    }
    pub fn for_provider(
        provider: &'static str,
        settings: &Value,
        data_dir: PathBuf,
    ) -> Result<Self, String> {
        if let Some(value) = settings
            .get("providerDomains")
            .and_then(|v| v.get(provider))
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
        {
            return Ok(Self {
                provider,
                current: RwLock::new(normalize(value)?),
                manual: true,
                data_dir,
                verified_at: None,
            });
        }
        let cache = std::fs::read(data_dir.join("domain-cache.json"))
            .ok()
            .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
            .unwrap_or(json!({}));
        let entry = &cache[provider];
        let cached = entry["baseUrl"]
            .as_str()
            .and_then(|v| normalize(v).ok())
            .filter(|v| {
                Url::parse(v)
                    .ok()
                    .and_then(|u| {
                        u.host_str().map(|host| {
                            matches_provider(host, provider)
                                && !matches!(host, "animevietsub.sale" | "animevietsub.li")
                        })
                    })
                    .unwrap_or(false)
            });
        let verified_at = entry["verifiedAt"]
            .as_str()
            .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
            .map(|t| t.with_timezone(&chrono::Utc));
        Ok(Self {
            provider,
            current: RwLock::new(cached.unwrap_or_else(|| {
                if provider == "anime47" {
                    "https://anime47.best".into()
                } else {
                    "https://animevietsub.site".into()
                }
            })),
            manual: false,
            data_dir,
            verified_at,
        })
    }
    pub async fn base_url(&self) -> String {
        self.current.read().await.clone()
    }
    pub fn is_manual(&self) -> bool {
        self.manual
    }
    pub async fn candidates(&self) -> Vec<String> {
        let current = self.base_url().await;
        if self.manual {
            return vec![current];
        }
        let mut candidates = vec![current];
        for tld in if self.provider == "anime47" {
            vec!["best", "love", "net", "pro", "cc"]
        } else {
            TLDS.to_vec()
        } {
            let u = format!("https://{}.{tld}", self.provider);
            if !candidates.contains(&u) {
                candidates.push(u)
            }
        }
        candidates
    }
    pub async fn remember(&self, final_url: &str, html: &str) -> bool {
        if self.manual || !verify_for(html, self.provider) {
            return false;
        }
        let Ok(origin) = normalize(final_url) else {
            return false;
        };
        if !Url::parse(&origin)
            .ok()
            .and_then(|u| {
                u.host_str().map(|host| {
                    matches_provider(host, self.provider)
                        && !matches!(host, "animevietsub.sale" | "animevietsub.li")
                })
            })
            .unwrap_or(false)
        {
            return false;
        }
        *self.current.write().await = origin.clone();
        let path = self.data_dir.join("domain-cache.json");
        let mut cache = std::fs::read(&path)
            .ok()
            .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
            .filter(Value::is_object)
            .unwrap_or(json!({}));
        cache[self.provider] =
            json!({"baseUrl":origin,"verifiedAt":chrono::Utc::now().to_rfc3339()});
        if let Ok(bytes) = serde_json::to_vec_pretty(&cache) {
            let _ = std::fs::create_dir_all(&self.data_dir);
            let tmp = self
                .data_dir
                .join(format!("domain-cache.{}.tmp", std::process::id()));
            if std::fs::write(&tmp, bytes).is_ok() {
                let _ = std::fs::rename(tmp, path);
            }
        }
        true
    }
    pub async fn discover(&self, transport: &Transport, force: bool) -> Value {
        if self.manual {
            return json!({"baseUrl":self.base_url().await,"source":"manual","verified":false});
        }
        if !force
            && self
                .verified_at
                .is_some_and(|at| chrono::Utc::now().signed_duration_since(at).num_hours() < 24)
        {
            return json!({"baseUrl":self.base_url().await,"source":"verified","verified":true});
        }
        let cooldown_path = self.data_dir.join("probe-cooldown.json");
        let mut cooldown = std::fs::read(&cooldown_path)
            .ok()
            .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
            .filter(Value::is_object)
            .unwrap_or(json!({}));
        let failed_at = cooldown[self.provider].as_i64().unwrap_or(0);
        if !force
            && chrono::Utc::now()
                .timestamp_millis()
                .saturating_sub(failed_at)
                < 60 * 60 * 1000
        {
            return json!({"baseUrl":self.base_url().await,"source":"cached","verified":false,"cooldown":true});
        }
        let candidates = self.candidates().await;
        // Try current origin first. Fan-out is bounded and is only paid on failure.
        for wave in [candidates[..1].to_vec(), candidates[1..].to_vec()] {
            let results: Vec<_> = stream::iter(wave.into_iter().map(|candidate| async move {
                let result = transport
                    .get(
                        &format!("{candidate}/"),
                        Default::default(),
                        Duration::ZERO,
                        Duration::from_millis(1500),
                        0,
                    )
                    .await;
                result.ok().filter(|d| verify_for(&d.body, self.provider))
            }))
            .buffered(4)
            .collect()
            .await;
            for doc in results.into_iter().flatten() {
                if self.remember(&doc.final_url, &doc.body).await {
                    if let Some(map) = cooldown.as_object_mut() {
                        map.remove(self.provider);
                    }
                    let _ = std::fs::write(&cooldown_path, cooldown.to_string());
                    return json!({"baseUrl":self.base_url().await,"source":"verified","verified":true});
                }
            }
        }
        cooldown[self.provider] = json!(chrono::Utc::now().timestamp_millis());
        let _ = std::fs::create_dir_all(&self.data_dir);
        let _ = std::fs::write(cooldown_path, cooldown.to_string());
        json!({"baseUrl":self.base_url().await,"source":"seed","verified":false})
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn identity_and_overrides() {
        assert!(matches_label("cdn.animevietsub.site"));
        assert!(!matches_label("animevietsub.attacker.example"));
        assert_eq!(
            normalize(" https://animevietsub.site/phim/x/ ")
                .ok()
                .as_deref(),
            Some("https://animevietsub.site")
        );
        assert!(normalize("http://animevietsub.site").is_err());
        assert!(normalize("http://127.0.0.1:1234/").is_ok());
        assert!(normalize("https://user:pass@animevietsub.site").is_err());
    }
    #[test]
    fn reject_lookalike_content() {
        assert!(!verify_html("TPost /phim/"));
        let valid = format!("TPost /phim/ {}", "x".repeat(2100));
        assert!(verify_html(&valid));
        assert!(!verify_html(&format!("{valid} domain for sale")));
    }
    #[tokio::test]
    async fn fresh_discovery_can_verify_current_zone_without_trusting_it_as_an_override() {
        let data = tempfile::tempdir().unwrap();
        let domains = Domains::new(&json!({}), data.path().to_owned()).unwrap();
        let candidates = domains.candidates().await;
        assert!(
            candidates
                .iter()
                .any(|origin| origin == "https://animevietsub.zone")
        );
        assert!(!domains.is_manual());
        assert!(
            !domains
                .remember("https://animevietsub.zone/", "TPost /phim/")
                .await
        );
        assert!(!data.path().join("domain-cache.json").exists());
        let valid = format!("TPost /phim/ {}", "x".repeat(2100));
        assert!(domains.remember("https://animevietsub.zone/", &valid).await);
        let restored = Domains::new(&json!({}), data.path().to_owned()).unwrap();
        assert_eq!(restored.base_url().await, "https://animevietsub.zone");
    }
}
