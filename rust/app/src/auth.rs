//! Provider account flows use the same session-scoped pooled Chromium adapter.
use crate::{
    avs::{AvsClient, now},
    parsers::parse_value,
};
use futures_util::{StreamExt, stream};
use serde_json::{Value, json};
impl AvsClient {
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
            "favorites" => "/tu-phim/",
            "history" => "/lich-su/",
            "following" => "/theo-doi/",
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
        let doc = self.html(&url).await?;
        if doc.final_url.contains("/login") || doc.final_url.contains("/dang-nhap") {
            return Ok(
                json!({"success":false,"authenticated":false,"items":[],"error":"Phiên đăng nhập hết hạn; đăng nhập lại"}),
            );
        }
        let items = parse_value("account", &doc.body, "", &base, now());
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
