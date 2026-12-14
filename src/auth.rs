//! Provider account flows use the same session-scoped pooled Chromium adapter.
use crate::transport::Document;
use crate::{
    avs::{AvsClient, now},
    parsers::parse_value,
};
use futures_util::{StreamExt, stream};
use reqwest::header::HeaderValue;
use serde_json::{Value, json};
use std::time::Duration;
impl AvsClient {
    /// Read the same remote bookmark state used by the website's YHDBookmark.load.
    pub async fn follow_state(&self, id: &str) -> Result<Value, String> {
        let _guard = self.follow_updates.lock().await;
        self.read_follow_state(id).await
    }
    async fn read_follow_state(&self, id: &str) -> Result<Value, String> {
        if self.auth_status().await["authenticated"] != true {
            return Err(avs_login_required());
        }
        let base = self.base_url().await;
        let doc = self
            .fresh_account_html(&Self::detail_path(&base, id)?)
            .await?;
        let film_id = avs_bookmark_film(&doc)?;
        let base = url::Url::parse(&doc.final_url)
            .map_err(|e| e.to_string())?
            .origin()
            .ascii_serialization();
        let data = self.bookmark_request(&base, &film_id, None).await?;
        let following = match data.get("status") {
            Some(Value::Number(n)) if n.as_u64() == Some(1) => true,
            Some(Value::Number(n)) if n.as_u64() == Some(0) => false,
            Some(Value::String(s)) if s == "1" => true,
            Some(Value::String(s)) if s == "0" => false,
            _ => return Err("AnimeVietsub: phản hồi trạng thái theo dõi không hợp lệ".into()),
        };
        let anime_id = url::Url::parse(&doc.final_url)
            .ok()
            .and_then(|url| {
                url.path()
                    .strip_prefix("/phim/")
                    .map(|p| p.trim_matches('/').to_owned())
            })
            .filter(|id| !id.is_empty())
            .unwrap_or_else(|| id.to_owned());
        Ok(
            json!({"animeId":anime_id,"providerId":film_id,"following":following,"provider":"animevietsub"}),
        )
    }
    pub async fn set_follow(
        &self,
        id: &str,
        following: bool,
        dry_run: bool,
    ) -> Result<Value, String> {
        let _guard = self.follow_updates.lock().await;
        let mut state = self.read_follow_state(id).await?;
        let change = state["following"] != following;
        if change && !dry_run {
            let film_id = state["providerId"]
                .as_str()
                .ok_or("AnimeVietsub: thiếu film id")?;
            let response = self
                .bookmark_request(&self.base_url().await, film_id, Some(following))
                .await;
            // Even a lost response may have applied. Never replay a mutation;
            // reconcile against a fresh server read before reporting its result.
            self.clear_account_cache().await;
            let confirmed = self.read_follow_state(id).await;
            match confirmed {
                Ok(current) if current["following"] == following => state = current,
                Ok(_) => {
                    response?;
                    return Err(
                        "AnimeVietsub: provider chưa cập nhật theo dõi; thử kiểm tra lại".into(),
                    );
                }
                Err(error) => return Err(error),
            }
        }
        state["desiredFollowing"] = json!(following);
        state["changed"] = json!(change && !dry_run);
        state["wouldChange"] = json!(change);
        state["dryRun"] = json!(dry_run);
        Ok(state)
    }
    async fn bookmark_request(
        &self,
        base: &str,
        film_id: &str,
        update: Option<bool>,
    ) -> Result<Value, String> {
        let mut url =
            url::Url::parse(&format!("{base}/ajax/notification")).map_err(|e| e.to_string())?;
        url.query_pairs_mut()
            .append_pair("Bookmark", "true")
            .append_pair("filmId", film_id)
            // The provider exposes mutations as GETs. Avoid browser/proxy caches.
            .append_pair(
                "_",
                &chrono::Utc::now()
                    .timestamp_nanos_opt()
                    .unwrap_or_default()
                    .to_string(),
            );
        if let Some(following) = update {
            url.query_pairs_mut()
                .append_pair("type", if following { "add" } else { "remove" });
        }
        let url = url.to_string();
        let doc = if update.is_none() {
            self.ajax(&url, None).await?
        } else if self.account_uses_browser(base).await {
            // Fresh account HTML establishes the route before any mutation.
            // Never replay a write after an uncertain transport/browser error.
            let session = self.session.read().await.clone();
            self.browser
                .ajax(base, &url, None, session.as_ref())
                .await?
        } else {
            let mut headers = self.headers(&url).await?;
            headers.insert(
                "x-requested-with",
                HeaderValue::from_static("XMLHttpRequest"),
            );
            headers.insert(
                "cache-control",
                HeaderValue::from_static("no-cache, no-store"),
            );
            self.transport
                .get_no_redirect(&url, headers, Duration::from_secs(20))
                .await
                .map_err(|error| error.to_string())?
        };
        if doc.final_url.contains("/login") || doc.final_url.contains("/dang-nhap") {
            return Err(avs_login_required());
        }
        let data: Value = serde_json::from_str(&doc.body).map_err(|_| {
            "AnimeVietsub: phản hồi theo dõi không phải JSON; đăng nhập lại bằng auth login"
                .to_string()
        })?;
        if update.is_some() && data["status"] != 1 && data["status"] != "1" {
            return Err(avs_login_required());
        }
        Ok(data)
    }
    pub(crate) async fn desktop_profile(&self) -> Result<Value, String> {
        if self.auth_status().await["authenticated"] != true {
            return Err(avs_login_required());
        }
        let base = self.base_url().await;
        let doc = self
            .fresh_account_html(&format!("{base}/account/info/?tab=hoso"))
            .await?;
        if doc.final_url.contains("/login") || doc.final_url.contains("/dang-nhap") {
            return Err(avs_login_required());
        }
        // The compatibility parser also matches generic member links and
        // avatars. A public comments page is not a signed-in profile.
        let html = scraper::Html::parse_document(&doc.body);
        let editor = scraper::Selector::parse(
            ".upe-handle, #upe-current-username, #upe-fullname, .upe-name, #upe-avatar-img",
        )
        .expect("constant profile selector");
        if html.select(&editor).next().is_none() && !avs_remote_authenticated(&doc) {
            let login = scraper::Selector::parse("a[href*='/dang-nhap'], form[action*='/login']")
                .expect("constant login selector");
            if html.select(&login).next().is_some() {
                return Err(avs_login_required());
            }
            return Err("profile_missing".into());
        }
        // Preserve protocol-relative avatar URLs for the shared resolver.
        let mut user = parse_value("profile", &doc.body, "", "", now());
        if !["userId", "username", "userDisplayName"]
            .iter()
            .any(|k| user.get(k).is_some())
        {
            return Err("profile_missing".into());
        }
        if let Some(joined) = user["joinedDate"]
            .as_str()
            .and_then(|s| s.strip_prefix("Tham gia "))
        {
            user["joinedDate"] = json!(joined);
        }
        user["authenticated"] = json!(true);
        Ok(user)
    }
    pub async fn auth_status(&self) -> Value {
        let session = self.session.read().await;
        match session.as_ref() {
            None => json!({"provider":"animevietsub","authenticated":false}),
            Some(session) => {
                let now = chrono::Utc::now().timestamp() as f64;
                let valid = session["cookies"].as_array().is_some_and(|cs| {
                    cs.iter().any(|c| {
                        !c["value"].as_str().unwrap_or("").is_empty()
                            && c["expirationDate"]
                                .as_f64()
                                .is_none_or(|t| t <= 0.0 || t > now)
                    })
                });
                json!({"provider":"animevietsub","authenticated":valid&&session["authConfirmed"].as_bool().unwrap_or(false),"userDisplayName":session["userDisplayName"],"username":session["username"],"userAvatarUrl":session["userAvatarUrl"]})
            }
        }
    }
    pub async fn login(&self) -> Result<Value, String> {
        // Select a verified live origin before opening the visible login page.
        // A challenge can itself require login, so preflight failure must not
        // prevent the user from continuing in the visible browser.
        if !self.domains.is_manual() {
            let base = self.base_url().await;
            let _ = self.html(&format!("{base}/")).await;
        }
        let base = self.base_url().await;
        let mut session = self.browser.login(&base).await?;
        let html = session
            .as_object_mut()
            .and_then(|m| m.remove("profileHtml"))
            .and_then(|v| v.as_str().map(str::to_owned))
            .unwrap_or_default();
        let profile = parse_value("profile", &html, "", &base, now());
        if let (Some(target), Some(source)) = (session.as_object_mut(), profile.as_object()) {
            for (key, value) in source {
                target.insert(key.clone(), value.clone());
            }
        }
        // set_session also destroys the login browser, preventing cookie leakage to a subsequent anonymous session.
        self.set_session(Some(session.clone())).await;
        Ok(session)
    }
    pub async fn list(&self, kind: &str, page: u32) -> Result<Value, String> {
        if self.session.read().await.is_none() {
            return Ok(
                json!({"success":false,"authenticated":false,"items":[],"error":"Chưa đăng nhập AnimeVietsub"}),
            );
        }
        let base = self.base_url().await;
        let path = match kind {
            // The website's Theo dõi bookmarks are the authenticated Tủ phim.
            // /theo-doi/ currently renders the public homepage, not this list.
            "favorites" | "following" => "/tu-phim/",
            "history" => "/lich-su/",
            "notifications" => "/account/info/?tab=thongbao",
            _ => return Err("danh sách hỗ trợ favorites/history/following/notifications".into()),
        };
        let url = if kind == "notifications" {
            format!("{base}{path}&page={}", page.max(1))
        } else if page > 1 {
            format!("{base}{}/trang-{page}.html", path.trim_end_matches('/'))
        } else {
            format!("{base}{path}")
        };
        let remote_bookmarks = matches!(kind, "favorites" | "following");
        let doc = if remote_bookmarks {
            self.fresh_account_html(&url).await?
        } else {
            self.html(&url).await?
        };
        if doc.final_url.contains("/login") || doc.final_url.contains("/dang-nhap") {
            return Ok(
                json!({"success":false,"authenticated":false,"items":[],"error":"Phiên đăng nhập hết hạn; đăng nhập lại"}),
            );
        }
        let account_html = if remote_bookmarks {
            if !avs_remote_authenticated(&doc) {
                return Err(avs_login_required());
            }
            let document = scraper::Html::parse_document(&doc.body);
            let selector =
                scraper::Selector::parse("#box-grid-container").expect("constant userbox selector");
            document.select(&selector).next().map(|el| el.html())
                .ok_or("AnimeVietsub: không tìm thấy Tủ phim tài khoản; provider có thể đã đổi giao diện")?
        } else {
            doc.body.clone()
        };
        let items = parse_value("account", &account_html, "", &base, now());
        let pagination = parse_value("pagination", &doc.body, "", &base, now());
        let mut result = json!({"success":true,"authenticated":true,"items":items});
        if let (Some(target), Some(source)) = (result.as_object_mut(), pagination.as_object()) {
            for (key, value) in source {
                target.insert(key.clone(), value.clone());
            }
        }
        Ok(result)
    }
    pub async fn list_all(&self, kind: &str) -> Result<Value, String> {
        let first = self.list(kind, 1).await?;
        if first["success"] != true {
            return Ok(first);
        }
        let declared_pages = first["totalPages"]
            .as_f64()
            .filter(|n| n.is_finite() && *n >= 1.0)
            .unwrap_or(1.0);
        let pages = declared_pages.min(100.0) as u64;
        let mut result = first;
        let mut items = result["items"].as_array().cloned().unwrap_or_default();
        let mut seen: std::collections::HashSet<_> = items
            .iter()
            .filter_map(|i| i["animeId"].as_str().map(str::to_owned))
            .collect();
        // Bound prefetch and preserve page order; Transport keeps the same
        // per-host reservation for these reads and BrowserPool reuses its process.
        let mut pending = stream::iter(2..=pages)
            .map(|page| async move { (page, self.list(kind, page as u32).await) })
            .buffered(2);
        let mut completed = 1;
        while let Some((page, next)) = pending.next().await {
            let next = next?;
            if next["success"] != true {
                return Err(format!("không lấy được trang {page}"));
            }
            let next_items = next["items"].as_array().cloned().unwrap_or_default();
            if next_items.is_empty() {
                break;
            }
            completed = page;
            for item in next_items {
                let id = item["animeId"].as_str().unwrap_or("").to_owned();
                if id.is_empty() || seen.insert(id) {
                    items.push(item)
                }
            }
        }
        result["items"] = json!(items);
        result["currentPage"] = json!(completed);
        result["limitReached"] = json!(declared_pages > pages as f64);
        Ok(result)
    }
}

