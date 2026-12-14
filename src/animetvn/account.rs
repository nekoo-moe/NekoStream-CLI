//! AnimeTVN account cabinet and browser-cookie history, mirroring mylist.js.
use super::AnimeTvnClient;
use crate::{animetvn_parsers as parsers, storage::Storage};
use regex::Regex;
use scraper::{ElementRef, Html, Selector};
use serde_json::{Value, json};
use std::{collections::HashSet, sync::LazyLock, time::Duration};
use url::Url;

static SHELF_STATUS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\s*\{\s*status:\s*([012])\s*,").expect("constant shelf status"));
static LIST_BUTTON: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\s*listButton\(\s*'((?:\\.|[^'\\])*)'\s*,\s*(true|false)\s*,")
        .expect("constant list button")
});

fn select(pattern: &str) -> Selector {
    Selector::parse(pattern).expect("constant AnimeTVN account selector")
}
fn text(node: ElementRef<'_>) -> String {
    node.text()
        .collect::<Vec<_>>()
        .join(" ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}
fn auth_required() -> String {
    "auth_required: AnimeTVN cần đăng nhập; chạy nekostream --provider animetvn auth login".into()
}
fn authenticated(html: &str) -> bool {
    let doc = Html::parse_document(html);
    doc.select(&select(
        ".logged-in-header-box .nav-logout[href],.logged-in-header-box a[href$='/logout'],header form[action$='/dang-xuat'][method='post']",
    ))
    .next()
    .is_some()
}
fn profile(html: &str, base: &str) -> Option<Value> {
    if !authenticated(html) {
        return None;
    }
    let doc = Html::parse_document(html);
    let cabinet_node = doc
        .select(&select(
            "a.nav-playlist[href],.logged-in-header-box a[href*='/list-cua-ban/'],header a[href*='/list-cua-ban/']",
        ))
        .next()?;
    let cabinet = cabinet_node.value().attr("href")?;
    let base_url = Url::parse(base).ok()?;
    let url = base_url.join(cabinet).ok()?;
    if url.origin() != base_url.origin()
        || !url
            .path()
            .trim_start_matches("/index.php")
            .starts_with("/list-cua-ban/")
    {
        return None;
    }
    let id = parsers::identifier(url.as_str());
    let user_id = parsers::numeric_id(&id)?;
    let username = id.strip_prefix(&format!("f{user_id}-")).unwrap_or("");
    let avatar = doc
        .select(&select(".logged-in-header-box img.header-avatar[src],header button[aria-label='Tài khoản'] img[src]"))
        .next()
        .and_then(|n| n.value().attr("src"))
        .and_then(|raw| base_url.join(raw).ok())
        .filter(|u| matches!(u.scheme(), "http" | "https"))
        .map(|u| u.to_string());
    let display = cabinet_node
        .parent()
        .and_then(ElementRef::wrap)
        .and_then(|parent| parent.select(&select("p")).next())
        .map(text)
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| username.to_owned());
    Some(
        json!({"userId":user_id,"username":username,"userDisplayName":display,"userAvatarUrl":avatar,"cabinetUrl":url.as_str()}),
    )
}
fn status_name(raw: &str) -> Option<&'static str> {
    match raw {
        "chuaxem" => Some("plan_to_watch"),
        "dangxem" => Some("watching"),
        "daxem" => Some("completed"),
        _ => None,
    }
}
fn cabinet_items(html: &str, base: &str) -> Result<Vec<Value>, String> {
    let doc = Html::parse_document(html);
    let Some(table) = doc.select(&select(".tbl-auth-list-film")).next() else {
        if let Some(section) = doc
            .select(&select("main#noi-dung > section"))
            .find(|section| {
                section
                    .select(&select("h1"))
                    .next()
                    .is_some_and(|heading| text(heading) == "Tủ phim của bạn")
            })
        {
            if let Some(shelf) = section.select(&select("ul.shelf")).next() {
                let mut rows = Vec::new();
                let mut seen = HashSet::new();
                for row in shelf.select(&select("li[data-id]")) {
                    let film = row
                        .value()
                        .attr("data-id")
                        .and_then(|id| id.parse::<u64>().ok())
                        .filter(|id| *id > 0)
                        .ok_or("AnimeTVN: kho phim thiếu film ID")?;
                    let link = row
                        .select(&select("a[href*='/thong-tin-phim/'][title]"))
                        .next()
                        .or_else(|| row.select(&select("a[href*='/thong-tin-phim/']")).next())
                        .ok_or("AnimeTVN: hàng kho phim thiếu URL phim")?;
                    let url = link
                        .value()
                        .attr("href")
                        .and_then(|raw| parsers::provider_url(base, raw))
                        .ok_or("AnimeTVN: URL kho phim không hợp lệ")?;
                    let id = parsers::identifier(&url);
                    if parsers::numeric_id(&id) != Some(film) {
                        return Err("AnimeTVN: film ID và trạng thái kho phim không khớp".into());
                    }
                    let status = SHELF_STATUS
                        .captures(row.value().attr("x-data").unwrap_or(""))
                        .and_then(|captures| match &captures[1] {
                            "0" => Some("plan_to_watch"),
                            "1" => Some("watching"),
                            "2" => Some("completed"),
                            _ => None,
                        })
                        .ok_or("AnimeTVN: trạng thái kho phim không hợp lệ")?;
                    let title = link
                        .value()
                        .attr("title")
                        .filter(|title| !title.trim().is_empty())
                        .map(str::to_owned)
                        .unwrap_or_else(|| text(link));
                    let thumbnail = row
                        .select(&select("img[src]"))
                        .next()
                        .and_then(|node| node.value().attr("src"))
                        .and_then(|raw| parsers::absolute(base, raw));
                    if seen.insert(film) {
                        rows.push(json!({"id":id,"animeId":id,"providerId":film,"source":"animetvn","title":title,"animeTitle":title,"thumbnail":thumbnail,"url":url,"following":true,"listStatus":status,"status":status,"episodeId":null,"episodeLabel":null,"episodeUrl":null}));
                    }
                }
                return Ok(rows);
            }
            if section
                .select(&select("p"))
                .any(|node| text(node) == "Kệ này còn trống.")
                && section
                    .select(&select("a[href*='/thong-tin-phim/']"))
                    .next()
                    .is_none()
            {
                return Ok(Vec::new());
            }
            return Err(
                "AnimeTVN: không tìm thấy kho phim tài khoản; provider có thể đã đổi giao diện"
                    .into(),
            );
        }
        // An empty cabinet has only this heading in its content row. Do not
        // mistake that documented state for changed markup, or turn an error
        // page / unrecognized nonempty cabinet into an empty success.
        let empty = doc
            .select(&select(".content.parent-content .row2"))
            .any(|row| {
                row.select(&select("h1.main_page_title"))
                    .next()
                    .is_some_and(|heading| text(heading) == "Danh sách phim của bạn")
                    && text(row) == "Danh sách phim của bạn"
                    && row
                        .select(&select("table, tr, a[href*='/thong-tin-phim/']"))
                        .next()
                        .is_none()
            });
        if empty {
            return Ok(Vec::new());
        }
        return Err(
            "AnimeTVN: không tìm thấy kho phim tài khoản; provider có thể đã đổi giao diện".into(),
        );
    };
    let origin = Url::parse(base).map_err(|_| "AnimeTVN: invalid origin")?;
    let mut items = Vec::new();
    let mut seen = HashSet::new();
    for row in table.select(&select("tr[id^='ffilm-']")) {
        let link = row
            .select(&select("a[href*='/thong-tin-phim/']"))
            .next()
            .ok_or("AnimeTVN: hàng kho phim thiếu URL phim")?;
        let raw = link
            .value()
            .attr("href")
            .ok_or("AnimeTVN: kho phim thiếu href")?;
        let url = origin
            .join(raw)
            .map_err(|_| "AnimeTVN: URL kho phim không hợp lệ")?;
        if url.origin() != origin.origin() {
            return Err("AnimeTVN: kho phim chứa URL khác domain".into());
        }
        let id = parsers::identifier(url.as_str());
        let film = parsers::numeric_id(&id).ok_or("AnimeTVN: kho phim thiếu film ID")?;
        let button = row
            .select(&select("button.btnViewed[data-phimid][data-text]"))
            .next()
            .ok_or("AnimeTVN: kho phim thiếu trạng thái xem")?;
        if button
            .value()
            .attr("data-phimid")
            .and_then(|s| s.parse::<u64>().ok())
            != Some(film)
        {
            return Err("AnimeTVN: film ID và trạng thái kho phim không khớp".into());
        }
        let status = status_name(button.value().attr("data-text").unwrap_or(""))
            .ok_or("AnimeTVN: trạng thái kho phim không hợp lệ")?;
        let title = link
            .value()
            .attr("title")
            .filter(|s| !s.trim().is_empty())
            .map(str::to_owned)
            .unwrap_or_else(|| text(link));
        let thumbnail = row
            .select(&select("img[src]"))
            .next()
            .and_then(|n| n.value().attr("src"))
            .and_then(|s| parsers::absolute(base, s));
        let episode = row.select(&select("a.list-ep-now[href]")).next();
        let episode_url = episode
            .and_then(|n| n.value().attr("href"))
            .and_then(|s| parsers::absolute(base, s));
        if seen.insert(film) {
            items.push(json!({"id":id,"animeId":id,"providerId":film,"source":"animetvn","title":title,"animeTitle":title,"thumbnail":thumbnail,"url":url.as_str(),"following":true,"listStatus":status,"status":status,"episodeId":episode_url.as_deref().map(parsers::identifier),"episodeLabel":episode.map(text),"episodeUrl":episode_url}));
        }
    }
    Ok(items)
}
fn notifications(html: &str, base: &str) -> Result<Vec<Value>, String> {
    let doc = Html::parse_document(html);
    if doc.select(&select("main#noi-dung > section")).any(|section| {
        section.select(&select("h1")).next().is_some_and(|heading|text(heading)=="Thông báo")
            && section.select(&select("p")).any(|node|text(node)=="Bạn chưa có thông báo nào. Thêm phim vào tủ phim để nhận thông báo khi có tập mới.")
    }) {
        return Ok(Vec::new());
    }
    let list = doc
        .select(&select("#page_list_notifications"))
        .next()
        .ok_or("AnimeTVN: không tìm thấy danh sách thông báo")?;
    let mut rows = Vec::new();
    for node in list.select(&select("li:not(.no_notification)")) {
        let message = text(node);
        if message.is_empty() {
            continue;
        }
        let link = node.select(&select("a[href]")).next();
        let url = link
            .and_then(|n| n.value().attr("href"))
            .and_then(|s| parsers::absolute(base, s));
        let id = node
            .value()
            .attr("data-id")
            .or_else(|| node.value().attr("id"))
            .map(str::to_owned)
            .unwrap_or_else(|| format!("{}:{message}", url.as_deref().unwrap_or("")));
        rows.push(
            json!({"id":id,"message":message,"title":link.map(text),"url":url,"source":"animetvn"}),
        );
    }
    Ok(rows)
}

