//! AnimeVietsub orchestration. Parsers and search ranking are the recorded Rust
//! units; network/browser state remains owned by this client for reuse.
use crate::{
    browser::BrowserPool,
    domains::Domains,
    parsers::parse_value,
    transport::{Document, ErrorKind, Transport, USER_AGENT},
};
use reqwest::header::{HeaderMap, HeaderName, HeaderValue};
use serde_json::{Value, json};
use std::{collections::HashSet, path::PathBuf, sync::Arc, time::Duration};
use tokio::sync::{Mutex, RwLock};
use tokio_util::sync::CancellationToken;
use url::Url;
pub struct AvsClient {
    pub(crate) transport: Transport,
    pub(crate) domains: Domains,
    pub(crate) browser: BrowserPool,
    pub(crate) session: RwLock<Option<Value>>,
    blocked: Mutex<HashSet<String>>,
    documents: Mutex<std::collections::HashMap<String, (tokio::time::Instant, Document)>>,
    flights: Mutex<std::collections::HashMap<String, Arc<Mutex<()>>>>,
    pub(crate) follow_updates: Mutex<()>,
    pub cancel: CancellationToken,
}
impl AvsClient {
    pub fn new(settings: Value, session: Option<Value>, data_dir: PathBuf) -> Result<Self, String> {
        let cancel = CancellationToken::new();
        Ok(Self {
            transport: Transport::new(cancel.clone())?,
            domains: Domains::new(&settings, data_dir.clone())?,
            browser: BrowserPool::new(data_dir, cancel.clone()),
            session: RwLock::new(session),
            blocked: Mutex::new(HashSet::from(["animevietsub.bz".into()])),
            documents: Mutex::default(),
            flights: Mutex::default(),
            follow_updates: Mutex::new(()),
            cancel,
        })
    }
    pub async fn base_url(&self) -> String {
        self.domains.base_url().await
    }
    pub async fn shutdown(&self) {
        self.cancel.cancel();
        self.browser.shutdown().await;
    }
    pub async fn set_session(&self, session: Option<Value>) {
        *self.session.write().await = session;
        self.transport.clear_cache().await;
        self.documents.lock().await.clear();
        self.browser.shutdown().await;
    }
    pub async fn discover(&self, force: bool) -> Value {
        self.domains.discover(&self.transport, force).await
    }
    pub(crate) async fn headers(&self, url: &str) -> Result<HeaderMap, String> {
        let mut h = HeaderMap::new();
        h.insert(
            "accept",
            HeaderValue::from_static(
                "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8",
            ),
        );
        h.insert(
            "accept-language",
            HeaderValue::from_static("vi-VN,vi;q=0.9,en-US;q=0.8,en;q=0.7"),
        );
        h.insert(
            "referer",
            HeaderValue::from_str(&format!("{}/", self.base_url().await))
                .map_err(|e| e.to_string())?,
        );
        let url = Url::parse(url).map_err(|e| e.to_string())?;
        let host = url.host_str().unwrap_or("");
        let now = chrono::Utc::now().timestamp() as f64;
        if let Some(cookies) = self
            .session
            .read()
            .await
            .as_ref()
            .and_then(|s| s["cookies"].as_array())
        {
            let cookie = cookies
                .iter()
                .filter(|c| {
                    let domain = c["domain"].as_str().unwrap_or("").trim_start_matches('.');
                    let path = c["path"].as_str().unwrap_or("/");
                    let domain_ok = if c["domain"].as_str().is_some_and(|d| d.starts_with('.')) {
                        host == domain || host.ends_with(&format!(".{domain}"))
                    } else {
                        host == domain
                    };
                    let request_path = url.path();
                    let path_ok = request_path == path
                        || (request_path.starts_with(path)
                            && (path.ends_with('/')
                                || request_path.as_bytes().get(path.len()) == Some(&b'/')));
                    domain_ok
                        && path_ok
                        && (!c["secure"].as_bool().unwrap_or(false) || url.scheme() == "https")
                        && c["expirationDate"]
                            .as_f64()
                            .is_none_or(|t| t <= 0.0 || t > now)
                })
                .filter_map(|c| Some(format!("{}={}", c["name"].as_str()?, c["value"].as_str()?)))
                .collect::<Vec<_>>()
                .join("; ");
            if !cookie.is_empty() {
                h.insert(
                    "cookie",
                    HeaderValue::from_str(&cookie).map_err(|e| e.to_string())?,
                );
            }
        }
        Ok(h)
    }
    async fn fetch_one(&self, url: &str, ttl: Duration) -> Result<Document, String> {
        let host = Url::parse(url)
            .map_err(|e| e.to_string())?
            .host_str()
            .unwrap_or("")
            .to_owned();
        if !self.blocked.lock().await.contains(&host) {
            match self
                .transport
                .get(
                    url,
                    self.headers(url).await?,
                    ttl,
                    Duration::from_secs(if self.domains.is_manual() { 20 } else { 3 }),
                    0,
                )
                .await
            {
                Ok(doc) => return Ok(doc),
                Err(e) if e.kind == ErrorKind::Cancelled => return Err(e.to_string()),
                Err(e) if e.kind == ErrorKind::Blocked => {
                    self.blocked.lock().await.insert(host);
                }
                Err(e) => return Err(e.to_string()),
            }
        }
        self.transport
            .wait_host(url)
            .await
            .map_err(|e| e.to_string())?;
        let session = self.session.read().await.clone();
        self.browser
            .fetch(url, session.as_ref(), Duration::from_secs(35))
            .await
    }
    pub(crate) async fn html(&self, url: &str) -> Result<Document, String> {
        if let Some((_, doc)) = self
            .documents
            .lock()
            .await
            .get(url)
            .filter(|(at, _)| at.elapsed() < Duration::from_secs(45))
            .cloned()
        {
            return Ok(doc);
        }
        let flight = {
            let mut flights = self.flights.lock().await;
            if flights.len() > 128 {
                flights.retain(|_, lock| Arc::strong_count(lock) > 1);
            }
            flights.entry(url.into()).or_default().clone()
        };
        let _guard = tokio::select! {_=self.cancel.cancelled()=>return Err("đã hủy yêu cầu".into()),guard=flight.lock()=>guard};
        if let Some((_, doc)) = self
            .documents
            .lock()
            .await
            .get(url)
            .filter(|(at, _)| at.elapsed() < Duration::from_secs(45))
            .cloned()
        {
            return Ok(doc);
        }
        let mut last = String::new();
        let deadline = tokio::time::Instant::now() + Duration::from_secs(45);
        for candidate in self.domains.candidates().await {
            let original = Url::parse(url).map_err(|e| e.to_string())?;
            let current = self.base_url().await;
            let request = if candidate == current {
                url.to_owned()
            } else {
                format!(
                    "{candidate}{}{}",
                    original.path(),
                    original
                        .query()
                        .map(|q| format!("?{q}"))
                        .unwrap_or_default()
                )
            };
            if tokio::time::Instant::now() >= deadline {
                break;
            }
            match tokio::time::timeout_at(
                deadline,
                self.fetch_one(&request, Duration::from_secs(45)),
            )
            .await
            .unwrap_or_else(|_| Err("yêu cầu provider quá thời gian tổng (45 giây)".into()))
            {
                Ok(doc) => {
                    if candidate != current && !crate::domains::verify_html(&doc.body) {
                        last = "domain thay thế không khớp chữ ký provider".into();
                        continue;
                    }
                    self.domains.remember(&doc.final_url, &doc.body).await;
                    let mut documents = self.documents.lock().await;
                    if documents.len() > 128 {
                        documents.clear();
                    }
                    documents.insert(url.into(), (tokio::time::Instant::now(), doc.clone()));
                    return Ok(doc);
                }
                Err(e) => {
                    if self.cancel.is_cancelled() {
                        return Err(e);
                    }
                    last = e;
                }
            }
            if self.domains.is_manual() {
                break;
            }
        }
        Err(last)
    }
    /// Account state must bypass both HTML and transport caches.
    pub(crate) async fn fresh_account_html(&self, url: &str) -> Result<Document, String> {
        let original = Url::parse(url).map_err(|e| e.to_string())?;
        let deadline = tokio::time::Instant::now() + Duration::from_secs(45);
        let current = self.base_url().await;
        let mut last = String::new();
        for candidate in self.domains.candidates().await {
            let request = format!(
                "{candidate}{}{}",
                original.path(),
                original
                    .query()
                    .map(|q| format!("?{q}"))
                    .unwrap_or_default()
            );
            let result =
                tokio::time::timeout_at(deadline, self.fetch_one(&request, Duration::ZERO))
                    .await
                    .unwrap_or_else(
                        |_| Err("yêu cầu provider quá thời gian tổng (45 giây)".into()),
                    );
            match result {
                Ok(doc) => {
                    let final_origin = Url::parse(&doc.final_url).map_err(|e| e.to_string())?;
                    let same_origin = final_origin.origin()
                        == Url::parse(&candidate).map_err(|e| e.to_string())?.origin();
                    if !same_origin
                        && (self.domains.is_manual()
                            || !final_origin
                                .host_str()
                                .is_some_and(crate::domains::matches_label))
                    {
                        return Err("AnimeVietsub: chuyển hướng sang domain ngoài provider".into());
                    }
                    if candidate != current && !crate::domains::verify_html(&doc.body) {
                        last = "domain thay thế không khớp chữ ký provider".into();
                        continue;
                    }
                    self.domains.remember(&doc.final_url, &doc.body).await;
                    return Ok(doc);
                }
                Err(error) => {
                    if self.cancel.is_cancelled() {
                        return Err(error);
                    }
                    last = error;
                }
            }
            if self.domains.is_manual() || tokio::time::Instant::now() >= deadline {
                break;
            }
        }
        Err(last)
    }
    pub(crate) async fn clear_account_cache(&self) {
        self.documents.lock().await.clear();
        self.transport.clear_cache().await;
    }
    pub(crate) async fn account_uses_browser(&self, base: &str) -> bool {
        let host = Url::parse(base)
            .ok()
            .and_then(|url| url.host_str().map(str::to_owned));
        if let Some(host) = host {
            self.blocked.lock().await.contains(&host)
        } else {
            false
        }
    }
    async fn cards(&self, url: &str) -> Result<Value, String> {
        let doc = self.html(url).await?;
        Ok(parse_value(
            "cards",
            &doc.body,
            "",
            &self.base_url().await,
            now(),
        ))
    }
    pub async fn home(&self, kind: &str) -> Result<Value, String> {
        self.home_page(kind, 1).await
    }
    pub async fn home_page(&self, kind: &str, page: u32) -> Result<Value, String> {
        let base = self.base_url().await;
        let route = match kind {
            "latest" => "/danh-sach/phim-moi-cap-nhat/",
            "upcoming" => "/danh-sach/phim-sap-chieu/",
            "trending" | "hot" => {
                if page > 1 {
                    "/danh-sach/phim-hot/"
                } else {
                    "/"
                }
            }
            _ => return Err("home hỗ trợ trending/latest/upcoming".into()),
        };
        let url = if page > 1 {
            format!("{base}{route}trang-{page}.html")
        } else {
            format!("{base}{route}")
        };
        let mut cards = self.cards(&url).await?;
        if let Some(v) = cards.as_array_mut() {
            v.truncate(48);
        }
        Ok(cards)
    }
    pub async fn search(&self, query: &str) -> Result<Value, String> {
        let query = crate::parsers::clean_search_query(query);
        if query.is_empty() {
            return Ok(json!([]));
        }
        let base = self.base_url().await;
        let encoded = encode_component(&query);
        let urls = [
            format!("{base}/tim-kiem/{encoded}/"),
            format!("{base}/?s={encoded}"),
        ];
        let mut candidates = Vec::new();
        let mut last_error = None;
        for url in urls {
            match self.cards(&url).await {
                Ok(value) => {
                    if let Some(cards) = value.as_array() {
                        candidates.extend(cards.iter().cloned());
                    }
                    let ranked =
                        crate::ranking::rank_search_results(json!(candidates), json!(query), 24.0)?;
                    if ranked.len() >= 12 {
                        return Ok(json!(ranked));
                    }
                }
                Err(e) => {
                    last_error = Some(e);
                }
            }
        }
        if candidates.is_empty()
            && let Some(e) = last_error
        {
            return Err(e);
        }
        Ok(json!(crate::ranking::rank_search_results(
            json!(candidates),
            json!(query),
            24.0
        )?))
    }
    pub(crate) fn detail_path(base: &str, id: &str) -> Result<String, String> {
        if id.starts_with("http://") || id.starts_with("https://") {
            let u = Url::parse(id).map_err(|e| e.to_string())?;
            let origin = Url::parse(base).map_err(|e| e.to_string())?;
            if u.origin() != origin.origin() {
                return Err("URL anime phải thuộc domain provider đang chọn".into());
            }
            return Ok(id.into());
        }
        if id.contains("..") || id.contains(['?', '#', '\\']) {
            return Err("anime id không hợp lệ".into());
        }
        Ok(format!("{base}/phim/{}/", id.trim_matches('/')))
    }
    pub async fn detail(&self, id: &str) -> Result<Value, String> {
        let base = self.base_url().await;
        let doc = self.html(&Self::detail_path(&base, id)?).await?;
        Ok(parse_value("detail", &doc.body, id, &base, now()))
    }
    pub async fn episodes(&self, id: &str) -> Result<Value, String> {
        let base = self.base_url().await;
        let detail = Self::detail_path(&base, id)?;
        let watch = format!(
            "{}xem-phim.html",
            detail.trim_end_matches('/').to_owned() + "/"
        );
        let html = self
            .html(&watch)
            .await
            .map_err(|_| "không lấy được trang tập phim".to_string());
        let parsed = html
            .ok()
            .map(|d| parse_value("episodes", &d.body, id, &base, now()))
            .unwrap_or(json!([]));
        if parsed.as_array().is_some_and(|v| !v.is_empty()) {
            return Ok(parsed);
        }
        let doc = self.html(&detail).await?;
        Ok(parse_value("episodes", &doc.body, id, &base, now()))
    }
    pub(crate) async fn ajax(&self, url: &str, body: Option<String>) -> Result<Document, String> {
        let mut headers = self.headers(url).await?;
        headers.insert(
            HeaderName::from_static("x-requested-with"),
            HeaderValue::from_static("XMLHttpRequest"),
        );
        if let Some(body) = body {
            headers.insert(
                "content-type",
                HeaderValue::from_static("application/x-www-form-urlencoded"),
            );
            match self
                .transport
                .post_form(url, headers, body.clone(), Duration::from_secs(20))
                .await
            {
                Ok(doc) => Ok(doc),
                Err(e) if e.kind == ErrorKind::Cancelled => Err(e.to_string()),
                Err(_) => {
                    let session = self.session.read().await.clone();
                    self.browser
                        .ajax(&self.base_url().await, url, Some(&body), session.as_ref())
                        .await
                }
            }
        } else {
            match self
                .transport
                .get(url, headers, Duration::ZERO, Duration::from_secs(20), 0)
                .await
            {
                Ok(doc) => Ok(doc),
                Err(e) if e.kind == ErrorKind::Cancelled => Err(e.to_string()),
                Err(_) => {
                    let session = self.session.read().await.clone();
                    self.browser
                        .ajax(&self.base_url().await, url, None, session.as_ref())
                        .await
                }
            }
        }
    }
    pub async fn servers(&self, episode: &str) -> Result<Value, String> {
        // Numeric episode references use AJAX before fetching any HTML. A new
        // installation has no cached provider origin, so discover and verify
        // the current domain before constructing these endpoint URLs. HTML
        // fallback cannot reconstruct an episode's canonical watch-page slug.
        if !self.domains.is_manual() {
            self.domains.discover(&self.transport, false).await;
        }
        let base = self.base_url().await;
        let re = regex::Regex::new(r"-(\d+)(?:\.html)?(?:[/?#]|$)").map_err(|e| e.to_string())?;
        let numeric = if episode.chars().all(|c| c.is_ascii_digit()) && !episode.is_empty() {
            Some(episode.to_owned())
        } else {
            re.captures(episode)
                .and_then(|c| c.get(1).map(|m| m.as_str().to_owned()))
        };
        if let Some(numeric) = numeric {
            if let Ok(doc) = self
                .ajax(
                    &format!("{base}/ajax/player"),
                    Some(format!("episodeId={numeric}&backup=1")),
                )
                .await
                && let Some(servers) = backup_servers(&doc.body, episode, &base)
                && servers.as_array().is_some_and(|v| !v.is_empty())
            {
                return Ok(servers);
            }
            if let Ok(doc) = self
                .ajax(&format!("{base}/ajax/player?v={numeric}"), None)
                .await
                && let Ok(v) = serde_json::from_str::<Value>(&doc.body)
                && let Some(link) = v["link"].as_str()
            {
                return Ok(
                    json!([{"name":server_name(link),"embedUrl":link,"quality":"FHD","type":v["playTech"].as_str().unwrap_or("iframe"),"source":"animevietsub"}]),
                );
            }
        }
        let url = if episode.starts_with("http") {
            let u = Url::parse(episode).map_err(|e| e.to_string())?;
            if u.origin() != Url::parse(&base).map_err(|e| e.to_string())?.origin() {
                return Err("URL tập phim phải thuộc provider đang chọn".into());
            }
            episode.into()
        } else if episode.contains('/') {
            format!(
                "{base}{}",
                if episode.starts_with('/') {
                    episode.into()
                } else {
                    format!("/{episode}")
                }
            )
        } else {
            format!("{base}/xem-phim/{episode}.html")
        };
        let doc = self.html(&url).await?;
        Ok(parse_value("servers", &doc.body, episode, &base, now()))
    }
    pub async fn resolve(&self, server: &Value) -> Result<Value, String> {
        let base = self.base_url().await;
        let mut link = server["embedUrl"]
            .as_str()
            .ok_or("server thiếu embedUrl")?
            .to_owned();
        let quality = server["quality"].as_str().unwrap_or("HD");
        let mut referer = server["referer"]
            .as_str()
            .map(str::to_owned)
            .unwrap_or_else(|| format!("{base}/"));
        let kind = server["type"].as_str().unwrap_or("").to_owned();
        let mut from_api = false;
        if !link.starts_with("http") && !link.starts_with("//") {
            let body = if link.contains("link=") && link.contains("play=") {
                let params: Vec<_> = url::form_urlencoded::parse(link.as_bytes()).collect();
                if let Some((_, r)) = params.iter().find(|(k, _)| k == "referer") {
                    referer = r.to_string()
                }
                format!("{link}&backuplinks=1")
            } else {
                let mut form = url::form_urlencoded::Serializer::new(String::new());
                form.append_pair("link", &link)
                    .append_pair("play", if kind.is_empty() { "api" } else { &kind })
                    .append_pair("id", "0")
                    .append_pair("backuplinks", "1");
                form.finish()
            };
            from_api = true;
            let doc = self
                .ajax(&format!("{base}/ajax/player"), Some(body))
                .await?;
            let data: Value =
                serde_json::from_str(&doc.body).map_err(|e| format!("AJAX player JSON: {e}"))?;
            link = data["link"]
                .as_str()
                .filter(|s| !s.is_empty())
                .ok_or("provider không trả về link phát")?
                .into();
        }
        if link.starts_with("//") {
            link = format!("https:{link}")
        }
        let mut resolved_server = server.clone();
        resolved_server["embedUrl"] = json!(link);
        if from_api || server.get("referer").is_some() {
            resolved_server["referer"] = json!(referer);
        }
        let mut result =
            crate::parsers::stream_value(&resolved_server, &base, USER_AGENT, from_api);
        if result.is_null() {
            let session = self.session.read().await.clone();
            result = self
                .browser
                .extract_stream(
                    resolved_server["embedUrl"]
                        .as_str()
                        .ok_or("server thiếu link")?,
                    session.as_ref(),
                    &base,
                    quality,
                )
                .await?;
        }
        if let Some(local) = self
            .session
            .read()
            .await
            .as_ref()
            .and_then(|s| s.get("localStorageState"))
        {
            result["localStorageState"] = local.clone();
        }
        Ok(result)
    }
    pub async fn schedule(&self) -> Result<Value, String> {
        let base = self.base_url().await;
        let doc = self.html(&format!("{base}/lich-chieu-phim.html")).await?;
        Ok(parse_value("schedule", &doc.body, "", &base, now()))
    }
    pub async fn genres(&self) -> Result<Value, String> {
        let base = self.base_url().await;
        let doc = self.html(&format!("{base}/")).await?;
        let html = scraper::Html::parse_document(&doc.body);
        let selector =
            scraper::Selector::parse("a[href*=\"/the-loai/\"]").map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        let mut seen = HashSet::new();
        for el in html.select(&selector) {
            let href = el.value().attr("href").unwrap_or("");
            let slug = href
                .split("/the-loai/")
                .nth(1)
                .unwrap_or("")
                .trim_matches('/');
            if !slug.is_empty() && !slug.contains('/') && seen.insert(slug.to_owned()) {
                out.push(json!({"slug":slug,"name":el.text().collect::<String>().trim()}));
            }
        }
        Ok(json!(out))
    }
    pub async fn genre(&self, genre: &str, page: u32) -> Result<Value, String> {
        let base = self.base_url().await;
        let key = genre.trim().to_lowercase();
        let slug = match key.as_str() {
            "action" | "hành động" => "hanh-dong",
            "adventure" | "phiêu lưu" => "phieu-luu",
            "comedy" | "hài hước" => "hai-huoc",
            "fantasy" | "huyền ảo" | "phép thuật" => "phep-thuat",
            "romance" | "tình cảm" => "tinh-cam",
            "school" | "học đường" => "truong-hoc",
            "slice of life" | "đời thường" => "doi-thuong",
            "horror" | "kinh dị" => "kinh-di",
            "trinh thám" | "trinh-tham" => "mystery",
            "supernatural" | "siêu nhiên" => "sieu-nhien",
            "sports" | "thể thao" => "the-thao",
            "music" | "âm nhạc" => "am-nhac",
            "cổ trang" => "co-trang",
            "game" | "trò chơi" => "tro-choi",
            "tâm lý" | "tam-ly" => "psychological",
            "suspense" | "hồi hộp" => "hoi-hop",
            "võ thuật" | "vo-thuat" => "martial-arts",
            "historical" | "lịch sử" => "lich-su",
            "military" | "quân đội" => "quan-doi",
            "ma cà rồng" => "vampire",
            "magic" => "ma-thuat",
            _ => &key,
        }
        .replace(' ', "-");
        if slug.contains(['/', '?', '#', '\\']) || slug.contains("..") {
            return Err("genre không hợp lệ".into());
        }
        let url = if page > 1 {
            format!("{base}/the-loai/{slug}/trang-{page}.html")
        } else {
            format!("{base}/the-loai/{slug}/")
        };
        self.cards(&url).await
    }
}
fn encode_component(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    for b in input.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&b) {
            out.push(b as char)
        } else {
            out.push('%');
            out.push(HEX[(b >> 4) as usize] as char);
            out.push(HEX[(b & 15) as usize] as char);
        }
    }
    out
}
pub(crate) fn now() -> f64 {
    chrono::Utc::now().timestamp_millis() as f64
}
fn server_name(link: &str) -> &'static str {
    if link.contains("abyss") || link.contains("hydrax") {
        "HDX"
    } else if link.contains("googleapis") || link.contains("storage.") {
        "DU"
    } else {
        "Server"
    }
}
pub type SharedAvs = Arc<AvsClient>;