fn avs_login_required() -> String {
    "auth_required: phiên AnimeVietsub chưa đăng nhập hoặc hết hạn; chạy nekostream --provider animevietsub auth login".into()
}

fn avs_bookmark_film(doc: &Document) -> Result<String, String> {
    let html = scraper::Html::parse_document(&doc.body);
    if !avs_remote_authenticated(doc) {
        return Err(avs_login_required());
    }
    let bookmark = scraper::Selector::parse(".tools-box-bookmark[data-filmid]")
        .expect("constant bookmark selector");
    html.select(&bookmark)
        .next()
        .and_then(|el| el.value().attr("data-filmid"))
        .filter(|id| {
            id.parse::<u64>().is_ok_and(|n| n > 0) && id.bytes().all(|b| b.is_ascii_digit())
        })
        .map(str::to_owned)
        .ok_or_else(|| "not_found: trang AnimeVietsub thiếu phim hoặc film id theo dõi".into())
}

fn avs_remote_authenticated(doc: &Document) -> bool {
    let html = scraper::Html::parse_document(&doc.body);
    let auth = scraper::Selector::parse(".Login .user-name-text, .Login a[href*=\"/thoat\"], a[href*=\"/account/logout\"], a[href*=\"dang-xuat\"]").expect("constant auth selector");
    !doc.final_url.contains("/login")
        && !doc.final_url.contains("/dang-nhap")
        && html.select(&auth).next().is_some()
}
