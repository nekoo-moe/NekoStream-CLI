//! AnimeTVN's HTML catalog and session-bound Laravel player API.
mod account;
mod player;

use crate::{
    animetvn_parsers as parsers,
    browser::BrowserPool,
    domains::Domains,
    transport::{Document, ErrorKind, SessionCookies, Transport, USER_AGENT},
};
use reqwest::header::{HeaderMap, HeaderValue};
use serde_json::{Value, json};
use std::{
    collections::HashSet,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
use tokio::sync::{Mutex, RwLock};
use tokio_util::sync::CancellationToken;
use url::Url;

pub(crate) const CATALOG_PATH: &str = "/nhom/anime.html";

pub struct AnimeTvnClient {
    pub(super) transport: Transport,
    pub(super) domains: Domains,
    pub(super) browser: BrowserPool,
    pub(super) session: RwLock<Option<Value>>,
    pub(super) cookies: Arc<SessionCookies>,
    pub(super) data_dir: PathBuf,
    pub(super) follow_updates: Mutex<()>,
    ajax_requests: Mutex<()>,
    browser_requests: AtomicBool,
    pub cancel: CancellationToken,
}

impl AnimeTvnClient {
    pub fn new(settings: Value, session: Option<Value>, data_dir: PathBuf) -> Result<Self, String> {
        let cancel = CancellationToken::new();
        let cookies = Arc::new(SessionCookies::default());
        seed_cookies(&cookies, session.as_ref());
        Ok(Self {
            transport: Transport::with_cookies(cancel.clone(), cookies.clone())?,
            domains: Domains::for_provider("animetvn", &settings, data_dir.clone())?,
            browser: BrowserPool::new(data_dir.clone(), cancel.clone()),
            session: RwLock::new(session),
            cookies,
            data_dir,
            follow_updates: Mutex::new(()),
            ajax_requests: Mutex::new(()),
            browser_requests: AtomicBool::new(false),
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
        self.cookies.clear();
        seed_cookies(&self.cookies, session.as_ref());
        *self.session.write().await = session;
        self.browser_requests.store(false, Ordering::Relaxed);
        self.transport.clear_cache().await;
        self.browser.shutdown().await;
    }
    pub async fn discover(&self, force: bool) -> Value {
        self.domains.discover(&self.transport, force).await
    }
    pub(super) async fn origin(&self) -> String {
        if !self.domains.is_manual() {
            self.domains.discover(&self.transport, false).await;
        }
        self.base_url().await
    }
    pub(super) async fn headers(&self, url: &str) -> Result<HeaderMap, String> {
        let base =
            Url::parse(&self.base_url().await).map_err(|_| "AnimeTVN: origin không hợp lệ")?;
        let target = Url::parse(url).map_err(|_| "usage: URL AnimeTVN không hợp lệ")?;
        if target.origin() != base.origin()
            || !target.username().is_empty()
            || target.password().is_some()
        {
            return Err("usage: URL phải thuộc domain AnimeTVN đang chọn".into());
        }
        let mut headers = HeaderMap::new();
        headers.insert(
            "accept",
            HeaderValue::from_static("text/html,application/json;q=0.9,*/*;q=0.8"),
        );
        headers.insert(
            "accept-language",
            HeaderValue::from_static("vi-VN,vi;q=0.9,en;q=0.7"),
        );
        headers.insert(
            "referer",
            HeaderValue::from_str(base.as_str()).map_err(|_| "AnimeTVN: referer không hợp lệ")?,
        );
        Ok(headers)
    }
    pub(super) async fn html(&self, path: &str, ttl: Duration) -> Result<Document, String> {
        let base = self.origin().await;
        let url = parsers::absolute(&base, path).ok_or("usage: URL AnimeTVN không hợp lệ")?;
        let headers = self.headers(&url).await?;
        let document = if self.browser_requests.load(Ordering::Relaxed) {
            let session = self.session.read().await.clone();
            self.browser
                .fetch(&url, session.as_ref(), Duration::from_secs(35))
                .await?
        } else {
            match self
                .transport
                .get(&url, headers, ttl, Duration::from_secs(25), 0)
                .await
            {
                Ok(document) => document,
                Err(error) if error.kind == ErrorKind::Blocked => {
                    self.browser_requests.store(true, Ordering::Relaxed);
                    let session = self.session.read().await.clone();
                    self.browser
                        .fetch(&url, session.as_ref(), Duration::from_secs(35))
                        .await?
                }
                Err(error) if error.message.contains("404") => {
                    return Err("not_found: AnimeTVN không tìm thấy trang".into());
                }
                Err(error) => return Err(error.to_string()),
            }
        };
        if Url::parse(&document.final_url)
            .map_err(|_| "AnimeTVN: chuyển hướng không hợp lệ")?
            .origin()
            != Url::parse(&base)
                .map_err(|_| "AnimeTVN: origin không hợp lệ")?
                .origin()
        {
            return Err(
                "AnimeTVN: chuyển hướng ra ngoài domain đang chọn; chạy domains --refresh".into(),
            );
        }
        Ok(document)
    }
    // The homepage can return 500 while the catalog still renders the same
    // account header, genres and CSRF metadata. Only retry this read, never a POST.
    async fn header_page(&self, ttl: Duration) -> Result<Document, String> {
        match self.html("/", ttl).await {
            Err(error)
                if error
                    .strip_prefix("Chromium provider ")
                    .unwrap_or(&error)
                    .strip_prefix("HTTP ")
                    .and_then(|s| s.parse::<u16>().ok())
                    .is_some_and(|status| (500..600).contains(&status)) =>
            {
                self.html(CATALOG_PATH, ttl).await
            }
            result => result,
        }
    }
    pub(super) async fn ajax(&self, path: &str, body: Option<&str>) -> Result<Document, String> {
        self.ajax_at(path, body, None).await
    }
    pub(super) async fn ajax_json(&self, path: &str, body: &Value) -> Result<Document, String> {
        let _guard = tokio::select! {
            _ = self.cancel.cancelled() => return Err("cancelled: đã hủy AnimeTVN".into()),
            guard = self.ajax_requests.lock() => guard,
        };
        let page = self.header_page(Duration::ZERO).await?;
        self.ajax_document(path, Some(&body.to_string()), true, &page)
            .await
    }
    async fn ajax_at(
        &self,
        path: &str,
        body: Option<&str>,
        referer: Option<&str>,
    ) -> Result<Document, String> {
        let _guard = tokio::select! {
            _ = self.cancel.cancelled() => return Err("cancelled: đã hủy AnimeTVN".into()),
            guard = self.ajax_requests.lock() => guard,
        };
        // A token from a different anonymous Laravel session causes HTTP 500,
        // so bootstrap and the AJAX request share the same private cookie jar.
        let page = match referer {
            Some(path) => self.html(path, Duration::ZERO).await?,
            None => self.header_page(Duration::ZERO).await?,
        };
        self.ajax_document(path, body, false, &page).await
    }
    async fn ajax_document(
        &self,
        path: &str,
        body: Option<&str>,
        is_json: bool,
        page: &Document,
    ) -> Result<Document, String> {
        let base = self.base_url().await;
        let url = parsers::absolute(&base, path).ok_or("usage: URL AnimeTVN không hợp lệ")?;
        let mut headers = self.headers(&url).await?;
        if self.browser_requests.load(Ordering::Relaxed) {
            let session = self.session.read().await.clone();
            if is_json {
                return self
                    .browser
                    .ajax_json_csrf(
                        &page.final_url,
                        &url,
                        body.unwrap_or("{}"),
                        session.as_ref(),
                    )
                    .await;
            }
            return self
                .browser
                .ajax_csrf(&page.final_url, &url, body, session.as_ref())
                .await;
        }
        headers.insert(
            "x-requested-with",
            HeaderValue::from_static("XMLHttpRequest"),
        );
        headers.insert(
            "accept",
            HeaderValue::from_static("application/json,text/javascript,*/*;q=0.1"),
        );
        headers.insert(
            "cache-control",
            HeaderValue::from_static("no-cache, no-store"),
        );
        headers.insert(
            "origin",
            HeaderValue::from_str(&base).map_err(|_| "AnimeTVN: origin không hợp lệ")?,
        );
        headers.insert(
            "referer",
            HeaderValue::from_str(&page.final_url).map_err(|_| "AnimeTVN: referer không hợp lệ")?,
        );
        if body.is_some() {
            let token = {
                let document = scraper::Html::parse_document(&page.body);
                let selector =
                    scraper::Selector::parse("meta[name=csrf-token], input[name=_token]")
                        .expect("constant CSRF selector");
                document
                    .select(&selector)
                    .next()
                    .and_then(|node| {
                        node.value()
                            .attr("content")
                            .or_else(|| node.value().attr("value"))
                    })
                    .map(str::to_owned)
            }
            .ok_or("AnimeTVN: không tìm thấy CSRF; đăng nhập lại hoặc thử domains --refresh")?;
            headers.insert(
                "x-csrf-token",
                HeaderValue::from_str(&token).map_err(|_| "AnimeTVN: CSRF không hợp lệ")?,
            );
            headers.insert(
                "content-type",
                HeaderValue::from_static(if is_json {
                    "application/json"
                } else {
                    "application/x-www-form-urlencoded; charset=UTF-8"
                }),
            );
        }
        let result = if let Some(body) = body {
            // Preserve the advertised encoding and never replay a POST to a
            // redirect target.
            self.transport
                .post_json_no_redirect(&url, headers, body.into(), Duration::from_secs(25))
                .await
        } else {
            self.transport
                .get_no_redirect(&url, headers, Duration::from_secs(25))
                .await
        };
        result.map_err(|error| {
            if error.message.contains("401") || error.message.contains("419") || error.message.contains("302") {
                "auth_required: AnimeTVN: phiên hết hạn; chạy nekostream --provider animetvn auth login".into()
            } else { format!("AnimeTVN: {}", error) }
        })
    }
    pub(super) fn detail_path(id: &str) -> Result<String, String> {
        item_path(id, "/thong-tin-phim/")
    }
    pub async fn detail(&self, id: &str) -> Result<Value, String> {
        let page = self
            .html(&Self::detail_path(id)?, Duration::from_secs(30))
            .await?;
        parsers::detail(&page.body, &page.final_url, &self.base_url().await).ok_or_else(|| {
            "not_found: AnimeTVN thiếu thông tin anime hoặc trang đã thay đổi".into()
        })
    }
    pub async fn episodes(&self, id: &str) -> Result<Value, String> {
        let page = self
            .html(&Self::detail_path(id)?, Duration::from_secs(30))
            .await?;
        let base = self.base_url().await;
        let detail = parsers::detail(&page.body, &page.final_url, &base)
            .ok_or("not_found: AnimeTVN thiếu thông tin anime hoặc trang đã thay đổi")?;
        let complete_detail_list = {
            let html = scraper::Html::parse_document(&page.body);
            let selector = scraper::Selector::parse(".ep-list").expect("constant episode selector");
            html.select(&selector).next().is_some()
        };
        if complete_detail_list {
            return Ok(json!(parsers::episodes(
                &page.body,
                detail["id"].as_str().unwrap_or(id),
                &base
            )));
        }
        let Some(watch) = detail["watchUrl"].as_str().filter(|url| !url.is_empty()) else {
            return Ok(json!([]));
        };
        let page = self.html(watch, Duration::from_secs(20)).await?;
        Ok(json!(parsers::episodes(
            &page.body,
            detail["id"].as_str().unwrap_or(id),
            &self.base_url().await
        )))
    }
    pub async fn search(&self, query: &str) -> Result<Value, String> {
        let query = crate::parsers::clean_search_query(query);
        if query.is_empty() {
            return Ok(json!([]));
        }
        // This is a path segment, not a form/query value. Laravel treats a
        // literal '+' as punctuation and removes it instead of a word boundary.
        let encoded = url::form_urlencoded::byte_serialize(query.as_bytes())
            .collect::<String>()
            .replace('+', "%20");
        let mut candidates = Vec::new();
        let mut seen = HashSet::new();
        for page in 1..=3 {
            let document = self
                .html(
                    &format!("/tim-kiem/{encoded}.html?page={page}"),
                    Duration::from_secs(30),
                )
                .await?;
            let items = parsers::cards(&document.body, &self.base_url().await);
            let pagination = parsers::pagination(&document.body, page, items.len());
            let before = candidates.len();
            candidates.extend(
                items
                    .into_iter()
                    .filter(|item| seen.insert(item["id"].as_str().unwrap_or("").to_owned())),
            );
            if pagination["hasNextPage"] != true || candidates.len() == before {
                break;
            }
        }
        let mut ranked =
            crate::ranking::rank_search_results(json!(&candidates), json!(query), 48.0)?;
        let mut ranked_ids: HashSet<String> = ranked
            .iter()
            .filter_map(|item| item["id"].as_str().map(str::to_owned))
            .collect();
        for item in candidates {
            if ranked.len() >= 48 {
                break;
            }
            if ranked_ids.insert(item["id"].as_str().unwrap_or("").to_owned()) {
                ranked.push(item);
            }
        }
        Ok(json!(ranked))
    }
    pub async fn home(&self, kind: &str) -> Result<Value, String> {
        self.home_page(kind, 1).await
    }
    pub async fn home_page(&self, kind: &str, page: u32) -> Result<Value, String> {
        self.catalog_page(kind, page).await
    }
    pub async fn catalog_page(&self, kind: &str, page: u32) -> Result<Value, String> {
        Ok(self.catalog_listing(kind, page).await?["items"].clone())
    }
    pub async fn catalog_listing(&self, kind: &str, page: u32) -> Result<Value, String> {
        if page == 0 {
            return Err("usage: page phải lớn hơn 0".into());
        }
        let path = match kind {
            "latest" => CATALOG_PATH,
            "trending" | "hot" => "/bang-xep-hang.html",
            "upcoming" => "/nhom/phim-sap-chieu.html",
            _ => return Err("usage: AnimeTVN catalog hỗ trợ latest/trending/upcoming".into()),
        };
        let document = self
            .html(&format!("{path}?page={page}"), Duration::from_secs(30))
            .await?;
        let items = parsers::cards(&document.body, &self.base_url().await);
        let pagination = parsers::pagination(&document.body, page, items.len());
        if pagination["currentPage"] != page {
            return Err("AnimeTVN: provider trả sai trang danh mục; thử domains --refresh".into());
        }
        Ok(json!({"items":items,"pagination":pagination,"sourceSort":kind}))
    }
    pub async fn servers(&self, episode: &str) -> Result<Value, String> {
        Ok(json!(self.server_page(episode).await?.0))
    }
    async fn server_page(&self, episode: &str) -> Result<(Vec<Value>, Document), String> {
        let document = self
            .html(&item_path(episode, "/xem-phim/")?, Duration::ZERO)
            .await?;
        if let Some(servers) = player::servers(&document.body, &document.final_url)? {
            if servers.is_empty() {
                return Err("stream_not_found: AnimeTVN không có server cho tập này".into());
            }
            return Ok((servers, document));
        }
        let episode_id = {
            let html = scraper::Html::parse_document(&document.body);
            let selector =
                scraper::Selector::parse("input[name=_epid]").expect("constant episode selector");
            html.select(&selector)
                .next()
                .and_then(|node| node.value().attr("value"))
                .filter(|id| !id.is_empty() && id.bytes().all(|c| c.is_ascii_digit()))
                .map(str::to_owned)
        }
        .ok_or("stream_not_found: AnimeTVN không tìm thấy ID tập phim")?;
        let body = form(&[("epid", &episode_id)]);
        let response = self
            .ajax_at(
                "/ajax/getExtraLinks",
                Some(&body),
                Some(&document.final_url),
            )
            .await?;
        let value: Value = serde_json::from_str(&response.body)
            .map_err(|_| "AnimeTVN: danh sách server không phải JSON")?;
        let servers = parsers::extra_servers(&value, &document.final_url)?;
        if servers.is_empty() {
            return Err("stream_not_found: AnimeTVN không có server cho tập này".into());
        }
        Ok((servers, document))
    }
    pub async fn resolve(&self, server: &Value) -> Result<Value, String> {
        let watch = server["watchUrl"]
            .as_str()
            .ok_or("stream_not_found: AnimeTVN thiếu watchUrl")?;
        self.headers(watch).await?;
        let id = server["id"]
            .as_str()
            .ok_or("stream_not_found: AnimeTVN thiếu ID server")?;
        // Tokens may rotate with the Laravel session or episode. Re-fetch the
        // selected server rather than forwarding an old caller-provided token.
        let (fresh, page) = self.server_page(watch).await?;
        let selected = fresh
            .iter()
            .find(|item| item["id"] == id)
            .ok_or("stream_not_found: server AnimeTVN không còn khả dụng")?;
        if selected["resolveUrl"].is_string() {
            let url = if let Some(url) = selected["url"].as_str() {
                Some(url.to_owned())
            } else {
                let _guard = tokio::select! {
                    _ = self.cancel.cancelled() => return Err("cancelled: đã hủy AnimeTVN".into()),
                    guard = self.ajax_requests.lock() => guard,
                };
                let response = self
                    .ajax_document(
                        selected["resolveUrl"].as_str().unwrap(),
                        Some(&json!({"token":selected["link"]}).to_string()),
                        true,
                        &page,
                    )
                    .await?;
                let data: Value = serde_json::from_str(&response.body)
                    .map_err(|_| "AnimeTVN: link phát không phải JSON")?;
                data["url"]
                    .as_str()
                    .and_then(|raw| parsers::absolute(&page.final_url, raw))
            }
            .ok_or("stream_not_found: AnimeTVN không trả link phát hợp lệ")?;
            return Ok(
                json!({"url":url,"type":"iframe","provider":"animetvn","quality":selected["quality"],"serverName":selected["name"],"headers":{"Referer":watch,"Origin":self.base_url().await,"User-Agent":USER_AGENT}}),
            );
        }
        let token = selected["link"]
            .as_str()
            .ok_or("stream_not_found: AnimeTVN thiếu token server")?;
        let response = self
            .ajax_at(
                "/ajax/getExtraLink",
                Some(&form(&[("id", id), ("link", token)])),
                Some(watch),
            )
            .await?;
        let value: Value = serde_json::from_str(&response.body)
            .map_err(|_| "AnimeTVN: link phát không phải JSON")?;
        let base = self.base_url().await;
        let url = value["link"]
            .as_str()
            .filter(|_| value["success"] == true)
            .and_then(|raw| parsers::absolute(&base, raw));
        let url = url.ok_or("stream_not_found: AnimeTVN không trả link phát hợp lệ")?;
        Ok(
            json!({"url":url,"type":"iframe","provider":"animetvn","quality":selected["quality"],"serverName":selected["name"],"headers":{"Referer":watch,"Origin":self.base_url().await,"User-Agent":USER_AGENT}}),
        )
    }
    pub async fn genres(&self) -> Result<Value, String> {
        let page = self.header_page(Duration::from_secs(60)).await?;
        Ok(json!(parsers::genres(&page.body, &self.base_url().await)))
    }
    pub async fn genre(&self, genre: &str, page: u32) -> Result<Value, String> {
        let slug = parsers::identifier(genre);
        if !safe_slug(&slug) || page == 0 {
            return Err("usage: dùng slug từ scrape genres và page lớn hơn 0".into());
        }
        let page = self
            .html(
                &format!("/the-loai/{slug}.html?page={page}"),
                Duration::from_secs(30),
            )
            .await?;
        Ok(json!(parsers::cards(&page.body, &self.base_url().await)))
    }
    pub async fn schedule(&self) -> Result<Value, String> {
        let page = self
            .html("/lich-chieu-phim.html", Duration::from_secs(60))
            .await?;
        Ok(json!(parsers::schedule(&page.body, &self.base_url().await)))
    }
}

pub(super) fn form(pairs: &[(&str, &str)]) -> String {
    let mut serializer = url::form_urlencoded::Serializer::new(String::new());
    for (key, value) in pairs {
        serializer.append_pair(key, value);
    }
    serializer.finish()
}
fn safe_slug(slug: &str) -> bool {
    !slug.is_empty()
        && !slug.contains("..")
        && slug
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_'))
}
fn item_path(raw: &str, prefix: &str) -> Result<String, String> {
    if raw.starts_with("https://") || raw.starts_with("http://") || raw.starts_with('/') {
        let path = if raw.starts_with('/') {
            raw.to_owned()
        } else {
            Url::parse(raw)
                .map_err(|_| "usage: URL AnimeTVN không hợp lệ")?
                .path()
                .to_owned()
        };
        if !path
            .strip_prefix("/index.php")
            .unwrap_or(&path)
            .starts_with(prefix)
        {
            return Err("usage: dùng ID hoặc URL AnimeTVN đúng loại trang".into());
        }
        let slug = parsers::identifier(&path);
        if !safe_slug(&slug) || parsers::numeric_id(&slug).is_none() {
            return Err("usage: ID AnimeTVN không hợp lệ".into());
        }
        return Ok(raw.into());
    }
    let id = raw.trim_end_matches(".html");
    if !safe_slug(id) {
        return Err("usage: dùng ID AnimeTVN từ search/catalog/episodes".into());
    }
    let id = if id.bytes().all(|c| c.is_ascii_digit()) {
        format!("f{id}-anime")
    } else {
        id.into()
    };
    if parsers::numeric_id(&id).is_none() {
        return Err("usage: ID AnimeTVN phải bắt đầu bằng f và số".into());
    }
    Ok(format!("{prefix}{id}.html"))
}
fn seed_cookies(store: &SessionCookies, session: Option<&Value>) {
    let now = chrono::Utc::now().timestamp() as f64;
    for cookie in session
        .and_then(|v| v["cookies"].as_array())
        .into_iter()
        .flatten()
    {
        let (Some(name), Some(value), Some(domain)) = (
            cookie["name"].as_str(),
            cookie["value"].as_str(),
            cookie["domain"].as_str(),
        ) else {
            continue;
        };
        if name.contains([';', '\r', '\n']) || value.contains([';', '\r', '\n']) {
            continue;
        }
        let expires = cookie["expirationDate"]
            .as_f64()
            .or_else(|| cookie["expires"].as_f64());
        if expires.is_some_and(|at| at > 0.0 && at <= now) {
            continue;
        }
        let host = domain.trim_start_matches('.');
        let Ok(url) = Url::parse(&format!("https://{host}/")) else {
            continue;
        };
        let path = cookie["path"].as_str().unwrap_or("/");
        if path.contains([';', '\r', '\n']) {
            continue;
        }
        let mut header = format!("{name}={value}; Path={path}");
        if domain.starts_with('.') {
            header.push_str(&format!("; Domain={domain}"));
        }
        if cookie["secure"] == true {
            header.push_str("; Secure");
        }
        if let Some(at) = expires.filter(|at| *at > now) {
            header.push_str(&format!("; Max-Age={}", (at - now) as u64));
        }
        store.add_cookie_str(&header, &url);
    }
}