/// PHP's backup endpoint returns numeric `success: 1` on the live provider.
/// Some deployments also double-escape the fragment (the site's JS unescapes it).
fn backup_servers(body: &str, episode: &str, base: &str) -> Option<Value> {
    let value: Value = serde_json::from_str(body).ok()?;
    if value["success"] != true && value["success"] != 1 && value["success"] != "1" {
        return None;
    }
    let html = value["html"].as_str()?;
    let html = if html.contains("\\\"") || html.contains("\\/") || html.contains("\\u") {
        // Parse one extra JSON string layer, rather than deleting backslashes
        // from signed links. A normally encoded fragment is left untouched.
        serde_json::from_str::<String>(&format!("\"{html}\"")).unwrap_or_else(|_| html.to_owned())
    } else {
        html.to_owned()
    };
    let mut servers = parse_value("backup", &html, episode, base, now());
    if let Some(items) = servers.as_array_mut() {
        for server in items {
            if let Some(name) = server["name"].as_str() {
                // The provider currently calls this HDX(ADS); the player blocks
                // intrusive ads, but the server itself is not advertised as ad-free.
                server["name"] = json!(name.replace(" • Không quảng cáo", ""));
            }
        }
    }
    Some(servers)
}

#[cfg(test)]
mod backup_tests {
    use super::*;
    #[test]
    fn opaque_link_cannot_change_server_priority() {
        let html = r#"<a data-href="du-hash" data-play="api" data-id="0">DU</a><a data-href="AbCdU23k" data-play="embed" data-id="3">HDX(ADS)</a>"#;
        let body = json!({"success":1,"html":html}).to_string();
        let list = backup_servers(&body, "123", "https://animevietsub.zone").unwrap();
        assert_eq!(list[0]["type"], "embed");
        assert!(list[0]["name"].as_str().unwrap().starts_with("HDX"));
        assert!(list[0]["embedUrl"].as_str().unwrap().contains("AbCdU23k"));
        assert_eq!(list[1]["type"], "api");
        assert!(list[1]["name"].as_str().unwrap().starts_with("DU"));
    }
    #[test]
    fn numeric_success_preserves_hdx_and_du() {
        let html = r#"<a data-href="du-hash" data-play="api" data-id="0">DU</a><a data-href="hdx-hash" data-play="embed" data-id="3">HDX(ADS)</a>"#;
        for success in [json!(true), json!(1), json!("1")] {
            let body = json!({"success":success,"html":html}).to_string();
            let servers = backup_servers(
                &body,
                "https://animevietsub.zone/phim/a/tap-01-123.html",
                "https://animevietsub.zone",
            )
            .unwrap();
            assert_eq!(servers.as_array().unwrap().len(), 2);
            assert!(servers[0]["name"].as_str().unwrap().starts_with("HDX"));
            assert!(servers[1]["name"].as_str().unwrap().starts_with("DU"));
            assert!(servers[0]["embedUrl"].as_str().unwrap().contains("id=3"));
        }
        assert!(
            backup_servers(
                r#"{"success":0,"html":""}"#,
                "123",
                "https://animevietsub.zone"
            )
            .is_none()
        );
    }
    #[test]
    fn provider_double_escaped_backup_fragment() {
        let html = r#"<a data-href="opaque-hash" data-play="embed" data-id="3">HDX(ADS)</a>"#;
        let escaped = serde_json::to_string(html).unwrap();
        let body = json!({"success":1,"html":&escaped[1..escaped.len()-1]}).to_string();
        let servers = backup_servers(&body, "123", "https://animevietsub.zone").unwrap();
        assert_eq!(servers.as_array().unwrap().len(), 1);
        assert_eq!(servers[0]["type"], "embed");
        assert!(
            servers[0]["embedUrl"]
                .as_str()
                .unwrap()
                .contains("opaque-hash")
        );
    }
}
