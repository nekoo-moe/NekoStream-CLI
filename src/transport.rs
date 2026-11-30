//! Shared bounded HTTP transport. A reservation is made under one lock before
//! sleeping, so simultaneous callers cannot spend the same per-host time slot.
use reqwest::{
    Client, Method,
    cookie::{CookieStore, Jar},
    header::{HeaderMap, HeaderValue},
};
use std::{
    collections::HashMap,
    hash::{Hash, Hasher},
    sync::{Arc, RwLock},
    time::Duration,
};
use tokio::{
    sync::{Mutex, Semaphore},
    time::{Instant, sleep_until},
};
use tokio_util::sync::CancellationToken;

pub const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0.0.0 Safari/537.36";

/// An explicitly shared cookie store for providers with server-issued sessions.
/// Resetting it also resets both the read and no-redirect mutation clients.
#[derive(Default)]
pub struct SessionCookies {
    inner: RwLock<Jar>,
}
impl SessionCookies {
    pub fn clear(&self) {
        *self
            .inner
            .write()
            .unwrap_or_else(|error| error.into_inner()) = Jar::default();
    }
    pub fn add_cookie_str(&self, cookie: &str, url: &url::Url) {
        self.inner
            .read()
            .unwrap_or_else(|error| error.into_inner())
            .add_cookie_str(cookie, url);
    }
}
impl CookieStore for SessionCookies {
    fn set_cookies(&self, headers: &mut dyn Iterator<Item = &HeaderValue>, url: &url::Url) {
        self.inner
            .read()
            .unwrap_or_else(|error| error.into_inner())
            .set_cookies(headers, url);
    }
    fn cookies(&self, url: &url::Url) -> Option<HeaderValue> {
        self.inner
            .read()
            .unwrap_or_else(|error| error.into_inner())
            .cookies(url)
    }
}
#[derive(Clone, Debug)]
pub struct Document {
    pub body: String,
    pub final_url: String,
    pub status: u16,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ErrorKind {
    Cancelled,
    Timeout,
    Blocked,
    Network,
    Http,
}
#[derive(Clone, Debug)]
pub struct TransportError {
    pub kind: ErrorKind,
    pub message: String,
}
impl std::fmt::Display for TransportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}
impl std::error::Error for TransportError {}
impl TransportError {
    fn new(kind: ErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
        }
    }
}