fn history_items(html: &str, base: &str) -> Result<Vec<Value>, String> {
    let document = Html::parse_document(html);
    if document
        .select(&select(".history-films-wrap"))
        .next()
        .is_none()
    {
        let section = document
            .select(&select("main#noi-dung > section"))
            .find(|section| {
                section
                    .select(&select("h1"))
                    .next()
                    .is_some_and(|heading| text(heading) == "Lịch sử xem phim")
            })
            .ok_or("AnimeTVN: không tìm thấy lịch sử trình duyệt")?;
        let mut items = Vec::new();
        let mut seen = HashSet::new();
        for row in section.select(&select("div")) {
            let Some(movie) = row.select(&select("a[href*='/thong-tin-phim/']")).next() else {
                continue;
            };
            let url = movie
                .value()
                .attr("href")
                .and_then(|raw| parsers::provider_url(base, raw))
                .ok_or("AnimeTVN: URL phim trong lịch sử không hợp lệ")?;
            let id = parsers::identifier(&url);
            let film = parsers::numeric_id(&id).ok_or("AnimeTVN: lịch sử thiếu film ID")?;
            if !seen.insert(film) {
                continue;
            }
            let resume = row
                .select(&select("a[href*='/xem-phim/']"))
                .next()
                .ok_or("AnimeTVN: lịch sử thiếu tập xem tiếp")?;
            let episode_url = resume
                .value()
                .attr("href")
                .and_then(|raw| parsers::provider_url(base, raw))
                .ok_or("AnimeTVN: URL lịch sử không hợp lệ")?;
            let title = row
                .select(&select("a[href*='/thong-tin-phim/'] span"))
                .next()
                .map(text)
                .unwrap_or_default();
            let thumbnail = row
                .select(&select("img[src]"))
                .next()
                .and_then(|node| node.value().attr("src"))
                .and_then(|raw| parsers::absolute(base, raw));
            items.push(json!({"id":id,"animeId":id,"providerId":film,"source":"animetvn","title":title,"animeTitle":title,"thumbnail":thumbnail,"url":url,"episodeId":parsers::identifier(&episode_url),"episodeUrl":episode_url,"episodeLabel":text(resume)}));
        }
        return Ok(items);
    }
    let mut items = Vec::new();
    let mut seen = HashSet::new();
    for row in document.select(&select(".film-list .item")) {
        let film = row
            .select(&select(".del-history[data-id]"))
            .next()
            .and_then(|node| node.value().attr("data-id"))
            .and_then(|raw| raw.parse::<u64>().ok())
            .ok_or("AnimeTVN: lịch sử thiếu film ID")?;
        let link = row
            .select(&select(".history-continue-watching[href]"))
            .next()
            .ok_or("AnimeTVN: lịch sử thiếu tập xem tiếp")?;
        let url = link
            .value()
            .attr("href")
            .and_then(|raw| parsers::provider_url(base, raw))
            .ok_or("AnimeTVN: URL lịch sử không hợp lệ")?;
        let title = row
            .select(&select(".title"))
            .next()
            .map(text)
            .unwrap_or_default();
        let label = link
            .select(&select(".r"))
            .next()
            .map(text)
            .unwrap_or_default();
        let thumbnail = row
            .select(&select("img[src]"))
            .next()
            .and_then(|node| node.value().attr("src"))
            .and_then(|raw| parsers::absolute(base, raw));
        // The history template only exposes a numeric movie ID and a watch
        // link. Keep that movie ID distinct from the episode's own f-ID.
        let id = format!("f{film}-anime");
        if seen.insert(film) {
            items.push(json!({"id":id,"animeId":id,"providerId":film,"source":"animetvn","title":title,"animeTitle":title,"thumbnail":thumbnail,"episodeId":parsers::identifier(&url),"episodeUrl":url,"episodeLabel":label}));
        }
    }
    Ok(items)
}

