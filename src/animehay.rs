//! AnimeHay HTML and account API, including the complete per-episode server map.
pub mod parsers;

use crate::{
    browser::BrowserPool,
    domains::Domains,
    transport::{Document, ErrorKind, Transport, USER_AGENT},
};
use reqwest::header::{HeaderMap, HeaderValue};
use serde_json::{Value, json};
use std::{collections::HashSet, path::PathBuf, time::Duration};
use tokio::sync::RwLock;
use tokio_util::sync::CancellationToken;
use url::Url;

pub struct AnimeHayClient {
    transport: Transport,
    domains: Domains,
    browser: BrowserPool,
    session: RwLock<Option<Value>>,
    pub cancel: CancellationToken,
}

impl AnimeHayClient {
    pub fn new(settings: Value, session: Option<Value>, data_dir: PathBuf) -> Result<Self, String> {
        let cancel = CancellationToken::new();
        Ok(Self {
            transport: Transport::new(cancel.clone())?,
            domains: Domains::for_provider("animehay", &settings, data_dir.clone())?,
            browser: BrowserPool::new(data_dir, cancel.clone()),
            session: RwLock::new(session),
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
        self.browser.shutdown().await;
    }
    pub async fn discover(&self, force: bool) -> Value {
        let mut result = self.domains.discover(&self.transport, force).await;
        result["domainChecker"] = json!("https://animehay.tv/");
        result
    }
    async fn origin(&self) -> String {
        if !self.domains.is_manual() {
            self.domains.discover(&self.transport, false).await;
        }
        self.base_url().await
    }
    async fn headers(&self, url: &str) -> Result<HeaderMap, String> {
        let mut headers = HeaderMap::new();
        headers.insert(
            "accept",
            HeaderValue::from_static("text/html,application/json;q=0.9,*/*;q=0.8"),
        );
        let base = self.base_url().await;
        headers.insert(
            "referer",
            HeaderValue::from_str(&format!("{base}/")).map_err(|_| "AnimeHay: invalid referer")?,
        );
        let target = Url::parse(url).map_err(|_| "usage: URL AnimeHay không hợp lệ")?;
        let origin = Url::parse(&base).map_err(|_| "AnimeHay: invalid origin")?;
        if target.origin() != origin.origin() {
            return Err("usage: URL phải thuộc domain AnimeHay đang chọn".into());
        }
        if let Some(session) = self.session.read().await.as_ref() {
            let host = target.host_str().unwrap_or("");
            let now = chrono::Utc::now().timestamp() as f64;
            let cookies = session["cookies"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|c| {
                    let domain = c["domain"].as_str().unwrap_or("");
                    let suffix = domain.trim_start_matches('.');
                    let path = c["path"].as_str().unwrap_or("/");
                    let request = target.path();
                    !suffix.is_empty()
                        && (host == suffix
                            || (domain.starts_with('.') && host.ends_with(&format!(".{suffix}"))))
                        && (request == path
                            || (request.starts_with(path)
                                && (path.ends_with('/')
                                    || request.as_bytes().get(path.len()) == Some(&b'/'))))
                        && (!c["secure"].as_bool().unwrap_or(false) || target.scheme() == "https")
                        && c["expirationDate"]
                            .as_f64()
                            .is_none_or(|at| at <= 0.0 || at > now)
                })
                .filter_map(|c| Some(format!("{}={}", c["name"].as_str()?, c["value"].as_str()?)))
                .collect::<Vec<_>>()
                .join("; ");
            if !cookies.is_empty() {
                headers.insert(
                    "cookie",
                    HeaderValue::from_str(&cookies)
                        .map_err(|_| "AnimeHay: invalid session cookie")?,
                );
            }
        }
        Ok(headers)
    }
    async fn html(&self, path: &str, ttl: Duration) -> Result<Document, String> {
        let base = self.origin().await;
        let url = parsers::absolute(&base, path).ok_or("usage: URL AnimeHay không hợp lệ")?;
        let headers = self.headers(&url).await?;
        let document = match self
            .transport
            .get(&url, headers, ttl, Duration::from_secs(20), 1)
            .await
        {
            Ok(document) => document,
            Err(error) if error.kind == ErrorKind::Blocked => {
                let session = self.session.read().await.clone();
                self.browser
                    .fetch(&url, session.as_ref(), Duration::from_secs(35))
                    .await?
            }
            Err(error) => return Err(error.to_string()),
        };
        if Url::parse(&document.final_url)
            .map_err(|_| "AnimeHay: invalid redirect")?
            .origin()
            != Url::parse(&base)
                .map_err(|_| "AnimeHay: invalid origin")?
                .origin()
        {
            return Err(
                "AnimeHay: provider redirected to another origin; run domains --refresh".into(),
            );
        }
        if document.body.contains("404 PAGE NOT FOUND") {
            return Err("not_found: AnimeHay không tìm thấy trang".into());
        }
        Ok(document)
    }
    async fn api(&self, body: Value, authenticated: bool) -> Result<Value, String> {
        if authenticated {
            self.require_account().await?;
        }
        let base = self.origin().await;
        let url = format!("{base}/api");
        let mut headers = self.headers(&url).await?;
        headers.insert("content-type", HeaderValue::from_static("application/json"));
        headers.insert(
            "origin",
            HeaderValue::from_str(&base).map_err(|_| "AnimeHay: invalid origin")?,
        );
        let document = self
            .transport
            .post_form(&url, headers, body.to_string(), Duration::from_secs(20))
            .await
            .map_err(|e| {
                if authenticated && (e.message.contains("401") || e.message.contains("403")) {
                    auth_required()
                } else {
                    e.to_string()
                }
            })?;
        let data: Value =
            serde_json::from_str(&document.body).unwrap_or_else(|_| json!(document.body.trim()));
        if authenticated
            && (data["authenticated"] == false
                || data["login"] == false
                || data.as_str() == Some("not_login"))
        {
            return Err(auth_required());
        }
        if data["ok"] == false || data["success"] == false {
            return Err(format!(
                "AnimeHay API: {}",
                data["msg"]
                    .as_str()
                    .or_else(|| data["message"].as_str())
                    .unwrap_or("yêu cầu thất bại")
            ));
        }
        Ok(data)
    }
    fn detail_path(id: &str) -> Result<String, String> {
        if id.starts_with("http://") || id.starts_with("https://") {
            return Ok(id.into());
        }
        let id = parsers::identifier(id);
        if id.is_empty()
            || id.contains(['\\', '?', '#'])
            || id.contains("..")
            || parsers::numeric_id(&id).is_none()
        {
            return Err("usage: AnimeHay cần ID hoặc URL từ search/catalog".into());
        }
        let id = if id.bytes().all(|b| b.is_ascii_digit()) {
            format!("phim-{id}")
        } else {
            id
        };
        Ok(format!("/thong-tin-phim/{id}.html"))
    }
    pub async fn detail(&self, id: &str) -> Result<Value, String> {
        let document = self
            .html(&Self::detail_path(id)?, Duration::from_secs(30))
            .await?;
        Ok(
            parsers::detail(&document.body, &document.final_url, &self.base_url().await)
                .unwrap_or(Value::Null),
        )
    }
    pub async fn episodes(&self, id: &str) -> Result<Value, String> {
        let document = self
            .html(&Self::detail_path(id)?, Duration::from_secs(30))
            .await?;
        Ok(json!(parsers::episodes(
            &document.body,
            &parsers::identifier(&document.final_url),
            &self.base_url().await
        )))
    }
    pub async fn search(&self, query: &str) -> Result<Value, String> {
        let query = crate::parsers::clean_search_query(query);
        if query.is_empty() {
            return Ok(json!([]));
        }
        let encoded = url::form_urlencoded::Serializer::new(String::new())
            .append_pair("keyword", &query)
            .finish();
        let mut candidates = Vec::new();
        for page in 1..=3 {
            let path = if page == 1 {
                format!("/tim-kiem/?{encoded}")
            } else {
                format!("/tim-kiem/trang-{page}.html?{encoded}")
            };
            let document = self.html(&path, Duration::from_secs(30)).await?;
            let cards = parsers::cards(&document.body, &self.base_url().await);
            let pagination = parsers::pagination(&document.body, page, cards.len());
            candidates.extend(cards);
            if pagination["hasNextPage"] != true {
                break;
            }
        }
        let mut ranked =
            crate::ranking::rank_search_results(json!(&candidates), json!(query), 48.0)?;
        // AnimeHay also searches aliases that its cards do not expose. Keep
        // those upstream matches after locally ranked titles instead of
        // discarding them just because only the canonical title is available.
        let mut seen: HashSet<String> = ranked
            .iter()
            .filter_map(|item| item["id"].as_str().map(str::to_lowercase))
            .collect();
        for item in candidates {
            if ranked.len() >= 48 {
                break;
            }
            if let Some(id) = item["id"].as_str()
                && !id.is_empty()
                && seen.insert(id.to_lowercase())
            {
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
        let sort = match kind {
            "latest" => "",
            "trending" | "hot" => "?sort=score",
            "upcoming" => return Err("usage: AnimeHay không công bố danh mục sắp chiếu".into()),
            _ => return Err("usage: AnimeHay catalog hỗ trợ latest/trending".into()),
        };
        let path = if page > 1 {
            // Empty legacy filter payload is required by the live router. The
            // site's own /loc-phim/trang-N link silently returns page one.
            format!("/loc-phim/W1tdLFtdLFtdLFtdXQ==/trang-{page}.html{sort}")
        } else {
            format!("/loc-phim/{sort}")
        };
        let document = self.html(&path, Duration::from_secs(30)).await?;
        let items = parsers::cards(&document.body, &self.base_url().await);
        let pagination = parsers::pagination(&document.body, page, items.len());
        if pagination["currentPage"] != page {
            return Err("AnimeHay: provider trả sai trang danh mục; dùng domains --refresh hoặc thử lại sau".into());
        }
        Ok(
            json!({"pagination":pagination,"items":items,"sourceSort":if sort.is_empty(){"latest"}else{"score"}}),
        )
    }
    pub async fn servers(&self, episode: &str) -> Result<Value, String> {
        let path = if episode.bytes().all(|c| c.is_ascii_digit()) && !episode.is_empty() {
            format!("/xem-phim/phim-tap-0-{episode}.html")
        } else {
            episode.into()
        };
        let document = self.html(&path, Duration::from_secs(15)).await?;
        let servers = parsers::servers(&document.body, &document.final_url, &self.base_url().await);
        if servers.is_empty() {
            return Err("stream_not_found: AnimeHay không công bố server cho tập này".into());
        }
        Ok(json!(servers))
    }
    pub async fn resolve(&self, server: &Value) -> Result<Value, String> {
        let url = server["embedUrl"]
            .as_str()
            .ok_or("stream_not_found: AnimeHay thiếu embedUrl")?;
        let parsed =
            Url::parse(url).map_err(|_| "stream_not_found: AnimeHay URL phát không hợp lệ")?;
        if !matches!(parsed.scheme(), "http" | "https")
            || !parsed.username().is_empty()
            || parsed.password().is_some()
        {
            return Err("stream_not_found: AnimeHay URL phát không hợp lệ".into());
        }
        let base = self.base_url().await;
        Ok(
            json!({"url":url,"type":"iframe","provider":"animehay","quality":server["quality"],"serverName":server["name"],
            "headers":{"Referer":server["watchUrl"].as_str().unwrap_or(&base),"Origin":base,"User-Agent":USER_AGENT}}),
        )
    }
    pub async fn genres(&self) -> Result<Value, String> {
        let document = self.html("/loc-phim/", Duration::from_secs(60)).await?;
        Ok(json!(parsers::genres(
            &document.body,
            &self.base_url().await
        )))
    }
    pub async fn genre(&self, genre: &str, page: u32) -> Result<Value, String> {
        let id = parsers::numeric_id(genre)
            .filter(|id| *id > 0)
            .ok_or("usage: dùng slug trả về từ scrape genres")?;
        let path = if page > 1 {
            format!("/loc-phim/trang-{page}.html?cates%5B0%5D={id}")
        } else {
            format!("/loc-phim/?cates%5B0%5D={id}")
        };
        let document = self.html(&path, Duration::from_secs(30)).await?;
        Ok(json!(parsers::cards(
            &document.body,
            &self.base_url().await
        )))
    }
    pub async fn schedule(&self) -> Result<Value, String> {
        let document = self
            .html("/lich-phat-song", Duration::from_secs(60))
            .await?;
        Ok(json!(parsers::schedule(
            &document.body,
            &self.base_url().await
        )))
    }
    pub(crate) async fn desktop_profile(&self) -> Result<Value, String> {
        if self.session.read().await.is_none() {
            return Err(auth_required());
        }
        let document = self.html("/", Duration::ZERO).await?;
        let user = parsers::user(&document.body);
        if user.is_null() {
            let login =
                scraper::Selector::parse("a[href*='/dang-nhap'], form[action*='/dang-nhap']")
                    .expect("constant login selector");
            let guest = scraper::Html::parse_document(&document.body)
                .select(&login)
                .next()
                .is_some();
            if guest || document.final_url.contains("/dang-nhap") {
                return Err(auth_required());
            }
            return Err("profile_missing".into());
        }
        Ok(json!({
            "authenticated": true, "userId": user["id"], "userDisplayName": user["nickname"],
            "userAvatarUrl": user["avatar"], "isVip": user["isVip"],
            "level": user["level"], "exp": user["exp"],
        }))
    }
    pub async fn auth_status(&self) -> Value {
        if self.session.read().await.is_none() {
            return json!({"provider":"animehay","authenticated":false});
        }
        match self.html("/", Duration::ZERO).await {
            Ok(document) => {
                let user = parsers::user(&document.body);
                json!({"provider":"animehay","authenticated":!user.is_null(),"userId":user["id"],"userDisplayName":user["nickname"],"userAvatarUrl":user["avatar"],"isVip":user["isVip"]})
            }
            Err(error) => {
                json!({"provider":"animehay","authenticated":false,"checkFailed":true,"error":error})
            }
        }
    }
    pub async fn login(&self) -> Result<Value, String> {
        let base = self.origin().await;
        let session = self.browser.login_provider(&base, "animehay").await?;
        self.set_session(Some(session.clone())).await;
        Ok(session)
    }
    pub async fn login_credentials(&self, email: &str, password: &str) -> Result<Value, String> {
        let base = self.origin().await;
        let session = self
            .browser
            .login_credentials(&base, "animehay", email, password)
            .await?;
        self.set_session(Some(session.clone())).await;
        Ok(session)
    }
    async fn require_account(&self) -> Result<(), String> {
        let status = self.auth_status().await;
        if status["checkFailed"] == true {
            return Err("account_unavailable: chưa thể kiểm tra tài khoản AnimeHay".into());
        }
        if status["authenticated"] != true {
            return Err(auth_required());
        }
        Ok(())
    }
    pub async fn follow_state(&self, id: &str) -> Result<Value, String> {
        self.require_account().await?;
        let document = self.html(&Self::detail_path(id)?, Duration::ZERO).await?;
        if parsers::user(&document.body).is_null() {
            return Err(auth_required());
        }
        let detail = parsers::detail(&document.body, &document.final_url, &self.base_url().await)
            .ok_or("not_found: không có phim AnimeHay")?;
        Ok(
            json!({"animeId":detail["id"],"providerId":detail["providerId"],"following":detail["following"],"provider":"animehay"}),
        )
    }
    pub async fn set_follow(
        &self,
        id: &str,
        following: bool,
        dry_run: bool,
    ) -> Result<Value, String> {
        let mut state = self.follow_state(id).await?;
        let change = state["following"] != following;
        if change && !dry_run {
            let action = if following {
                "add_follow"
            } else {
                "del_follow"
            };
            if self
                .api(
                    json!({"action":action,"movie_id":state["providerId"]}),
                    true,
                )
                .await?
                != json!("success")
            {
                return Err("AnimeHay: không cập nhật được theo dõi".into());
            }
            self.transport.clear_cache().await;
            if self.follow_state(id).await?["following"] != following {
                return Err("AnimeHay: trạng thái theo dõi chưa được cập nhật".into());
            }
        }
        state["following"] = json!(following);
        state["changed"] = json!(change && !dry_run);
        state["wouldChange"] = json!(change);
        state["dryRun"] = json!(dry_run);
        Ok(state)
    }
    pub async fn record_watch(&self, anime_id: &str, episode: &Value) -> Result<(), String> {
        if self.session.read().await.is_none() {
            return Ok(());
        }
        let movie = parsers::numeric_id(anime_id).ok_or("AnimeHay: missing movie id")?;
        let ep = episode["id"]
            .as_str()
            .and_then(|s| s.parse::<u64>().ok())
            .ok_or("AnimeHay: missing episode id")?;
        let label = episode["label"]
            .as_str()
            .map(str::to_owned)
            .unwrap_or_else(|| episode["number"].to_string());
        let result = self
            .api(
                json!({"action":"save_history","episode_id":ep,"movie_id":movie,"no_ep":label}),
                true,
            )
            .await?;
        if result == "success" || result["ok"] == true || result["success"] == true {
            Ok(())
        } else {
            Err("AnimeHay: không đồng bộ được lịch sử".into())
        }
    }
    pub async fn list(&self, kind: &str, page: u32) -> Result<Value, String> {
        if page == 0 {
            return Err("usage: page bắt đầu từ 1".into());
        }
        let body = match kind {
            "favorites" | "following" => json!({"action":"data_follow","data_follow":"[]","type_load":null,"page_now":page,"search":""}),
            "history" => json!({"action":"data_history","page_now":page}),
            "watching" | "continue-watching" => json!({"action":"continue_watching"}),
            "notifications" => {
                if page > 100 {
                    return Err("usage: notifications giới hạn 100 trang".into());
                }
                let mut cursor = 0;
                let mut seen = HashSet::new();
                for current in 1..=page {
                    let data = self.api(json!({"action":"load_noti_json","id_load_more":cursor}), true).await?;
                    let rows = data["items"].as_array().ok_or("AnimeHay: notifications thiếu items")?;
                    let more = data["has_more"] == true;
                    let next = if more {
                        Some(notification_cursor(rows, cursor, &mut seen)?)
                    } else {
                        None
                    };
                    if current == page || !more {
                        // An exhausted cursor must not masquerade as another
                        // copy of its last page when the caller asks beyond it.
                        let notifications = if current == page { rows.clone() } else { Vec::new() };
                        return Ok(json!({"success":true,"authenticated":true,"notifications":notifications,"items":[],"currentPage":page,"hasNextPage":current==page && more,"totalPages":null}));
                    }
                    cursor = next.ok_or("AnimeHay: thiếu cursor thông báo")?;
                }
                unreachable!("positive bounded notification pages always return");
            }
            _ => return Err("usage: AnimeHay account hỗ trợ favorites/following/history/watching/continue-watching/notifications".into()),
        };
        let data = self.api(body, true).await?;
        let base = self.base_url().await;
        let items = if let Some(html) = data["html"].as_str() {
            parsers::cards(html, &base)
                .into_iter()
                .map(|mut item| {
                    item["animeId"] = item["id"].clone();
                    item
                })
                .collect::<Vec<_>>()
        } else {
            data.as_array()
                .or_else(|| data["items"].as_array())
                .into_iter()
                .flatten()
                .map(|item| parsers::account_item(item, &base))
                .collect()
        };
        if !data.is_object() && !data.is_array() {
            return Err("AnimeHay: phản hồi tài khoản không hợp lệ".into());
        }
        let pages = data["pages"].as_u64().unwrap_or(1);
        let items = if u64::from(page) > pages {
            Vec::new()
        } else {
            if data["page"]
                .as_u64()
                .is_some_and(|actual| actual != u64::from(page))
            {
                return Err("AnimeHay: provider trả sai trang tài khoản; thử lại sau".into());
            }
            items
        };
        Ok(
            json!({"success":true,"authenticated":true,"items":items,"totalItems":data["total"],"totalPages":pages,"currentPage":page,"hasNextPage":u64::from(page)<pages}),
        )
    }
    pub async fn list_all(&self, kind: &str) -> Result<Value, String> {
        if kind == "notifications" {
            let mut cursor = 0;
            let mut seen = HashSet::new();
            let mut seen_cursors = HashSet::new();
            let mut items = Vec::new();
            for page in 1..=100 {
                let data = self
                    .api(
                        json!({"action":"load_noti_json","id_load_more":cursor}),
                        true,
                    )
                    .await?;
                let rows = data["items"]
                    .as_array()
                    .ok_or("AnimeHay: notifications thiếu items")?;
                for row in rows {
                    if seen.insert(row["notif_id"].to_string()) {
                        items.push(row.clone());
                    }
                }
                let more = data["has_more"] == true;
                let next = if more {
                    Some(notification_cursor(rows, cursor, &mut seen_cursors)?)
                } else {
                    None
                };
                if !more || page == 100 {
                    return Ok(
                        json!({"success":true,"authenticated":true,"items":[],"notifications":items,"currentPage":page,"totalPages":null,"hasNextPage":more,"limitReached":more}),
                    );
                }
                cursor = next.ok_or("AnimeHay: thiếu cursor thông báo")?;
            }
            unreachable!("bounded notification pages always return");
        }
        let mut result = self.list(kind, 1).await?;
        let key = if kind == "notifications" {
            "notifications"
        } else {
            "items"
        };
        let mut items = result[key].as_array().cloned().unwrap_or_default();
        let mut seen: HashSet<_> = items.iter().map(|v| v.to_string()).collect();
        let pages = result["totalPages"].as_u64().unwrap_or(100).min(100);
        for page in 2..=pages {
            if result["hasNextPage"] != true {
                break;
            }
            let next = self.list(kind, page as u32).await?;
            for item in next[key].as_array().into_iter().flatten() {
                if seen.insert(item.to_string()) {
                    items.push(item.clone());
                }
            }
            result["currentPage"] = json!(page);
            result["hasNextPage"] = next["hasNextPage"].clone();
        }
        result[key] = json!(items);
        result["limitReached"] = json!(result["hasNextPage"] == true);
        Ok(result)
    }
}
fn notification_cursor(
    rows: &[Value],
    current: u64,
    seen: &mut HashSet<u64>,
) -> Result<u64, String> {
    rows.last()
        .and_then(|row| row["notif_id"].as_u64())
        .filter(|id| *id > 0 && *id != current && seen.insert(*id))
        .ok_or_else(|| "AnimeHay: notification cursor không tiến lên".into())
}
fn auth_required() -> String {
    "auth_required: chạy nekostream --provider animehay auth login".into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    #[tokio::test]
    async fn follow_and_library_distinguish_unavailable_account_from_signed_out() {
        let dir = tempfile::tempdir().unwrap();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let server = tokio::spawn(async move {
            for _ in 0..2 {
                let (mut stream, _) = listener.accept().await.unwrap();
                let mut buffer = [0; 4096];
                let n = stream.read(&mut buffer).await.unwrap();
                assert!(buffer[..n].starts_with(b"GET / "));
                stream
                    .write_all(b"HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                    .await
                    .unwrap();
            }
        });
        let client = AnimeHayClient::new(
            json!({"providerDomains":{"animehay":base}}),
            Some(json!({"authConfirmed":true,"cookies":[]})),
            dir.path().to_owned(),
        )
        .unwrap();
        let error = client.follow_state("example-1").await.unwrap_err();
        assert!(error.starts_with("account_unavailable:"), "{error}");
        let error = client.list("following", 1).await.unwrap_err();
        assert!(error.starts_with("account_unavailable:"), "{error}");
        server.await.unwrap();
        client.set_session(None).await;
        assert_eq!(
            client.follow_state("example-1").await.unwrap_err(),
            auth_required()
        );
        assert_eq!(
            client.list("following", 1).await.unwrap_err(),
            auth_required()
        );
    }
}
