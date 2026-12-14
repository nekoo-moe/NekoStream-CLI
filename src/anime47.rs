//! Native Anime47 API client. The current site's official bundle selects
//! animevui.com/api; the site origin remains anime47.best for login/playback.
use crate::{
    anime47_parsers as parsers,
    browser::BrowserPool,
    domains::Domains,
    storage::Storage,
    transport::{Document, ErrorKind, Transport},
};
use base64::Engine;
use reqwest::header::{HeaderMap, HeaderValue};
use serde_json::{Value, json};
use std::{collections::HashSet, path::PathBuf, time::Duration};
use tokio::sync::{Mutex, RwLock};
use tokio_util::sync::CancellationToken;
use url::Url;
pub struct Anime47Client {
    transport: Transport,
    domains: Domains,
    browser: BrowserPool,
    session: RwLock<Option<Value>>,
    api_override: Option<String>,
    data_dir: PathBuf,
    // Serialize refreshes. Only a session supplied directly to a fresh store
    // may create a row. A missing row later means the user signed out.
    allow_initial_save: Mutex<bool>,
    pub cancel: CancellationToken,
}
impl Anime47Client {
    /// Anime47 stores one server-side profile status per anime.
    /// Match against the provider's numeric post ID rather than display slug,
    /// since account cards can use a different canonical slug.
    pub async fn follow_state(&self, id: &str) -> Result<Value, String> {
        if self.auth_status().await["authenticated"] != true {
            return Err(login_required("chưa đăng nhập"));
        }
        // A foreign site's numeric URL must not select an unrelated Anime47
        // post for an account mutation. Reuse the provider-origin validation.
        self.detail_url(id).await?;
        let numeric = Self::numeric_id(id)?;
        let categories = [
            "favorite",
            "watching",
            "completed",
            "on_hold",
            "dropped",
            "plan_to_watch",
        ];
        let mut statuses = Vec::new();
        for category in categories {
            for page_number in 1..=100 {
                let page = self.list_data(category, page_number).await?;
                let mut found = false;
                for item in rows(&page) {
                    let provider_id = profile_post_id(item).ok_or(
                        "Anime47: mục danh sách thiếu anime id; chưa thể xác nhận trạng thái đồng bộ",
                    )?;
                    found |= provider_id == numeric;
                }
                if found {
                    statuses.push(category);
                    break;
                }
                if u64::from(page_number) >= profile_pages(&page) {
                    break;
                }
                if page_number == 100 {
                    return Err(
                        "Anime47: danh sách vượt 100 trang; chưa thể xác nhận trạng thái theo dõi"
                            .into(),
                    );
                }
            }
        }
        let primary = statuses.first().copied();
        Ok(json!({
            "provider":"anime47",
            "animeId":id,
            "providerId":numeric,
            "following":!statuses.is_empty(),
            "listStatuses":statuses,
            "listStatus":primary,
        }))
    }