impl AnimeTvnClient {
    pub(crate) async fn desktop_profile(&self) -> Result<Value, String> {
        if self.session.read().await.is_none() {
            return Err(auth_required());
        }
        let doc = self.header_page(Duration::ZERO).await?;
        if let Some(mut user) = profile(&doc.body, &self.base_url().await) {
            user["authenticated"] = json!(true);
            return Ok(user);
        }
        let login = select("a[href*='/dang-nhap'], form[action*='/dang-nhap']");
        if doc.final_url.contains("/dang-nhap")
            || Html::parse_document(&doc.body)
                .select(&login)
                .next()
                .is_some()
        {
            return Err(auth_required());
        }
        Err("profile_missing".into())
    }
    async fn account_profile(&self) -> Result<Value, String> {
        if self.session.read().await.is_none() {
            return Err(auth_required());
        }
        let doc = self.header_page(Duration::ZERO).await?;
        profile(&doc.body, &self.base_url().await).ok_or_else(auth_required)
    }
    async fn cabinet(&self) -> Result<(Vec<Value>, Value), String> {
        let user = self.account_profile().await?;
        let url = user["cabinetUrl"]
            .as_str()
            .ok_or("AnimeTVN: missing cabinet URL")?;
        let doc = self.html(url, Duration::ZERO).await?;
        if !authenticated(&doc.body) {
            return Err(auth_required());
        }
        let items = cabinet_items(&doc.body, &self.base_url().await)?;
        let pagination = parsers::pagination(&doc.body, 1, items.len());
        // Current cabinet renders all rows on one page. Do not silently miss
        // memberships if a future provider revision introduces pagination.
        if pagination["hasNextPage"] == true {
            return Err(
                "AnimeTVN: kho phim đã có phân trang; cần cập nhật trình đọc tài khoản".into(),
            );
        }
        Ok((items, user))
    }
    pub async fn auth_status(&self) -> Value {
        if self.session.read().await.is_none() {
            return json!({"provider":"animetvn","authenticated":false});
        }
        match self.account_profile().await {
            Ok(mut user) => {
                user.as_object_mut()
                    .expect("profile object")
                    .remove("cabinetUrl");
                user["provider"] = json!("animetvn");
                user["authenticated"] = json!(true);
                user
            }
            Err(error) if error.starts_with("auth_required:") => {
                json!({"provider":"animetvn","authenticated":false})
            }
            Err(error) => {
                json!({"provider":"animetvn","authenticated":false,"checkFailed":true,"error":error})
            }
        }
    }
    pub async fn login(&self) -> Result<Value, String> {
        let base = self.origin().await;
        let session = self.browser.login_provider(&base, "animetvn").await?;
        self.confirm_login(session).await
    }
    pub async fn login_credentials(&self, username: &str, password: &str) -> Result<Value, String> {
        if username.trim().is_empty() || password.is_empty() {
            return Err("usage: AnimeTVN cần tên đăng nhập và password-file không rỗng".into());
        }
        let base = self.origin().await;
        let session = self
            .browser
            .login_credentials(&base, "animetvn", username, password)
            .await?;
        self.confirm_login(session).await
    }
    async fn confirm_login(&self, mut session: Value) -> Result<Value, String> {
        self.set_session(Some(session.clone())).await;
        match self.account_profile().await {
            Ok(user) => {
                for key in ["userId", "username", "userDisplayName", "userAvatarUrl"] {
                    session[key] = user[key].clone();
                }
                self.set_session(Some(session.clone())).await;
                Ok(session)
            }
            Err(error) => {
                self.set_session(None).await;
                Err(error)
            }
        }
    }
    pub async fn follow_state(&self, id: &str) -> Result<Value, String> {
        let _guard = self.follow_updates.lock().await;
        self.read_follow_state(id).await.map(|(state, _)| state)
    }
    async fn read_follow_state(&self, id: &str) -> Result<(Value, Option<String>), String> {
        let path = Self::detail_path(id)?;
        let doc = self.html(&path, Duration::ZERO).await?;
        if !authenticated(&doc.body) {
            return Err(auth_required());
        }
        let base = self.base_url().await;
        let (film, following, modern_route) = {
            let html = Html::parse_document(&doc.body);
            let legacy = html.select(&select(".addToList[data-id]")).next();
            if let Some(button) = legacy {
                let film = button
                    .value()
                    .attr("data-id")
                    .and_then(|s| s.parse::<u64>().ok())
                    .ok_or("AnimeTVN: film ID theo dõi không hợp lệ")?;
                (
                    film,
                    button
                        .value()
                        .classes()
                        .any(|c| c == "film_already_in_like"),
                    None,
                )
            } else {
                let captures = html
                    .select(&select("button[x-data]"))
                    .find_map(|node| LIST_BUTTON.captures(node.value().attr("x-data")?))
                    .ok_or("AnimeTVN: thiếu trạng thái theo dõi của phim")?;
                // Read only the advertised static arguments, never evaluate Alpine scripts.
                let route = parsers::provider_url(&base, &captures[1].replace("\\/", "/"))
                    .ok_or("AnimeTVN: URL theo dõi không hợp lệ")?;
                let route_url =
                    Url::parse(&route).map_err(|_| "AnimeTVN: URL theo dõi không hợp lệ")?;
                let film = route_url
                    .path()
                    .strip_prefix("/tu-phim/")
                    .and_then(|id| id.parse::<u64>().ok())
                    .filter(|id| *id > 0)
                    .ok_or("AnimeTVN: film ID theo dõi không hợp lệ")?;
                (film, &captures[2] == "true", Some(route))
            }
        };
        let canonical = parsers::identifier(&doc.final_url);
        if parsers::numeric_id(&canonical) != Some(film) {
            return Err("AnimeTVN: film ID không khớp trang chi tiết".into());
        }
        let (items, _) = self.cabinet().await?;
        let row = items
            .iter()
            .find(|v| v["providerId"].as_u64() == Some(film));
        if row.is_some() != following {
            return Err(
                "AnimeTVN: trạng thái theo dõi và kho phim không nhất quán; thử kiểm tra lại"
                    .into(),
            );
        }
        Ok((
            json!({"animeId":canonical,"providerId":film,"provider":"animetvn","following":following,"listStatus":row.map(|v|v["listStatus"].clone()),"listStatuses":row.map(|v|vec![v["listStatus"].clone()]).unwrap_or_default()}),
            modern_route,
        ))
    }
    pub async fn set_follow(
        &self,
        id: &str,
        following: bool,
        dry_run: bool,
    ) -> Result<Value, String> {
        let _guard = self.follow_updates.lock().await;
        self.update_follow(id, following, dry_run).await
    }
    async fn update_follow(
        &self,
        id: &str,
        following: bool,
        dry_run: bool,
    ) -> Result<Value, String> {
        let (mut state, modern_route) = self.read_follow_state(id).await?;
        let change = state["following"] != following;
        if change && !dry_run {
            let film = state["providerId"]
                .as_u64()
                .ok_or("AnimeTVN: missing film ID")?;
            let response = if let Some(route) = modern_route {
                // This endpoint toggles membership. Send it once and reconcile
                // the resulting state even if its response is lost.
                self.ajax_json(&route, &json!({})).await
            } else {
                let (route, key) = if following {
                    ("/ajax/likefilm", "addid")
                } else {
                    ("/ajax/removeFFilm", "filmid")
                };
                let body = url::form_urlencoded::Serializer::new(String::new())
                    .append_pair(key, &film.to_string())
                    .finish();
                self.ajax(route, Some(&body)).await
            };
            self.transport.clear_cache().await;
            let confirmed = self.read_follow_state(id).await?.0;
            if confirmed["following"] != following {
                response?;
                return Err("AnimeTVN: provider chưa cập nhật theo dõi; chạy follow --check để kiểm tra lại".into());
            }
            state = confirmed;
        }
        state["desiredFollowing"] = json!(following);
        state["changed"] = json!(change && !dry_run);
        state["wouldChange"] = json!(change);
        state["dryRun"] = json!(dry_run);
        Ok(state)
    }
    pub async fn set_list_status(
        &self,
        id: &str,
        status: Option<&str>,
        dry_run: bool,
    ) -> Result<Value, String> {
        let Some(desired) = status else {
            return self.set_follow(id, false, dry_run).await;
        };
        if !["plan_to_watch", "watching", "completed"].contains(&desired) {
            return Err("usage: AnimeTVN --status hỗ trợ plan_to_watch/watching/completed".into());
        }
        let _guard = self.follow_updates.lock().await;
        let (mut state, modern_route) = self.read_follow_state(id).await?;
        let change = state["following"] != true || state["listStatus"] != desired;
        if change && !dry_run {
            if state["following"] != true {
                state = self.update_follow(id, true, false).await?;
            }
            let film = state["providerId"]
                .as_u64()
                .ok_or("AnimeTVN: missing film ID")?;
            if let Some(route) = modern_route {
                if state["listStatus"] != desired {
                    let status = match desired {
                        "watching" => 1,
                        "completed" => 2,
                        _ => 0,
                    };
                    let response = self
                        .ajax_json(&format!("{route}/trang-thai"), &json!({"status":status}))
                        .await;
                    state = self.read_follow_state(id).await?.0;
                    if state["listStatus"] != desired {
                        response?;
                        return Err("AnimeTVN: provider chưa cập nhật trạng thái xem".into());
                    }
                }
            } else {
                // Clear the previous mutually-exclusive category first. Each write
                // is sent once, with a fresh state read even after a lost response.
                if let Some(current) = state["listStatus"].as_str().map(str::to_owned)
                    && current != desired
                    && current != "plan_to_watch"
                {
                    let route = if current == "watching" {
                        "/ajax/watchingFFilm"
                    } else {
                        "/ajax/viewedFFilm"
                    };
                    let body = format!("add_id=0&remove_id={film}");
                    let response = self.ajax(route, Some(&body)).await;
                    state = self.read_follow_state(id).await?.0;
                    if state["listStatus"] == current {
                        response?;
                        return Err("AnimeTVN: chưa xóa trạng thái xem trước đó".into());
                    }
                }
                if desired != "plan_to_watch" && state["listStatus"] != desired {
                    let route = if desired == "watching" {
                        "/ajax/watchingFFilm"
                    } else {
                        "/ajax/viewedFFilm"
                    };
                    let body = format!("add_id={film}&remove_id=0");
                    let response = self.ajax(route, Some(&body)).await;
                    state = self.read_follow_state(id).await?.0;
                    if state["listStatus"] != desired {
                        response?;
                        return Err("AnimeTVN: provider chưa cập nhật trạng thái xem".into());
                    }
                }
                if state["listStatus"] != desired {
                    return Err("AnimeTVN: không xác nhận được trạng thái xem trên provider".into());
                }
            }
        }
        state["desiredStatus"] = json!(desired);
        state["changed"] = json!(change && !dry_run);
        state["wouldChange"] = json!(change);
        state["dryRun"] = json!(dry_run);
        Ok(state)
    }
    pub async fn record_watch(&self, id: &str, episode: &Value) -> Result<(), String> {
        let film = parsers::numeric_id(id)
            .or_else(|| id.parse::<u64>().ok().filter(|id| *id > 0))
            .ok_or("AnimeTVN: lịch sử thiếu film ID")?;
        let ep = episode["providerId"]
            .as_u64()
            .or_else(|| episode["id"].as_str().and_then(parsers::numeric_id))
            .ok_or("AnimeTVN: lịch sử thiếu episode ID")?;
        let _guard = self.follow_updates.lock().await;
        let base = Url::parse(&self.base_url().await).map_err(|_| "AnimeTVN: invalid origin")?;
        let mut active_session = self.session.write().await;
        let mut session = active_session
            .clone()
            .unwrap_or_else(|| json!({"provider":"animetvn","authConfirmed":false,"cookies":[]}));
        let history_cookie = session["cookies"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|c| c["name"] == "animetvn_saved_films1");
        let mut rows = history_cookie
            .and_then(|c| c["value"].as_str())
            .and_then(|s| serde_json::from_str::<Vec<String>>(s).ok())
            .unwrap_or_default();
        rows.retain(|row| {
            row.split_once('|')
                .is_some_and(|(old, _)| old != film.to_string())
        });
        rows.insert(0, format!("{film}|{ep}"));
        rows.truncate(100);
        let value =
            serde_json::to_string(&rows).map_err(|_| "AnimeTVN: không mã hóa được lịch sử")?;
        let expiry = chrono::Utc::now().timestamp() + 365 * 24 * 60 * 60;
        let cookie = json!({"name":"animetvn_saved_films1","value":value,"domain":base.host_str(),"path":"/","secure":base.scheme()=="https","expirationDate":expiry});
        let cookies = session["cookies"]
            .as_array_mut()
            .ok_or("AnimeTVN: session cookie không hợp lệ")?;
        cookies.retain(|c| c["name"] != "animetvn_saved_films1");
        cookies.push(cookie);
        session["provider"] = json!("animetvn");
        let store = Storage::new(self.data_dir.clone());
        if !store.save_auth_session_if_unchanged(
            "animetvn",
            active_session.as_ref(),
            session.clone(),
        )? {
            return Ok(());
        }
        self.cookies.add_cookie_str(
            &format!(
                "animetvn_saved_films1={value}; Path=/; Max-Age=31536000{}",
                if base.scheme() == "https" {
                    "; Secure"
                } else {
                    ""
                }
            ),
            &base,
        );
        *active_session = Some(session);
        drop(active_session);
        self.transport.clear_cache().await;
        Ok(())
    }
    pub async fn list(&self, kind: &str, page: u32) -> Result<Value, String> {
        if page == 0 {
            return Err("usage: page bắt đầu từ 1".into());
        }
        if kind == "history" {
            return self.history_list(page).await;
        }
        if kind == "notifications" {
            self.account_profile().await?;
            let document = self.html("/thong-bao", Duration::ZERO).await?;
            if !authenticated(&document.body) {
                return Err(auth_required());
            }
            let rows = notifications(&document.body, &self.base_url().await)?;
            let info = parsers::pagination(&document.body, 1, rows.len());
            let pages = info["totalPages"].as_u64().unwrap_or(1).max(1);
            let (document, rows) = if page > 1 && u64::from(page) <= pages {
                let doc = self
                    .html(&format!("/thong-bao?page={page}"), Duration::ZERO)
                    .await?;
                if !authenticated(&doc.body) {
                    return Err(auth_required());
                }
                let rows = notifications(&doc.body, &self.base_url().await)?;
                (doc, rows)
            } else {
                (document, if page == 1 { rows } else { Vec::new() })
            };
            if u64::from(page) <= pages
                && parsers::pagination(&document.body, page, rows.len())["currentPage"] != page
            {
                return Err("AnimeTVN: provider trả sai trang thông báo".into());
            }
            return Ok(
                json!({"success":true,"authenticated":true,"items":[],"notifications":rows,"currentPage":page,"totalPages":pages,"hasNextPage":u64::from(page)<pages}),
            );
        }
        let status = match kind { "favorites"|"following"=>None,"watching"|"continue-watching"=>Some("watching"),"completed"=>Some("completed"),"plan_to_watch"=>Some("plan_to_watch"),_=>return Err("usage: AnimeTVN account hỗ trợ favorites/following/watching/completed/plan_to_watch/history/notifications".into()) };
        let (mut items, _) = self.cabinet().await?;
        if let Some(status) = status {
            items.retain(|item| item["listStatus"] == status);
        }
        let total = items.len();
        if page > 1 {
            items.clear();
        }
        Ok(
            json!({"success":true,"authenticated":true,"items":items,"currentPage":page,"totalPages":1,"totalItems":total,"hasNextPage":false}),
        )
    }
    async fn history_list(&self, page: u32) -> Result<Value, String> {
        let doc = self.html("/lich-su", Duration::ZERO).await?;
        let mut items = history_items(&doc.body, &self.base_url().await)?;
        let total = items.len();
        if page > 1 {
            items.clear();
        }
        Ok(
            json!({"success":true,"authenticated":authenticated(&doc.body),"items":items,"historyScope":"browser-cookie","currentPage":page,"totalPages":1,"totalItems":total,"hasNextPage":false}),
        )
    }
    pub async fn list_all(&self, kind: &str) -> Result<Value, String> {
        let mut result = self.list(kind, 1).await?;
        let key = if kind == "notifications" {
            "notifications"
        } else {
            "items"
        };
        let mut items = result[key]
            .as_array()
            .cloned()
            .ok_or("AnimeTVN: danh sách tài khoản không hợp lệ")?;
        let mut seen: HashSet<_> = items.iter().map(|v| v["id"].to_string()).collect();
        let pages = result["totalPages"].as_u64().unwrap_or(1);
        let mut page = 2;
        while result["hasNextPage"] == true && page <= pages.min(100) {
            let next = self.list(kind, page as u32).await?;
            let rows = next[key]
                .as_array()
                .ok_or("AnimeTVN: phân trang tài khoản không hợp lệ")?;
            let before = items.len();
            for item in rows {
                if seen.insert(item["id"].to_string()) {
                    items.push(item.clone());
                }
            }
            if items.len() == before && next["hasNextPage"] == true {
                return Err("AnimeTVN: phân trang tài khoản bị lặp".into());
            }
            result["currentPage"] = json!(page);
            result["hasNextPage"] = next["hasNextPage"].clone();
            page += 1;
        }
        result[key] = json!(items);
        result["limitReached"] = json!(result["hasNextPage"] == true);
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::default_settings;

    #[tokio::test]
    async fn record_watch_preserves_logout_and_replacement() {
        let dir = tempfile::tempdir().unwrap();
        let store = Storage::new(dir.path().to_owned());
        let original = json!({
            "provider":"animetvn", "authConfirmed":true, "userId":"original", "cookies":[]
        });
        store
            .save_auth_session("animetvn", original.clone())
            .unwrap();
        let client = AnimeTvnClient::new(
            default_settings(),
            store.auth_session("animetvn"),
            dir.path().to_owned(),
        )
        .unwrap();
        let episode = json!({"providerId":42});

        store.clear_auth_session("animetvn").unwrap();
        client.record_watch("1", &episode).await.unwrap();
        assert_eq!(store.auth_session("animetvn"), None);
        assert_eq!(client.session.read().await.as_ref(), Some(&original));

        let replacement = json!({
            "provider":"animetvn", "authConfirmed":true, "userId":"replacement", "cookies":[]
        });
        store
            .save_auth_session("animetvn", replacement.clone())
            .unwrap();
        client.record_watch("1", &episode).await.unwrap();
        assert_eq!(store.auth_session("animetvn"), Some(replacement));
        assert_eq!(client.session.read().await.as_ref(), Some(&original));
    }

    #[tokio::test]
    async fn record_watch_saves_guest_history_when_session_is_unchanged() {
        let dir = tempfile::tempdir().unwrap();
        let store = Storage::new(dir.path().to_owned());
        let client = AnimeTvnClient::new(default_settings(), None, dir.path().to_owned()).unwrap();

        client
            .record_watch("1", &json!({"providerId":41}))
            .await
            .unwrap();
        client
            .record_watch("2", &json!({"providerId":42}))
            .await
            .unwrap();
        let guest = store.auth_session("animetvn").unwrap();
        assert_eq!(guest["authConfirmed"], false);
        assert_eq!(guest["cookies"][0]["name"], "animetvn_saved_films1");
        assert_eq!(guest["cookies"][0]["value"], r#"["2|42","1|41"]"#);
    }
}