#[derive(Clone)]
pub struct Transport {
    client: Client,
    mutation_client: Client,
    cookies: Option<Arc<SessionCookies>>,
    scheduler: Arc<Mutex<HashMap<String, Instant>>>,
    cache: Arc<Mutex<HashMap<u64, (Instant, Document)>>>,
    flights: Arc<Mutex<HashMap<u64, Arc<Mutex<()>>>>>,
    permits: Arc<Semaphore>,
    spacing: Duration,
    pub cancel: CancellationToken,
}
impl Transport {
    pub fn new(cancel: CancellationToken) -> Result<Self, String> {
        Self::with_spacing(cancel, Duration::from_millis(350))
    }
    pub fn with_spacing(cancel: CancellationToken, spacing: Duration) -> Result<Self, String> {
        Self::build(cancel, spacing, None)
    }
    pub fn with_cookies(
        cancel: CancellationToken,
        cookies: Arc<SessionCookies>,
    ) -> Result<Self, String> {
        Self::build(cancel, Duration::from_millis(350), Some(cookies))
    }
    fn build(
        cancel: CancellationToken,
        spacing: Duration,
        cookies: Option<Arc<SessionCookies>>,
    ) -> Result<Self, String> {
        let builder = || {
            let client = Client::builder()
                .user_agent(USER_AGENT)
                .connect_timeout(Duration::from_secs(8))
                .timeout(Duration::from_secs(25))
                .pool_max_idle_per_host(4);
            if let Some(cookies) = cookies.as_ref() {
                client.cookie_provider(cookies.clone())
            } else {
                client
            }
        };
        let scoped_redirects = cookies.is_some();
        let client = builder()
            .redirect(reqwest::redirect::Policy::custom(move |attempt| {
                if attempt.previous().len() >= 8 {
                    return attempt.error("quá nhiều chuyển hướng");
                }
                if attempt.previous().last().is_some_and(|previous| {
                    previous.scheme() == "https" && attempt.url().scheme() != "https"
                }) {
                    return attempt.error("từ chối chuyển hướng HTTPS xuống HTTP");
                }
                // Cookie jars do not isolate ports. Check before dispatch so a
                // session cannot reach a redirect target on another origin.
                if scoped_redirects
                    && attempt
                        .previous()
                        .first()
                        .is_some_and(|initial| initial.origin() != attempt.url().origin())
                {
                    return attempt.error("từ chối chuyển hướng khác origin cho phiên cookie");
                }
                attempt.follow()
            }))
            .build()
            .map_err(|e| e.to_string())?;
        // Provider mutations can carry account credentials in their JSON body.
        // Never replay that body to a redirect target, even for HTTP 307/308.
        let mutation_client = builder()
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|e| e.to_string())?;
        Ok(Self {
            client,
            mutation_client,
            cookies,
            scheduler: Arc::default(),
            cache: Arc::default(),
            flights: Arc::default(),
            permits: Arc::new(Semaphore::new(4)),
            spacing,
            cancel,
        })
    }
    pub async fn clear_cache(&self) {
        self.cache.lock().await.clear();
    }
    pub async fn wait_host(&self, url: &str) -> Result<(), TransportError> {
        let parsed = url::Url::parse(url)
            .map_err(|e| TransportError::new(ErrorKind::Network, e.to_string()))?;
        if !matches!(parsed.scheme(), "http" | "https") {
            return Err(TransportError::new(
                ErrorKind::Network,
                "chỉ hỗ trợ HTTP(S)",
            ));
        }
        let host = parsed
            .host_str()
            .ok_or_else(|| TransportError::new(ErrorKind::Network, "URL không có host"))?
            .to_owned();
        let slot = {
            let mut schedule = self.scheduler.lock().await;
            let now = Instant::now();
            if schedule.len() > 512 {
                schedule.retain(|_, time| *time > now);
            }
            let slot = schedule.get(&host).copied().unwrap_or(now).max(now);
            schedule.insert(host, slot + self.spacing);
            slot
        };
        tokio::select! { biased; _=self.cancel.cancelled()=>Err(TransportError::new(ErrorKind::Cancelled,"đã hủy yêu cầu")), _=sleep_until(slot)=>Ok(()) }
    }
    fn key(&self, url: &str, headers: &HeaderMap) -> u64 {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        url.hash(&mut h);
        for (k, v) in headers {
            k.as_str().hash(&mut h);
            v.as_bytes().hash(&mut h);
        }
        if let Some(cookies) = self.cookies.as_ref()
            && let Ok(parsed) = url::Url::parse(url)
            && let Some(value) = cookies.cookies(&parsed)
        {
            value.as_bytes().hash(&mut h);
        }
        h.finish()
    }
    async fn cached(&self, key: u64) -> Option<Document> {
        self.cache
            .lock()
            .await
            .get(&key)
            .filter(|(expiry, _)| *expiry > Instant::now())
            .map(|(_, doc)| doc.clone())
    }
    pub async fn get(
        &self,
        url: &str,
        headers: HeaderMap,
        ttl: Duration,
        timeout: Duration,
        retries: u32,
    ) -> Result<Document, TransportError> {
        if ttl.is_zero() {
            return self
                .request(Method::GET, url, headers, None, timeout, retries)
                .await;
        }
        let key = self.key(url, &headers);
        if let Some(doc) = self.cached(key).await {
            return Ok(doc);
        }
        let flight = {
            let mut flights = self.flights.lock().await;
            if flights.len() > 512 {
                flights.retain(|_, lock| Arc::strong_count(lock) > 1);
            }
            flights.entry(key).or_default().clone()
        };
        let _guard = tokio::select! {biased;_=self.cancel.cancelled()=>return Err(TransportError::new(ErrorKind::Cancelled,"đã hủy yêu cầu")),guard=flight.lock()=>guard};
        if let Some(doc) = self.cached(key).await {
            return Ok(doc);
        }
        let doc = self
            .request(Method::GET, url, headers, None, timeout, retries)
            .await?;
        if !is_challenge(&doc.body) && !is_origin_down(&doc.body) {
            let mut cache = self.cache.lock().await;
            if cache.len() >= 256 {
                let now = Instant::now();
                cache.retain(|_, (expiry, _)| *expiry > now);
                if cache.len() >= 256 {
                    cache.clear();
                }
            }
            cache.insert(key, (Instant::now() + ttl, doc.clone()));
        }
        Ok(doc)
    }
    pub async fn post_form(
        &self,
        url: &str,
        headers: HeaderMap,
        body: String,
        timeout: Duration,
    ) -> Result<Document, TransportError> {
        self.request(Method::POST, url, headers, Some(body), timeout, 0)
            .await
    }
    fn mutation_transport(&self) -> Self {
        // Cloning keeps the same cancellation, concurrency and host reservations.
        Self {
            client: self.mutation_client.clone(),
            ..self.clone()
        }
    }
    /// Some providers expose account writes as GET requests. Do not redirect
    /// or replay those writes; an uncertain result must be checked separately.
    pub async fn get_no_redirect(
        &self,
        url: &str,
        headers: HeaderMap,
        timeout: Duration,
    ) -> Result<Document, TransportError> {
        self.mutation_transport()
            .request(Method::GET, url, headers, None, timeout, 0)
            .await
    }
    /// Send provider JSON without following redirects or retrying a mutation.
    pub async fn post_json_no_redirect(
        &self,
        url: &str,
        headers: HeaderMap,
        body: String,
        timeout: Duration,
    ) -> Result<Document, TransportError> {
        self.mutation_transport()
            .request(Method::POST, url, headers, Some(body), timeout, 0)
            .await
    }
    /// Send a provider JSON deletion without caching, redirects or retries.
    pub async fn delete_json(
        &self,
        url: &str,
        headers: HeaderMap,
        body: String,
        timeout: Duration,
    ) -> Result<Document, TransportError> {
        self.mutation_transport()
            .request(Method::DELETE, url, headers, Some(body), timeout, 0)
            .await
    }
    async fn request(
        &self,
        method: Method,
        url: &str,
        headers: HeaderMap,
        body: Option<String>,
        timeout: Duration,
        retries: u32,
    ) -> Result<Document, TransportError> {
        let mut attempt = 0;
        loop {
            self.wait_host(url).await?;
            let _permit = tokio::select! {biased;_=self.cancel.cancelled()=>return Err(TransportError::new(ErrorKind::Cancelled,"đã hủy yêu cầu")),p=self.permits.acquire()=>p.map_err(|_|TransportError::new(ErrorKind::Cancelled,"transport đã đóng"))?};
            let operation = async {
                let mut request = self
                    .client
                    .request(method.clone(), url)
                    .headers(headers.clone());
                if let Some(data) = &body {
                    request = request.body(data.clone());
                }
                let response = request.send().await.map_err(|e| {
                    TransportError::new(
                        if e.is_timeout() {
                            ErrorKind::Timeout
                        } else {
                            ErrorKind::Network
                        },
                        e.to_string(),
                    )
                })?;
                let status = response.status().as_u16();
                let final_url = response.url().to_string();
                // Bound body reads too, not only response headers.
                if response
                    .content_length()
                    .is_some_and(|n| n > 16 * 1024 * 1024)
                {
                    return Err(TransportError::new(
                        ErrorKind::Http,
                        "phản hồi lớn hơn 16 MiB",
                    ));
                }
                let mut response = response;
                let mut bytes = Vec::new();
                while let Some(chunk) = response
                    .chunk()
                    .await
                    .map_err(|e| TransportError::new(ErrorKind::Network, e.to_string()))?
                {
                    if bytes.len() + chunk.len() > 16 * 1024 * 1024 {
                        return Err(TransportError::new(
                            ErrorKind::Http,
                            "phản hồi lớn hơn 16 MiB",
                        ));
                    }
                    bytes.extend_from_slice(&chunk);
                }
                let text = String::from_utf8_lossy(&bytes).into_owned();
                if status == 403
                    || status == 429
                    || (520..=530).contains(&status)
                    || is_challenge(&text)
                {
                    return Err(TransportError::new(
                        ErrorKind::Blocked,
                        format!("provider chặn HTTP {status}"),
                    ));
                }
                if !(200..300).contains(&status) {
                    return Err(TransportError::new(
                        ErrorKind::Http,
                        format!("HTTP {status}"),
                    ));
                }
                if is_origin_down(&text) {
                    return Err(TransportError::new(
                        ErrorKind::Http,
                        "provider đang lỗi origin server",
                    ));
                }
                Ok(Document {
                    body: text,
                    final_url,
                    status,
                })
            };
            let result = tokio::select! {biased;_=self.cancel.cancelled()=>Err(TransportError::new(ErrorKind::Cancelled,"đã hủy yêu cầu")),result=tokio::time::timeout(timeout,operation)=>result.unwrap_or_else(|_|Err(TransportError::new(ErrorKind::Timeout,"yêu cầu quá thời gian")))};
            drop(_permit);
            let retry = result
                .as_ref()
                .err()
                .is_some_and(|e| matches!(e.kind, ErrorKind::Timeout | ErrorKind::Network));
            if !retry || attempt >= retries {
                return result;
            }
            let delay = Duration::from_millis(500_u64.saturating_mul(1_u64 << attempt.min(4)));
            tokio::select! {biased;_=self.cancel.cancelled()=>return Err(TransportError::new(ErrorKind::Cancelled,"đã hủy yêu cầu")),_=tokio::time::sleep(delay)=>{}}
            attempt += 1;
        }
    }
}
pub fn is_challenge(html: &str) -> bool {
    let s = html.to_lowercase();
    [
        "_cf_chl_opt",
        "cf-browser-verification",
        "cf-chl-widget",
        "checking your browser",
        "just a moment...",
        // Cloudflare also adds /challenge-platform/scripts/jsd/main.js to
        // ordinary successful pages. Only an actual challenge orchestration
        // URL should force browser fallback or keep its readiness loop waiting.
        "/orchestrate/chl_page/",
    ]
    .iter()
    .any(|m| s.contains(m))
        // AVS sometimes returns an HTTP 200 JavaScript-only redirect shell.
        // It is not a successful empty result: Chromium must execute the
        // Rocket Loader redirect before parsers receive the actual document.
        || (html.len() < 8192
            && s.contains("cloudflare-static/rocket-loader")
            && (s.contains("window.location.href") || s.contains("location.replace(")))
}