    /// Set Anime47's provider-hosted profile status, moving it from its prior list.
    /// Passing None removes the anime from its Anime47 list (unfollow).
    pub async fn set_list_status(
        &self,
        id: &str,
        status: Option<&str>,
        dry_run: bool,
    ) -> Result<Value, String> {
        let allowed = [
            "favorite",
            "watching",
            "completed",
            "on_hold",
            "dropped",
            "plan_to_watch",
        ];
        if status.is_some_and(|value| !allowed.contains(&value)) {
            return Err("usage: Anime47 status phải là favorite/watching/completed/on_hold/dropped/plan_to_watch".into());
        }
        let mut state = self.follow_state(id).await?;
        let before = state["listStatuses"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        let desired = status.map(str::to_owned);
        let current: Vec<String> = before
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect();
        let changes = match desired.as_deref() {
            Some(category) => current.len() != 1 || current[0] != category,
            None => !current.is_empty(),
        };
        if changes && !dry_run {
            if let Some(category) = desired.as_deref() {
                self.mutate_list(id, category, true).await?;
            } else {
                // Normally only one category is present. Remove every reported
                // membership defensively if the provider returns mixed state.
                for category in current.iter() {
                    self.mutate_list(id, category, false).await?;
                }
            }
            self.transport.clear_cache().await;
            state = self.follow_state(id).await?;
            let actual: Vec<String> = state["listStatuses"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect();
            let verified = desired.as_deref().map_or(actual.is_empty(), |category| {
                actual.len() == 1 && actual[0] == category
            });
            if !verified {
                return Err(
                    "Anime47: đã gửi yêu cầu nhưng trạng thái danh sách chưa được đồng bộ".into(),
                );
            }
        }
        state["targetFollowing"] = json!(status.is_some());
        state["targetListStatus"] = json!(status);
        state["changed"] = json!(changes && !dry_run);
        state["wouldChange"] = json!(changes);
        state["dryRun"] = json!(dry_run);
        Ok(state)
    }

    /// Anime47's simple follow action is its "watching" list membership.
    pub async fn set_follow(
        &self,
        id: &str,
        following: bool,
        dry_run: bool,
    ) -> Result<Value, String> {
        if following {
            let mut state = self.follow_state(id).await?;
            if state["following"] == true {
                state["targetFollowing"] = json!(true);
                state["targetListStatus"] = state["listStatus"].clone();
                state["changed"] = json!(false);
                state["wouldChange"] = json!(false);
                state["dryRun"] = json!(dry_run);
                return Ok(state);
            }
        }
        self.set_list_status(id, following.then_some("watching"), dry_run)
            .await
    }

    async fn mutate_list(&self, id: &str, status: &str, add: bool) -> Result<(), String> {
        self.ensure_token().await?;
        let post_id = Self::numeric_id(id)?
            .parse::<u64>()
            .map_err(|_| "usage: Anime47 post id không hợp lệ")?;
        let session = self
            .session
            .read()
            .await
            .clone()
            .ok_or_else(|| login_required("chưa đăng nhập"))?;
        let access_token = token(&session)
            .ok_or_else(|| login_required("phiên đăng nhập không có access token"))?;
        let path = if add {
            "/profile/add-anime"
        } else {
            "/profile/delete-anime"
        };
        let url = format!("{}{path}?lang=vi", self.api_base().await);
        let mut headers = self.headers(&url, true).await?;
        headers.insert("content-type", HeaderValue::from_static("application/json"));
        let body = json!({
            "post_id":post_id,
            "status":status,
            "type":"default",
            "access_token":access_token,
        })
        .to_string();
        let document = if add {
            self.transport
                .post_json_no_redirect(&url, headers, body, Duration::from_secs(20))
                .await
                .map_err(|e| list_mutation_error(&e))?
        } else {
            self.transport
                .delete_json(&url, headers, body, Duration::from_secs(20))
                .await
                .map_err(|e| list_mutation_error(&e))?
        };
        if !document.body.trim().is_empty() {
            let response: Value = serde_json::from_str(&document.body)
                .map_err(|e| format!("Anime47 update list JSON: {e}"))?;
            check_access(&response)?;
        }
        Ok(())
    }

    pub fn new(settings: Value, session: Option<Value>, data_dir: PathBuf) -> Result<Self, String> {
        let cancel = CancellationToken::new();
        let allow_initial_save = session.is_some()
            && Storage::new(data_dir.clone())
                .auth_session("anime47")
                .is_none();
        let api_override = std::env::var("NEKOSTREAM_ANIME47_API_BASE")
            .ok()
            .map(|s| crate::domains::normalize(&s).map(|origin| format!("{origin}/api")))
            .transpose()?;
        Ok(Self {
            transport: Transport::new(cancel.clone())?,
            domains: Domains::for_provider("anime47", &settings, data_dir.clone())?,
            browser: BrowserPool::new(data_dir.clone(), cancel.clone()),
            data_dir,
            allow_initial_save: Mutex::new(allow_initial_save),
            session: RwLock::new(session),
            api_override,
            cancel,
        })
    }
    pub async fn base_url(&self) -> String {
        self.domains.base_url().await
    }
    async fn api_base(&self) -> String {
        if let Some(api) = &self.api_override {
            return api.clone();
        }
        let base = self.base_url().await;
        if self.domains.is_manual() {
            format!("{base}/api")
        } else {
            "https://animevui.com/api".into()
        }
    }
    pub async fn shutdown(&self) {
        self.cancel.cancel();
        self.browser.shutdown().await;
    }
    pub async fn set_session(&self, session: Option<Value>) {
        *self.allow_initial_save.lock().await = false;
        *self.session.write().await = session;
        self.transport.clear_cache().await;
        self.browser.shutdown().await;
    }
    pub async fn discover(&self, force: bool) -> Value {
        let mut v = self.domains.discover(&self.transport, force).await;
        v["apiBase"] = json!(self.api_base().await);
        v
    }
    async fn headers(&self, url: &str, json: bool) -> Result<HeaderMap, String> {
        let base = self.base_url().await;
        let mut h = HeaderMap::new();
        h.insert(
            "accept",
            HeaderValue::from_static(if json {
                "application/json, text/plain, */*"
            } else {
                "text/html,application/xhtml+xml,*/*;q=0.8"
            }),
        );
        h.insert(
            "accept-language",
            HeaderValue::from_static("vi-VN,vi;q=0.9,en-US;q=0.8,en;q=0.7"),
        );
        h.insert(
            "referer",
            HeaderValue::from_str(&format!("{base}/")).map_err(|e| e.to_string())?,
        );
        h.insert(
            "origin",
            HeaderValue::from_str(&base).map_err(|e| e.to_string())?,
        );
        if let Some(s) = self.session.read().await.as_ref() {
            if let Some(token) = token(s) {
                h.insert(
                    "authorization",
                    HeaderValue::from_str(&format!("Bearer {token}")).map_err(|e| e.to_string())?,
                );
            }
            let u = Url::parse(url).map_err(|e| e.to_string())?;
            let host = u.host_str().unwrap_or("");
            let now = chrono::Utc::now().timestamp() as f64;
            let cookie = s["cookies"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter(|c| {
                            let d = c["domain"].as_str().unwrap_or("").trim_start_matches('.');
                            !d.is_empty()
                                && (host == d
                                    || (c["domain"].as_str().is_some_and(|s| s.starts_with('.'))
                                        && host.ends_with(&format!(".{d}"))))
                                && (!c["secure"].as_bool().unwrap_or(false)
                                    || u.scheme() == "https")
                                && c["expirationDate"]
                                    .as_f64()
                                    .is_none_or(|t| t <= 0.0 || t > now)
                                && cookie_path_matches(u.path(), c["path"].as_str().unwrap_or("/"))
                        })
                        .filter_map(|c| {
                            Some(format!("{}={}", c["name"].as_str()?, c["value"].as_str()?))
                        })
                        .collect::<Vec<_>>()
                        .join("; ")
                })
                .unwrap_or_default();
            if !cookie.is_empty() {
                h.insert(
                    "cookie",
                    HeaderValue::from_str(&cookie).map_err(|e| e.to_string())?,
                );
            }
        }
        Ok(h)
    }
    async fn api(&self, path: &str) -> Result<Value, String> {
        self.api_with_ttl(path, Duration::from_secs(30)).await
    }
    async fn api_with_ttl(&self, path: &str, ttl: Duration) -> Result<Value, String> {
        self.ensure_token().await?;
        let url = format!(
            "{}{path}{}lang=vi",
            self.api_base().await,
            if path.contains('?') { "&" } else { "?" }
        );
        let doc = self
            .transport
            .get(
                &url,
                self.headers(&url, true).await?,
                ttl,
                Duration::from_secs(12),
                1,
            )
            .await
            .map_err(|e| {
                if e.message == "HTTP 401"
                    || (path != "/auth/user-profile" && e.message.contains("403"))
                {
                    login_required(&e.message)
                } else {
                    e.to_string()
                }
            })?;
        let value: Value =
            serde_json::from_str(&doc.body).map_err(|e| format!("Anime47 API JSON: {e}"))?;
        check_access(&value)?;
        Ok(value)
    }
    async fn html(&self, url: &str) -> Result<Document, String> {
        match self
            .transport
            .get(
                url,
                self.headers(url, false).await?,
                Duration::from_secs(45),
                Duration::from_secs(10),
                0,
            )
            .await
        {
            Ok(d) => Ok(d),
            Err(e) if e.kind == ErrorKind::Blocked => {
                let s = self.session.read().await.clone();
                self.browser
                    .fetch(url, s.as_ref(), Duration::from_secs(30))
                    .await
            }
            Err(e) => Err(e.to_string()),
        }
    }
    pub async fn home(&self, kind: &str) -> Result<Value, String> {
        self.home_page(kind, 1).await
    }
    pub async fn home_page(&self, kind: &str, page: u32) -> Result<Value, String> {
        let path = match kind {
            "latest" => "/home-page/latest-episode-posts",
            "trending" | "hot" => "/home-page/trending-carousel",
            "upcoming" => "/home-page/upcoming",
            _ => return Err("usage: home hỗ trợ trending/latest/upcoming".into()),
        };
        let value = self.api(&format!("{path}?page={page}")).await?;
        self.cards(rows(&value)).await
    }
    /// Full filter catalog with the provider's actual total and page bounds.
    pub async fn catalog_listing(&self, kind: &str, page: u32) -> Result<Value, String> {
        let (sort, status) = match kind {
            "latest" => ("latest", ""),
            "trending" | "hot" => ("views", ""),
            "upcoming" => ("latest", "&status=upcoming"),
            _ => return Err("usage: catalog hỗ trợ latest/trending/upcoming".into()),
        };
        let data = self
            .api(&format!("/anime/filter?page={page}&sort={sort}{status}"))
            .await?;
        let items = self
            .cards(
                data.pointer("/data/posts")
                    .and_then(Value::as_array)
                    .map(Vec::as_slice)
                    .unwrap_or_else(|| rows(&data)),
            )
            .await?;
        let raw = &data["data"]["pagination"];
        let current = raw["current_page"].as_u64().unwrap_or(u64::from(page));
        let last = raw["last_page"].as_u64();
        Ok(json!({"items":items,"pagination":{
            "currentPage":current,"totalPages":last,"perPage":raw["per_page"],
            "totalItems":raw["total"],"from":raw["from"],"to":raw["to"],
            "hasNextPage":last.is_some_and(|last|current<last),
            "nextPage":last.filter(|last| current < *last).map(|_|current+1)
        }}))
    }
    pub async fn catalog_page(&self, kind: &str, page: u32) -> Result<Value, String> {
        Ok(self.catalog_listing(kind, page).await?["items"].clone())
    }
    async fn cards(&self, values: &[Value]) -> Result<Value, String> {
        let base = self.base_url().await;
        let mut out = Vec::new();
        let mut seen = HashSet::new();
        for item in values {
            let mut normalized = item
                .get("anime")
                .filter(|v| v.is_object())
                .unwrap_or(item)
                .clone();
            if normalized.get("title").is_none() {
                normalized["title"] = item
                    .get("anime_title")
                    .or_else(|| item.get("name"))
                    .cloned()
                    .unwrap_or(Value::Null);
            }
            if !["link", "canonical_url", "url"]
                .iter()
                .any(|k| normalized[*k].as_str().is_some_and(|s| !s.is_empty()))
                && let Some(id) = normalized
                    .get("anime_id")
                    .or_else(|| normalized.get("post_id"))
                    .or_else(|| normalized.get("id"))
                    .filter(|id| !id.is_null())
            {
                let id = id
                    .as_str()
                    .map(str::to_owned)
                    .unwrap_or_else(|| id.to_string());
                let slug = normalized["slug"]
                    .as_str()
                    .map(|s| format!("{s}/"))
                    .unwrap_or_default();
                normalized["link"] = json!(format!("/phim/{slug}m{id}.html"));
            }
            if normalized.get("poster").is_none() {
                normalized["poster"] = item
                    .get("posterUrl")
                    .or_else(|| item.get("image"))
                    .cloned()
                    .unwrap_or(Value::Null);
            }
            let original = normalized.clone();
            if let Some(mut card) = parsers::map_state_anime(normalized, base.clone())? {
                strip_undefined(&mut card);
                // Current filter cards use slug-numeric links; keep a stable CLI
                // identifier while preserving the exact provider URL for opening.
                if let Some(id) = original
                    .get("id")
                    .or_else(|| original.get("anime_id"))
                    .and_then(number_value)
                {
                    if let Some(slug) = original["slug"].as_str().filter(|s| !s.is_empty()) {
                        card["id"] = json!(format!("{slug}-m{}", id as u64));
                    }
                    card["providerId"] = json!(id as u64);
                }
                if let Some(link) = original["link"]
                    .as_str()
                    .or_else(|| original["canonical_url"].as_str())
                {
                    card["url"] = json!(absolutize(&base, link)?);
                }
                if let Some(description) = original["description"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .or_else(|| original["synopsis"].as_str())
                {
                    card["description"] = json!(description);
                }
                for key in ["genres", "themes"] {
                    if let Some(values) = original[key].as_array() {
                        card[key] =
                            json!(values.iter().filter_map(display_name).collect::<Vec<_>>());
                    }
                }
                for key in [
                    "type",
                    "duration",
                    "year",
                    "season",
                    "views",
                    "premiered",
                    "quality",
                    "aired",
                    "aired_from",
                    "aired_to",
                    "lang_subs",
                    "source_type",
                    "studios",
                    "producers",
                    "licensors",
                    "mal_id",
                ] {
                    if !original[key].is_null() {
                        card[key] = original[key].clone();
                    }
                }
                if !original["lang_subs"].is_null() {
                    card["subtitleLanguages"] = original["lang_subs"].clone();
                }
                if let Some(n) = number_value(&original["episodes"]["total"])
                    .or_else(|| number_value(&original["episodes"]))
                {
                    card["totalEpisodes"] = json!(n as u64);
                }
                if let Some(n) = number_value(&original["current_episode"]["number"])
                    .or_else(|| number_value(&original["current_episode"]))
                {
                    card["currentEpisode"] = json!(n as u64);
                }
                // Upstream "rating" is an age classification, not a review score.
                // The gated legacy mapper predates that API shape.
                if let Some(object) = card.as_object_mut() {
                    object.remove("rating");
                }
                if let Some(score) = number_value(&original["score"])
                    .or_else(|| number_value(&original["malScore"]).filter(|n| *n > 0.0))
                {
                    card["rating"] = json!(score);
                }
                if !original["rating"].is_null() {
                    card["contentRating"] = original["rating"].clone();
                }
                if card["id"]
                    .as_str()
                    .is_some_and(|id| seen.insert(id.to_owned()))
                {
                    out.push(card)
                }
            }
        }
        Ok(json!(out))
    }
    pub async fn search(&self, query: &str) -> Result<Value, String> {
        let query = crate::parsers::clean_search_query(query);
        if query.is_empty() {
            return Ok(json!([]));
        }
        let mut candidates = Vec::new();
        for page in 1..=3 {
            let mut params = url::form_urlencoded::Serializer::new(String::new());
            params
                .append_pair("keyword", &query)
                .append_pair("page", &page.to_string());
            let value = self
                .api(&format!("/search/full/?{}", params.finish()))
                .await?;
            let rows = rows(&value);
            if rows.is_empty() {
                break;
            }
            let cards = self.cards(rows).await?;
            candidates.extend(cards.as_array().cloned().unwrap_or_default());
            let ranked =
                crate::ranking::rank_search_results(json!(candidates), json!(query), 48.0)?;
            if ranked.len() >= 12 {
                return Ok(json!(ranked));
            }
            candidates = ranked;
        }
        Ok(json!(crate::ranking::rank_search_results(
            json!(candidates),
            json!(query),
            48.0
        )?))
    }
    fn numeric_id(id: &str) -> Result<String, String> {
        // Only the terminal post ID belongs to the anime. Titles often contain
        // earlier numbers (movie-2, season-4), which must never be mutated.
        let path = if id.starts_with("http://") || id.starts_with("https://") {
            Url::parse(id)
                .map_err(|_| "usage: URL Anime47 không hợp lệ")?
                .path()
                .to_owned()
        } else {
            id.to_owned()
        };
        let re =
            regex::Regex::new(r"(?:^m?|[-/]m?)([0-9]+)(?:\.html)?$").map_err(|e| e.to_string())?;
        re.captures(path.trim_end_matches('/'))
            .and_then(|c| c.get(1))
            .map(|m| m.as_str().to_owned())
            .ok_or("usage: Anime47 cần anime-id dạng ten-phim-m1234 hoặc ID số".into())
    }
    async fn detail_url(&self, id: &str) -> Result<String, String> {
        let base = self.base_url().await;
        if id.starts_with("http://") || id.starts_with("https://") {
            let u = Url::parse(id).map_err(|e| e.to_string())?;
            if u.origin() != Url::parse(&base).map_err(|e| e.to_string())?.origin() {
                return Err("usage: URL anime phải thuộc provider đang chọn".into());
            }
            return Ok(id.into());
        }
        if id.contains("..") || id.contains(['?', '#', '\\']) {
            return Err("usage: anime-id không hợp lệ".into());
        }
        if let Some((slug, num)) = id.rsplit_once("-m") {
            return Ok(format!("{base}/phim/{slug}/m{num}.html"));
        }
        Ok(format!("{base}/phim/{id}"))
    }
    pub async fn detail(&self, id: &str) -> Result<Value, String> {
        let numeric = Self::numeric_id(id)?;
        match self.api(&format!("/anime/info/{numeric}")).await {
            Ok(v) => {
                let data = v.get("data").filter(|d| d.is_object()).unwrap_or(&v);
                let base = self.base_url().await;
                let mut detail = self
                    .cards(std::slice::from_ref(data))
                    .await?
                    .as_array()
                    .and_then(|a| a.first())
                    .cloned()
                    .unwrap_or(json!({"id":id,"source":"anime47","title":data["title"]}));
                let genres = data["genres"]
                    .as_array()
                    .map(|a| {
                        a.iter()
                            .filter_map(|v| v.as_str().or_else(|| v["name"].as_str()))
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default();
                if let Some(description) = data["description"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .or_else(|| data["synopsis"].as_str())
                {
                    detail["description"] = json!(description);
                }
                detail["genres"] = json!(genres);
                detail["episodeCount"] = number_value(&data["episodes"]["total"])
                    .or_else(|| number_value(&data["episodes"]))
                    .map(|n| json!(n as u64))
                    .unwrap_or(Value::Null);
                for key in [
                    "year",
                    "malScore",
                    "studios",
                    "aired",
                    "duration",
                    "type",
                    "animeGroups",
                    "animeStyles",
                    "studiosProducersLicensors",
                    "videos",
                    "characters",
                    "producers",
                    "synonyms",
                    "trailer",
                    "banner",
                    "latestEpisodes",
                    "watchUrl",
                    "licensors",
                    "premiered",
                    "views",
                    "quality",
                    "season",
                    "aired_from",
                    "aired_to",
                ] {
                    if !data[key].is_null() {
                        detail[key] = data[key].clone()
                    }
                }
                if !data["images"].is_null() {
                    detail["images"] = data["images"].clone()
                }
                if data["rating"].is_string() {
                    detail["contentRating"] = data["rating"].clone();
                }
                if !data["source"].is_null() {
                    detail["sourceMaterial"] = data["source"].clone();
                }
                detail["providerMetadata"] = data.clone();
                detail["url"] = json!(if let Some(link) = data["link"].as_str() {
                    absolutize(&base, link)?
                } else {
                    self.detail_url(id).await?
                });
                Ok(detail)
            }
            Err(error) if error.starts_with("auth_required:") => Err(error),
            Err(error) => {
                let url = self.detail_url(id).await?;
                if let Ok(doc) = self.html(&url).await
                    && doc.body.contains("/ld+json")
                {
                    let mut parsed = parsers::parse_detail_from_html(
                        doc.body,
                        id.into(),
                        url,
                        self.base_url().await,
                    )?;
                    strip_undefined(&mut parsed);
                    if parsed["title"]
                        .as_str()
                        .is_some_and(|s| s != id && s != "Anime47")
                    {
                        return Ok(parsed);
                    }
                }
                Err(error)
            }
        }
    }
    pub async fn episodes(&self, id: &str) -> Result<Value, String> {
        let numeric = Self::numeric_id(id)?;
        let data = self.api(&format!("/anime/{numeric}/episodes")).await?;
        Ok(json!(parse_episodes(&data, id, &self.base_url().await)?))
    }
    pub async fn servers(&self, episode: &str) -> Result<Value, String> {
        let base = self.base_url().await;
        let url = if episode.bytes().all(|c| c.is_ascii_digit()) && !episode.is_empty() {
            format!("{base}/xem/ep-{episode}")
        } else {
            absolutize(&base, episode)?
        };
        let parsed = Url::parse(&url).map_err(|e| e.to_string())?;
        if parsed.origin() != Url::parse(&base).map_err(|e| e.to_string())?.origin() {
            return Err("usage: URL tập phim phải thuộc provider đang chọn".into());
        }
        let numeric = parsed
            .path()
            .trim_end_matches('/')
            .rsplit('-')
            .next()
            .filter(|id| !id.is_empty() && id.bytes().all(|c| c.is_ascii_digit()))
            .ok_or("usage: URL tập Anime47 thiếu episode id")?;
        let response = self.api(&format!("/anime/watch/episode/{numeric}")).await?;
        let data = response
            .get("data")
            .filter(|v| v.is_object())
            .unwrap_or(&response);
        let mut streams: Vec<_> = data["streams"].as_array().into_iter().flatten()
            .filter_map(|stream| {
                let link = stream["url"].as_str().filter(|s| !s.trim().is_empty())?;
                let kind = match stream["player_type"].as_str().unwrap_or("") {
                    "jwplayer" | "hls" => "hls",
                    "mp4" => "mp4",
                    "dash" => "dash",
                    "iframe" => "iframe",
                    _ if link.contains(".m3u8") => "hls",
                    _ if link.contains(".mp4") => "mp4",
                    _ if link.contains(".mpd") => "dash",
                    _ => "iframe",
                };
                Some(json!({
                    "name":stream["server_name"].as_str().or_else(||stream["label"].as_str()).or_else(||stream["provider"].as_str()).unwrap_or("Anime47"),
                    "embedUrl":link,"quality":stream["quality"].as_str().unwrap_or("HD"),
                    "type":kind,"source":"anime47","streamId":stream["id"],
                    "isDefault":stream["is_default"] == 1 || stream["is_default"] == true,
                    "subtitles":stream["subtitles"].as_array().cloned().unwrap_or_default(),
                    "watchUrl":url,"episodeId":numeric
                }))
            }).collect();
        streams.sort_by_key(|s| s["isDefault"] != true);
        if streams.is_empty() {
            let message = data
                .pointer("/access_mode/message")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .unwrap_or("tập phim chưa có luồng phát khả dụng");
            return Err(format!("stream_not_found: Anime47: {message}"));
        }
        Ok(json!(streams))
    }
    pub async fn resolve(&self, server: &Value) -> Result<Value, String> {
        self.ensure_token().await?;
        let base = self.base_url().await;
        let url = absolutize(
            &base,
            server["embedUrl"]
                .as_str()
                .ok_or("stream_not_found: thiếu embedUrl")?,
        )?;
        let parsed = Url::parse(&url).map_err(|e| e.to_string())?;
        if !matches!(parsed.scheme(), "http" | "https")
            || !parsed.username().is_empty()
            || parsed.password().is_some()
        {
            return Err("stream_not_found: Anime47 trả URL phát không hợp lệ".into());
        }
        let kind = server["type"].as_str().unwrap_or("iframe");
        let referer = server["watchUrl"].as_str().unwrap_or(&base);
        let media_url = if kind == "iframe" {
            url.clone()
        } else {
            media_proxy_url(&url, referer)?
        };
        let subtitles: Vec<_> = server["subtitles"].as_array().into_iter().flatten().filter_map(|track| {
            let file = track["file"].as_str()?;
            let absolute = absolutize(&base,file).ok()?;
            let wrapped = media_proxy_url(&absolute,referer).ok()?;
            Some(json!({"file":wrapped,"label":track["label"].as_str().unwrap_or("Phụ đề"),"default":track["default"] == true}))
        }).collect();
        let mut out = json!({"url":media_url,"type":kind,"quality":server["quality"].as_str().unwrap_or("HD"),"headers":{"Referer":referer,"Origin":base},"provider":"anime47","subtitles":subtitles});
        // Only provider pages need the account namespaces. Signed media URLs and
        // external iframe players must never receive the account's JWT/storage.
        if kind == "iframe"
            && parsed.origin() == Url::parse(&base).map_err(|e| e.to_string())?.origin()
            && let Some(session) = self.session.read().await.as_ref()
        {
            if session["sessionStorageState"].is_object() {
                out["sessionStorageState"] = session["sessionStorageState"].clone();
            }
            if session["localStorageState"].is_object() {
                out["localStorageState"] = session["localStorageState"].clone();
            }
        }
        Ok(out)
    }
    pub async fn genres(&self) -> Result<Value, String> {
        let value = self.api("/genres").await?;
        Ok(json!(rows(&value)))
    }
    pub async fn genre(&self, genre: &str, page: u32) -> Result<Value, String> {
        if genre.contains(['/', '?', '#', '\\']) || genre.contains("..") {
            return Err("usage: genre không hợp lệ".into());
        }
        let data = self
            .api(&format!("/genres/{genre}/anime?page={page}"))
            .await?;
        let items = data
            .pointer("/data/posts")
            .and_then(Value::as_array)
            .map(Vec::as_slice)
            .unwrap_or_else(|| rows(&data));
        self.cards(items).await
    }
    pub async fn schedule(&self) -> Result<Value, String> {
        Err("usage: Anime47 không công bố lịch tổng; lịch từng phim có trong metadata broadcast khi provider cung cấp".into())
    }
    async fn ensure_token(&self) -> Result<(), String> {
        let mut allow_initial_save = self.allow_initial_save.lock().await;
        let mut session = match self.session.read().await.clone() {
            Some(s) => s,
            None => return Ok(()),
        };
        let now = chrono::Utc::now().timestamp_millis();
        if token_expiry(&session).is_none_or(|at| at > now + 30_000) {
            return Ok(());
        }
        let store = Storage::new(self.data_dir.clone());
        let expected = store.auth_session("anime47");
        if expected.as_ref() != Some(&session) && !(expected.is_none() && *allow_initial_save) {
            return Err("session_changed".into());
        }
        if session["localStorageState"]["refresh_token_expires_at"]
            .as_str()
            .and_then(|s| s.parse::<i64>().ok())
            .is_some_and(|at| at > 0 && at <= now)
        {
            return Err(login_required("refresh token hết hạn"));
        }
        let refresh = session["localStorageState"]["refresh_token"]
            .as_str()
            .or_else(|| session["refreshToken"].as_str())
            .ok_or_else(|| login_required("access token hết hạn"))?
            .to_owned();
        let url = format!("{}/auth/refresh-token", self.api_base().await);
        let mut headers = self.headers(&url, true).await?;
        headers.remove("authorization");
        headers.insert("content-type", HeaderValue::from_static("application/json"));
        let doc = self
            .transport
            .post_form(
                &url,
                headers,
                json!({"refresh_token":refresh}).to_string(),
                Duration::from_secs(15),
            )
            .await
            .map_err(|e| {
                // Only an explicit rejection invalidates a saved login. A
                // gateway failure while refreshing can be retried later.
                if e.message == "HTTP 401" {
                    login_required("phiên đăng nhập hết hạn")
                } else {
                    format!("Anime47: không làm mới được phiên: {e}")
                }
            })?;
        let response: Value =
            serde_json::from_str(&doc.body).map_err(|e| format!("Anime47 refresh JSON: {e}"))?;
        check_access(&response)?;
        let data = response
            .get("data")
            .filter(|d| d.is_object())
            .unwrap_or(&response);
        let access = data["access_token"]
            .as_str()
            .or_else(|| data["accessToken"].as_str())
            .or_else(|| data["token"].as_str())
            .ok_or("Anime47: refresh không trả access token")?;
        session["accessToken"] = json!(access);
        session["sessionStorageState"]["access_token"] = json!(access);
        session["sessionStorageState"]["token_expires_at"] =
            json!((now + data["expires_in"].as_i64().unwrap_or(900) * 1000).to_string());
        if let Some(expiry) = data
            .get("refresh_expires_at")
            .and_then(|v| expiry_millis(v, now))
        {
            session["localStorageState"]["refresh_token_expires_at"] = json!(expiry.to_string());
        }
        if let Some(refresh) = data["refresh_token"].as_str() {
            session["localStorageState"]["refresh_token"] = json!(refresh);
        }
        if let Some(user) = data.get("user") {
            session["sessionStorageState"]["user"] = json!(user.to_string());
            session["userId"] = user["id"].clone();
        }
        session["authConfirmed"] = json!(true);
        let mut active = self.session.write().await;
        if !store.save_auth_session_if_unchanged("anime47", expected.as_ref(), session.clone())? {
            return Err("session_changed".into());
        }
        *allow_initial_save = false;
        *active = Some(session);
        drop(active);
        self.transport.clear_cache().await;
        Ok(())
    }
    pub(crate) async fn desktop_profile(&self) -> Result<Value, String> {
        if self.auth_status().await["authenticated"] != true {
            return Err(login_required("chưa đăng nhập"));
        }
        let data = self
            .api_with_ttl("/auth/user-profile", Duration::ZERO)
            .await?;
        let payload = data.get("data").unwrap_or(&data);
        let u = payload.get("user").unwrap_or(payload);
        if !u["id"].as_u64().is_some_and(|id| id > 0)
            && !u["id"]
                .as_str()
                .is_some_and(|s| !matches!(s.trim(), "" | "0"))
        {
            return Err("profile_missing".into());
        }
        let string = |keys: &[&str]| {
            keys.iter()
                .find_map(|k| u[k].as_str().map(str::trim).filter(|s| !s.is_empty()))
        };
        Ok(json!({
            "authenticated":true,
            "userId":u["id"],
            "username":string(&["username"]),
            "userDisplayName":string(&["display_name", "nickname", "name", "username"]),
            "userAvatarUrl":string(&["avatar_url", "avatar", "photo_url"]),
            "joinedDate":string(&["created_at"]),
        }))
    }
    pub async fn auth_status(&self) -> Value {
        let s = self.session.read().await;
        let logged = s.as_ref().is_some_and(|s| {
            s["authConfirmed"] == true
                && (token(s).is_some() || s["cookies"].as_array().is_some_and(|c| !c.is_empty()))
        });
        json!({"provider":"anime47","authenticated":logged,"userDisplayName":s.as_ref().map(|s|&s["userDisplayName"]),"userId":s.as_ref().map(|s|&s["userId"])})
    }
    pub async fn login(&self) -> Result<Value, String> {
        let base = self.base_url().await;
        let session = self.browser.login_provider(&base, "anime47").await?;
        self.set_session(Some(session.clone())).await;
        Ok(session)
    }
    async fn list_data(&self, kind: &str, page: u32) -> Result<Value, String> {
        if self.auth_status().await["authenticated"] != true {
            return Err(login_required("chưa đăng nhập"));
        }
        let path = match kind {
            "history" => format!("/profile/history/all?status=history&page={page}"),
            "notifications" => format!("/notifications?page={page}"),
            "favorites" | "favorite" | "watching" | "completed" | "plan_to_watch" | "following"
            | "on_hold" | "dropped" => {
                let status = match kind {
                    "following" => "watching",
                    "favorites" => "favorite",
                    _ => kind,
                };
                let stored = self
                    .session
                    .read()
                    .await
                    .as_ref()
                    .and_then(|s| s.get("userId"))
                    .cloned();
                let uid = if let Some(uid) = stored.filter(|v| !v.is_null()) {
                    uid
                } else {
                    let user = self.api("/auth/user-profile").await?;
                    user["id"].as_str().map(|s| json!(s)).unwrap_or_else(|| {
                        user.get("id")
                            .or_else(|| user.pointer("/data/id"))
                            .or_else(|| user.pointer("/user/id"))
                            .or_else(|| user.pointer("/data/user/id"))
                            .cloned()
                            .unwrap_or(Value::Null)
                    })
                };
                if uid.is_null() {
                    return Err("Anime47 profile không có user id".into());
                }
                let uid = uid
                    .as_str()
                    .map(str::to_owned)
                    .unwrap_or_else(|| uid.to_string());
                format!("/profile/{uid}/list?status={status}&page={page}")
            }
            _ => return Err("usage: danh sách không được hỗ trợ".into()),
        };
        // Account lists are live state, including changes made on the website.
        let data = self.api_with_ttl(&path, Duration::ZERO).await?;
        if !has_rows(&data) {
            return Err(
                "Anime47: phản hồi danh sách không hợp lệ; chưa thể xác nhận trạng thái đồng bộ"
                    .into(),
            );
        }
        Ok(data)
    }
    pub async fn list(&self, kind: &str, page: u32) -> Result<Value, String> {
        let data = self.list_data(kind, page).await?;
        let items = if kind == "notifications" {
            json!([])
        } else {
            self.cards(rows(&data)).await?
        };
        let mut result = json!({"success":true,"authenticated":true,"items":items,"totalPages":profile_pages(&data),"currentPage":page});
        if kind == "notifications" {
            result["notifications"] = json!(rows(&data))
        } else if let Some(items) = result["items"].as_array_mut() {
            for item in items {
                item["animeId"] = item["id"].clone();
            }
        }
        Ok(result)
    }
    pub async fn list_all(&self, kind: &str) -> Result<Value, String> {
        let mut result = self.list(kind, 1).await?;
        let pages = result["totalPages"].as_u64().unwrap_or(1).min(100);
        let key = if kind == "notifications" {
            "notifications"
        } else {
            "items"
        };
        let mut items = result[key].as_array().cloned().unwrap_or_default();
        let mut seen: HashSet<String> = items.iter().map(|i| i["id"].to_string()).collect();
        for page in 2..=pages {
            let next = self.list(kind, page as u32).await?;
            let rows = next[key].as_array().cloned().unwrap_or_default();
            if rows.is_empty() {
                break;
            }
            for row in rows {
                if seen.insert(row["id"].to_string()) {
                    items.push(row)
                }
            }
            result["currentPage"] = json!(page)
        }
        result[key] = json!(items);
        result["limitReached"] = json!(result["totalPages"].as_u64().unwrap_or(1) > pages);
        Ok(result)
    }
}
fn display_name(value: &Value) -> Option<&str> {
    value
        .as_str()
        .or_else(|| value["name"].as_str())
        .or_else(|| value["titles"]["en"].as_str())
        .or_else(|| value["titles"]["ja"].as_str())
        .or_else(|| value["slug"].as_str())
}
fn number_value(v: &Value) -> Option<f64> {
    v.as_f64()
        .or_else(|| v.as_str().and_then(|s| s.parse::<f64>().ok()))
        .filter(|n| n.is_finite() && *n > 0.0)
}
fn expiry_millis(v: &Value, now: i64) -> Option<i64> {
    if let Some(n) = v
        .as_i64()
        .or_else(|| v.as_str().and_then(|s| s.parse().ok()))
    {
        Some(if n > 1_000_000_000_000 {
            n
        } else {
            now + n * 1000
        })
    } else {
        v.as_str()
            .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
            .map(|d| d.timestamp_millis())
    }
}
fn cookie_path_matches(request: &str, path: &str) -> bool {
    request == path
        || (request.starts_with(path)
            && (path.ends_with('/') || request.as_bytes().get(path.len()) == Some(&b'/')))
}
fn token(session: &Value) -> Option<&str> {
    session["accessToken"]
        .as_str()
        .filter(|s| !s.is_empty())
        .or_else(|| {
            ["sessionStorageState", "localStorageState"]
                .iter()
                .find_map(|store| {
                    ["access_token", "token", "auth_token", "authToken"]
                        .iter()
                        .find_map(|k| session[*store][*k].as_str().filter(|s| !s.is_empty()))
                })
        })
}
fn token_expiry(session: &Value) -> Option<i64> {
    for store in ["sessionStorageState", "localStorageState"] {
        if let Some(n) = session[store]["token_expires_at"]
            .as_str()
            .and_then(|s| s.parse::<i64>().ok())
        {
            return Some(n);
        }
    }
    token(session)
        .and_then(|t| t.split('.').nth(1))
        .and_then(|s| {
            base64::engine::general_purpose::URL_SAFE_NO_PAD
                .decode(s)
                .ok()
        })
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        .and_then(|v| v["exp"].as_i64())
        .map(|n| n * 1000)
}
fn list_mutation_error(error: &crate::transport::TransportError) -> String {
    if error.message.contains("401") || error.message.contains("403") {
        login_required("phiên đăng nhập hết hạn hoặc không có quyền cập nhật danh sách")
    } else {
        format!("Anime47: không cập nhật được danh sách: {error}")
    }
}
fn login_required(message: &str) -> String {
    format!("auth_required: Anime47: {message}; chạy nekostream --provider anime47 auth login")
}
fn check_access(v: &Value) -> Result<(), String> {
    if v["success"] == false {
        let message = v["message"].as_str().unwrap_or("provider từ chối truy cập");
        if v["code"] == "PRIVATE_MODE" || message.to_lowercase().contains("đăng nhập") {
            Err(login_required(message))
        } else {
            Err(format!("Anime47 API: {message}"))
        }
    } else {
        Ok(())
    }
}
fn profile_post_id(value: &Value) -> Option<String> {
    let anime = value
        .get("anime")
        .filter(|v| v.is_object())
        .unwrap_or(value);
    ["anime_id", "post_id", "id"].iter().find_map(|key| {
        anime[*key].as_u64().map(|id| id.to_string()).or_else(|| {
            anime[*key]
                .as_str()
                .filter(|id| !id.is_empty() && id.bytes().all(|c| c.is_ascii_digit()))
                .map(str::to_owned)
        })
    })
}
fn profile_pages(value: &Value) -> u64 {
    [
        "/pagination/last_page",
        "/data/pagination/last_page",
        "/data/last_page",
        "/meta/last_page",
        "/last_page",
        "/totalPages",
    ]
    .iter()
    .find_map(|path| value.pointer(path).and_then(Value::as_u64))
    .unwrap_or(1)
}
fn has_rows(v: &Value) -> bool {
    v.is_array()
        || [
            "/results",
            "/data",
            "/items",
            "/data/data",
            "/data/items",
            "/data/posts",
        ]
        .iter()
        .any(|path| v.pointer(path).is_some_and(Value::is_array))
}
fn rows(v: &Value) -> &[Value] {
    v.as_array()
        .or_else(|| v["results"].as_array())
        .or_else(|| v["data"].as_array())
        .or_else(|| v["items"].as_array())
        .or_else(|| v.pointer("/data/data").and_then(Value::as_array))
        .or_else(|| v.pointer("/data/items").and_then(Value::as_array))
        .or_else(|| v.pointer("/data/posts").and_then(Value::as_array))
        .map(Vec::as_slice)
        .unwrap_or(&[])
}
fn media_proxy_url(raw: &str, referer: &str) -> Result<String, String> {
    let url = Url::parse(raw).map_err(|e| e.to_string())?;
    if !matches!(url.scheme(), "http" | "https")
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return Err("stream_not_found: invalid media URL".into());
    }
    // Explicit local provider fixtures run directly; production never proxies
    // loopback requests or arbitrary URLs through the trusted player protocol.
    if url
        .host_str()
        .is_some_and(|h| matches!(h, "127.0.0.1" | "localhost" | "[::1]"))
    {
        return Ok(url.to_string());
    }
    let mut wrapped = Url::parse("nekostream-media://proxy").map_err(|e| e.to_string())?;
    wrapped
        .query_pairs_mut()
        .append_pair("url", raw)
        .append_pair("referer", referer);
    Ok(wrapped.to_string())
}
fn absolutize(base: &str, value: &str) -> Result<String, String> {
    Url::parse(base)
        .and_then(|b| b.join(value))
        .map(|u| u.to_string())
        .map_err(|e| e.to_string())
}
fn strip_undefined(v: &mut Value) {
    if let Some(o) = v.as_object_mut() {
        o.retain(|_, v| v.get("$undefined") != Some(&json!(true)));
    }
}
/// Current API adds teams and groups. Normalize URLs correctly here instead of
/// inheriting the reference parser's reversed absolutizeUrl arguments.
fn parse_episodes(data: &Value, anime_id: &str, base: &str) -> Result<Vec<Value>, String> {
    let mut out = Vec::new();
    let mut pending = vec![data];
    while let Some(node) = pending.pop() {
        if let Some(a) = node.as_array() {
            pending.extend(a.iter().rev());
            continue;
        }
        if !node.is_object() {
            continue;
        }
        if let Some(number) = node["number"]
            .as_f64()
            .or_else(|| node["episodeNumber"].as_f64())
            .or_else(|| node["number"].as_str().and_then(|s| s.parse().ok()))
            .or_else(|| number_value(&node["episodeNumber"]))
            .or_else(|| number_value(&node["sort_number"]))
            .or_else(|| number_value(&node["name"]))
        {
            let href = if let Some(link) = node["link"].as_str() {
                absolutize(base, link)?
            } else {
                let slug = anime_id.rsplit_once("-m").map(|s| s.0).unwrap_or(anime_id);
                let eid = node["id"]
                    .as_str()
                    .map(str::to_owned)
                    .unwrap_or_else(|| node["id"].to_string());
                format!("{base}/xem/{slug}/ep-{number}-{eid}")
            };
            out.push(json!({"id":href,"href":href,"animeId":anime_id,"number":if number.fract()==0.0 {json!(number as u64)} else {json!(number)},"title":node["title"].as_str().map(str::to_owned).unwrap_or_else(||format!("Tập {number}")),"source":"anime47","thumbnail":node["thumbnail"]}));
            continue;
        }
        for key in ["data", "teams", "groups", "episodes"] {
            if let Some(child) = node.get(key) {
                pending.push(child)
            }
        }
    }
    let mut seen = HashSet::new();
    out.retain(|e| seen.insert(e["number"].to_string()));
    out.sort_by(|a, b| {
        a["number"]
            .as_f64()
            .unwrap_or(0.0)
            .total_cmp(&b["number"].as_f64().unwrap_or(0.0))
    });
    Ok(out)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn private_mode_is_actionable() {
        let e = check_access(
            &json!({"success":false,"code":"PRIVATE_MODE","message":"Vui lòng đăng nhập"}),
        )
        .unwrap_err();
        assert!(e.starts_with("auth_required:"));
        assert!(e.contains("--provider anime47 auth login"));
    }
    #[test]
    fn groups_keep_real_episode_links() {
        let v = json!({"teams":[{"groups":[{"episodes":[{"number":2,"link":"/xem/one-piece/ep-2-92"},{"number":1,"link":"/xem/one-piece/ep-1-91"}]}]}]});
        let e = parse_episodes(&v, "one-piece-m7667", "https://anime47.best").unwrap();
        assert_eq!(e[0]["id"], "https://anime47.best/xem/one-piece/ep-1-91");
        assert_eq!(e[1]["number"], 2);
    }
    #[test]
    fn ids_and_token() {
        assert_eq!(
            Anime47Client::numeric_id("one-piece-m7667").unwrap(),
            "7667"
        );
        assert_eq!(
            Anime47Client::numeric_id("https://anime47.best/phim/one-piece/m7667.html").unwrap(),
            "7667"
        );
        assert_eq!(
            Anime47Client::numeric_id("tank-chair-11306").unwrap(),
            "11306"
        );
        assert_eq!(
            Anime47Client::numeric_id("https://anime47.best/phim/tank-chair-11306").unwrap(),
            "11306"
        );
        assert!(Anime47Client::numeric_id("bad").is_err());
        assert_eq!(
            token(&json!({"localStorageState":{"access_token":"secret"}})),
            Some("secret")
        );
    }
}
