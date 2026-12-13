//! AnimeVietsub identity, explicit override, and independently persisted discovery.
use crate::{
    storage::Storage,
    transport::{Document, ErrorKind, Transport, is_challenge, is_origin_down},
};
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
    verified_at: RwLock<Option<chrono::DateTime<chrono::Utc>>>,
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
    if parts.len() < 2 {
        return false;
    }
    let label = parts[parts.len() - 2].to_ascii_lowercase();
    if provider == "animetvn" {
        // Only the currently verified origin is an automatic discovery target.
        // Historical asset hosts and guessed TLDs are not provider identities.
        return label == "animetvn" && parts[parts.len() - 1].eq_ignore_ascii_case("gay");
    }
    if provider == "animehay" {
        return label.strip_prefix("animehay").is_some_and(|suffix| {
            suffix.bytes().all(|c| c.is_ascii_digit())
                && matches!(
                    parts[parts.len() - 1],
                    "site" | "tv" | "net" | "com" | "xyz"
                )
        });
    }
    label == provider
}
/// The checker advertises origins, never trusted fetch URLs or arbitrary hosts.
pub fn animehay_checker_origins(html: &str) -> Vec<String> {
    let document = scraper::Html::parse_document(html);
    let selector = scraper::Selector::parse("a[href]").expect("constant selector");
    let mut origins = Vec::new();
    for link in document.select(&selector) {
        if let Some(origin) = link
            .value()
            .attr("href")
            .and_then(|raw| normalize(raw).ok())
            && Url::parse(&origin).is_ok_and(|url| {
                url.host_str()
                    .is_some_and(|host| matches_provider(host, "animehay") && host != "animehay.tv")
                    && url.port().is_none()
            })
            && !origins.contains(&origin)
        {
            origins.push(origin);
        }
    }
    origins
}
pub fn verify_for(html: &str, provider: &str) -> bool {
    if provider == "animevietsub" {
        return verify_html(html);
    }
    let lower = html.to_lowercase();
    if provider == "animetvn" {
        let safe_page = html.len() >= 2000
            && !is_challenge(html)
            && !is_origin_down(html)
            && lower.contains("/thong-tin-phim/f")
            && ![
                "domain for sale",
                "buy this domain",
                "sedoparking",
                "afternic",
                "expired domain",
            ]
            .iter()
            .any(|marker| lower.contains(marker));
        if !safe_page {
            return false;
        }
        if lower.contains("animetvn-main-wrapper") && lower.contains("film-list") {
            return true;
        }
        // The current layout uses semantic landmarks and utility classes.
        // Require the provider branding and film links inside the main content,
        // rather than treating any Laravel page as an AnimeTVN catalog.
        let document = scraper::Html::parse_document(html);
        return [
            "meta[name=csrf-token]",
            "header img[alt=AnimeTVN]",
            "main#noi-dung a[href*=\"/thong-tin-phim/f\"]",
        ]
        .iter()
        .all(|selector| {
            document
                .select(&scraper::Selector::parse(selector).expect("constant identity selector"))
                .next()
                .is_some()
        });
    }
    if provider == "animehay" {
        return html.len() >= 2000
            && !is_challenge(html)
            && !is_origin_down(html)
            && lower.contains("animehay")
            && lower.contains("/thong-tin-phim/")
            && (lower.contains("class=\"mc") || lower.contains("aim-hero"));
    }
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
                verified_at: RwLock::new(None),
            });
        }
        let cache = Storage::new(data_dir.clone())
            .read_json("domain-cache.json")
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
                if provider == "animetvn" {
                    "https://animetvn.gay".into()
                } else if provider == "animehay" {
                    "https://animehay17.site".into()
                } else if provider == "anime47" {
                    "https://anime47.best".into()
                } else {
                    "https://animevietsub.site".into()
                }
            })),
            manual: false,
            data_dir,
            verified_at: RwLock::new(verified_at),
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
        if matches!(self.provider, "animehay" | "animetvn") {
            return candidates;
        }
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
        *self.verified_at.write().await = Some(chrono::Utc::now());
        let storage = Storage::new(self.data_dir.clone());
        let mut cache = storage
            .read_json("domain-cache.json")
            .filter(Value::is_object)
            .unwrap_or(json!({}));
        cache[self.provider] =
            json!({"baseUrl":origin,"verifiedAt":chrono::Utc::now().to_rfc3339()});
        let _ = storage.write_json("domain-cache.json", &cache);
        true
    }
    pub async fn discover(&self, transport: &Transport, force: bool) -> Value {
        if self.manual {
            return json!({"baseUrl":self.base_url().await,"source":"manual","verified":false});
        }
        if !force
            && self
                .verified_at
                .read()
                .await
                .is_some_and(|at| chrono::Utc::now().signed_duration_since(at).num_hours() < 24)
        {
            return json!({"baseUrl":self.base_url().await,"source":"verified","verified":true});
        }
        let storage = Storage::new(self.data_dir.clone());
        let mut cooldown = storage
            .read_json("probe-cooldown.json")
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
        let mut candidates = self.candidates().await;
        if self.provider == "animehay"
            && let Ok(checker) = transport
                .get(
                    "https://animehay.tv/",
                    reqwest::header::HeaderMap::new(),
                    Duration::from_secs(3600),
                    Duration::from_secs(8),
                    0,
                )
                .await
        {
            for origin in animehay_checker_origins(&checker.body) {
                if !candidates.contains(&origin) {
                    candidates.push(origin);
                }
            }
        }
        let mut diagnostics = Vec::new();
        // Prefer the current origin. Other candidates are bounded to four
        // in flight, but the first content-verified origin can return without
        // waiting for stale/parked domains. A 1.5s total-body deadline can reject
        // healthy cross-region origins during cold DNS/TLS negotiation.
        for wave in [candidates[..1].to_vec(), candidates[1..].to_vec()] {
            let probes = stream::iter(
                wave.into_iter()
                    .map(|candidate| probe_origin(transport, self.provider, candidate)),
            )
            .buffer_unordered(4);
            tokio::pin!(probes);
            while let Some((doc, diagnostic)) = probes.next().await {
                diagnostics.push(diagnostic);
                if let Some(doc) = doc
                    && self.remember(&doc.final_url, &doc.body).await
                {
                    if let Some(map) = cooldown.as_object_mut() {
                        map.remove(self.provider);
                    }
                    let _ = storage.write_json("probe-cooldown.json", &cooldown);
                    return json!({"baseUrl":self.base_url().await,"source":"verified",
                        "verified":true,"probes":diagnostics});
                }
            }
        }
        cooldown[self.provider] = json!(chrono::Utc::now().timestamp_millis());
        let _ = storage.write_json("probe-cooldown.json", &cooldown);
        json!({"baseUrl":self.base_url().await,"source":"seed","verified":false,"probes":diagnostics})
    }
}
async fn probe_origin(
    transport: &Transport,
    provider: &str,
    candidate: String,
) -> (Option<Document>, Value) {
    let started = tokio::time::Instant::now();
    let result = transport
        .get(
            &format!("{candidate}/"),
            Default::default(),
            Duration::ZERO,
            Duration::from_secs(5),
            0,
        )
        .await;
    // Only public candidate origins and static error categories
    // are diagnostic data; never return bodies, credentials,
    // redirect paths or a transport's raw URL-bearing error.
    let (outcome, status) = match &result {
        Ok(doc) if verify_for(&doc.body, provider) => ("content_verified", Some(doc.status)),
        Ok(doc) => ("content_rejected", Some(doc.status)),
        Err(error) => (
            match error.kind {
                ErrorKind::Cancelled => "cancelled",
                ErrorKind::Timeout => "timeout",
                ErrorKind::Blocked => "blocked",
                ErrorKind::Network => "network",
                ErrorKind::Http => "http",
            },
            None,
        ),
    };
    let diagnostic = json!({"origin": candidate, "outcome": outcome,
        "httpStatus": status, "elapsedMs": started.elapsed().as_millis() as u64});
    (
        result.ok().filter(|doc| verify_for(&doc.body, provider)),
        diagnostic,
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn discovery_allows_cold_origin_response_and_sanitizes_probe_diagnostics() {
        use tokio::{
            io::{AsyncReadExt, AsyncWriteExt},
            net::TcpListener,
        };
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", listener.local_addr().unwrap());
        let server = tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut request = [0u8; 4096];
            assert!(stream.read(&mut request).await.unwrap() > 0);
            tokio::time::sleep(Duration::from_millis(1700)).await;
            let body = format!("TPost /phim/ private-body-marker {}", "x".repeat(2100));
            stream
                .write_all(
                    format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                        body.len(),
                        body
                    )
                    .as_bytes(),
                )
                .await
                .unwrap();
        });
        let transport = Transport::new(tokio_util::sync::CancellationToken::new()).unwrap();
        let (document, diagnostic) = probe_origin(&transport, "animevietsub", origin.clone()).await;
        assert!(document.is_some());
        assert_eq!(diagnostic["origin"], origin);
        assert_eq!(diagnostic["outcome"], "content_verified");
        assert_eq!(diagnostic["httpStatus"], 200);
        assert!(diagnostic["elapsedMs"].as_u64().unwrap() >= 1700);
        assert!(!diagnostic.to_string().contains("private-body-marker"));
        server.await.unwrap();
    }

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
    #[test]
    fn animetvn_identity_requires_the_verified_host_and_distinctive_markup() {
        for host in ["animetvn.gay", "www.animetvn.gay", "ANIMETVN.GAY."] {
            assert!(matches_provider(host, "animetvn"));
        }
        for host in [
            "animetvn",
            "animetvn.gay.attacker.example",
            "notanimetvn.gay",
            "animetvn.com",
            "photos.animetvn.com",
        ] {
            assert!(!matches_provider(host, "animetvn"));
        }
        let valid = format!(
            "<div class=\"animetvn-main-wrapper\"><ul class=\"film-list\"><a href=\"/thong-tin-phim/f123-anime.html\">Anime</a></ul></div>{}",
            "x".repeat(2100)
        );
        assert!(verify_for(&valid, "animetvn"));
        assert!(!verify_for(
            &valid.replace("film-list", "empty"),
            "animetvn"
        ));
        assert!(!verify_for(
            &valid.replace("animetvn-main-wrapper", "other"),
            "animetvn"
        ));
        assert!(!verify_for(&format!("{valid} domain for sale"), "animetvn"));
        assert!(!verify_for(
            "AnimeTVN /thong-tin-phim/f123-anime.html",
            "animetvn"
        ));
    }
    #[test]
    fn animetvn_identity_accepts_current_layout_without_legacy_classes() {
        let valid = format!(
            r#"<!doctype html><html><head><meta name="csrf-token" content="synthetic"></head>
            <body><header><a aria-label="AnimeTVN trang chủ"><img src="/images/logo.svg" alt="AnimeTVN"></a></header>
            <main id="noi-dung"><a href="/thong-tin-phim/f123-anime.html">Anime</a></main></body></html>{}"#,
            "x".repeat(2100)
        );
        assert!(verify_for(&valid, "animetvn"));
        for rejected in [
            valid.replace("id=\"noi-dung\"", "id=\"other\""),
            valid.replace("csrf-token", "other"),
            valid.replace("alt=\"AnimeTVN\"", "alt=\"Other\""),
            valid.replace("/thong-tin-phim/f123-anime.html", "/other"),
            format!("{valid} domain for sale"),
        ] {
            assert!(!verify_for(&rejected, "animetvn"));
        }
    }
    #[tokio::test]
    async fn animetvn_discovery_uses_only_verified_seed_or_an_explicit_override() {
        let data = tempfile::tempdir().unwrap();
        let domains =
            Domains::for_provider("animetvn", &json!({}), data.path().to_owned()).unwrap();
        assert_eq!(domains.base_url().await, "https://animetvn.gay");
        assert_eq!(domains.candidates().await, vec!["https://animetvn.gay"]);
        assert!(!domains.is_manual());
        let valid = format!(
            "animetvn-main-wrapper film-list /thong-tin-phim/f123-anime.html {}",
            "x".repeat(2100)
        );
        assert!(!domains.remember("https://animetvn.com/", &valid).await);
        assert!(
            !domains
                .remember("https://animetvn.gay.attacker.example/", &valid)
                .await
        );
        assert!(domains.remember("https://animetvn.gay/", &valid).await);
        let restored =
            Domains::for_provider("animetvn", &json!({}), data.path().to_owned()).unwrap();
        assert_eq!(restored.candidates().await, vec!["https://animetvn.gay"]);
        let manual = Domains::for_provider(
            "animetvn",
            &json!({"providerDomains":{"animetvn":"http://127.0.0.1:1234/path"}}),
            data.path().to_owned(),
        )
        .unwrap();
        assert!(manual.is_manual());
        assert_eq!(manual.candidates().await, vec!["http://127.0.0.1:1234"]);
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
        let transport = Transport::new(tokio_util::sync::CancellationToken::new()).unwrap();
        let fresh = domains.discover(&transport, false).await;
        assert_eq!(fresh["verified"], true);
        assert_eq!(fresh["baseUrl"], "https://animevietsub.zone");
        assert!(fresh.get("probes").is_none());
        let restored = Domains::new(&json!({}), data.path().to_owned()).unwrap();
        assert_eq!(restored.base_url().await, "https://animevietsub.zone");
    }
}