pub fn is_origin_down(html: &str) -> bool {
    let s = html.to_lowercase();
    [
        "lỗi server 5xx",
        "origin is unreachable",
        "web server is down",
        "error code 521",
        "error code 522",
        "error code 523",
    ]
    .iter()
    .any(|m| s.contains(m))
}

#[cfg(test)]
mod challenge_tests {
    use super::is_challenge;
    #[test]
    fn cloudflare_js_detection_is_not_a_challenge_document() {
        assert!(!is_challenge(
            "<html><title>Anime47</title><div id='q-app'></div><script src='/cdn-cgi/challenge-platform/scripts/jsd/main.js'></script></html>"
        ));
        assert!(is_challenge(
            "<html><script>window._cf_chl_opt={}</script></html>"
        ));
        assert!(is_challenge(
            "<html><script src='/cdn-cgi/challenge-platform/h/g/orchestrate/chl_page/v1'></script></html>"
        ));
        assert!(is_challenge("<html><title>Just a moment...</title></html>"));
        assert!(is_challenge(
            "<html><title></title><div></div></html><script>window.location.href='/tim-kiem/dandadan/'</script><script src='/cdn-cgi/scripts/7d0fa10a/cloudflare-static/rocket-loader.min.js'></script>"
        ));
    }
}
