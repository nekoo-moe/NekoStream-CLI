//! Provider lists and follow actions. The UI receives only the title, exact
//! episode identifier (when supplied) and verified membership information.
use crate::{
    protocol::{Card, HistoryItem},
    worker::display::{card, field},
};
use nekostream::provider::ProviderClient;
use serde_json::Value;

type Choice = (&'static str, &'static str);
const FOLLOWING: Choice = ("following", "Đang theo dõi");
const HISTORY: Choice = ("history", "Lịch sử tài khoản");
const NOTIFICATIONS: Choice = ("notifications", "Thông báo");
const WATCHING: Choice = ("watching", "Đang xem");
const COMPLETED: Choice = ("completed", "Hoàn thành");
const ON_HOLD: Choice = ("on_hold", "Tạm ngưng");
const DROPPED: Choice = ("dropped", "Bỏ dở");
const PLANNED: Choice = ("plan_to_watch", "Dự định xem");
const VIEWED: Choice = ("completed", "Đã xem");
const UNWATCHED: Choice = ("plan_to_watch", "Chưa xem");

/// Show each list once. For example, AnimeHay maps both `watching` and
/// `continue-watching` to the same API call, and both bookmarks to `data_follow`.
pub fn lists(provider: &str) -> &'static [Choice] {
    match provider {
        "animevietsub" => &[FOLLOWING, HISTORY, NOTIFICATIONS],
        "anime47" => &[
            ("favorites", "Yêu thích"),
            WATCHING,
            COMPLETED,
            ON_HOLD,
            DROPPED,
            PLANNED,
            HISTORY,
            NOTIFICATIONS,
        ],
        "animehay" => &[FOLLOWING, HISTORY, WATCHING, NOTIFICATIONS],
        "animetvn" => &[
            ("favorites", "Tủ phim"),
            ("history", "Lịch sử trình duyệt"),
            WATCHING,
            VIEWED,
            UNWATCHED,
            NOTIFICATIONS,
        ],
        _ => &[],
    }
}

pub fn statuses(provider: &str) -> &'static [Choice] {
    match provider {
        "anime47" => &[
            ("favorite", "Yêu thích"),
            WATCHING,
            COMPLETED,
            ON_HOLD,
            DROPPED,
            PLANNED,
        ],
        "animetvn" => &[UNWATCHED, WATCHING, VIEWED],
        _ => &[],
    }
}

pub fn guest_list(provider: &str, kind: &str) -> bool {
    provider == "animetvn" && kind == "history"
}

#[derive(Clone, Debug, Default)]
pub struct LibraryPage {
    pub items: Vec<HistoryItem>,
    pub next: Option<u32>,
}

pub async fn load(
    client: &ProviderClient,
    kind: &str,
    page: u32,
    all: bool,
) -> Result<LibraryPage, String> {
    if page == 0 {
        return Err("invalid_page".into());
    }
    if !guest_list(client.id(), kind) {
        let session = client.auth_status().await;
        if session["checkFailed"] == true {
            return Err("account_unavailable".into());
        }
        if session["authenticated"] != true {
            return Err("auth_required:".into());
        }
    }
    let data = if all {
        client.list_all(kind).await?
    } else {
        client.list(kind, page).await?
    };
    library_page(client.id(), kind, &data, page, all)
}

fn library_page(
    provider: &str,
    kind: &str,
    data: &Value,
    page: u32,
    all: bool,
) -> Result<LibraryPage, String> {
    if data["authenticated"] == false && !guest_list(provider, kind) {
        return Err("auth_required:".into());
    }
    if data["success"] != true {
        return Err("invalid_data".into());
    }
    let notifications = kind == "notifications";
    // AnimeVietsub parses notifications as account cards. The other sources
    // return a dedicated array of notifications with an unrelated row ID.
    let items = if notifications && provider != "animevietsub" {
        data["notifications"]
            .as_array()
            .ok_or("invalid_data")?
            .iter()
            .filter_map(notification)
            .collect()
    } else {
        data["items"]
            .as_array()
            .ok_or("invalid_data")?
            .iter()
            .filter_map(|item| title_item(provider, item))
            .collect()
    };
    // AnimeVietsub pages are represented as integral JSON floats. AnimeHay
    // notifications use a cursor, so only hasNextPage is known in advance.
    let more = data["hasNextPage"].as_bool().unwrap_or_else(|| {
        data["totalPages"]
            .as_f64()
            .is_some_and(|n| n > f64::from(page) && n.fract() == 0.0)
    });
    let next = page
        .checked_add(1)
        .filter(|_| !all && more && !(provider == "animehay" && notifications && page >= 100));
    Ok(LibraryPage { items, next })
}

fn title_item(provider: &str, item: &Value) -> Option<HistoryItem> {
    let id = field(item, &["animeId", "id"])?;
    let mut card = card(item, id);
    if let Some(label) = field(item, &["episodeTitle"]).filter(|s| *s != "Tập") {
        card.meta = label.to_owned();
    } else if let Some((_, label)) = statuses(provider)
        .iter()
        .find(|(key, _)| item["listStatus"] == *key)
        && field(item, &["episodeLabel"]).is_none()
    {
        card.meta = (*label).to_owned();
    }
    if let Some(percent) = item["progressPercent"]
        .as_f64()
        .filter(|n| (0.0..=100.0).contains(n))
    {
        if !card.meta.is_empty() {
            card.meta.push_str(" · ");
        }
        card.meta.push_str(&format!("{percent:.0}%"));
    }
    let episode_id = field(item, &["episodeId"])
        .or_else(|| match provider {
            "animevietsub" => avs_episode_id(item, id),
            _ => None,
        })
        .unwrap_or_default()
        .to_owned();
    Some(HistoryItem { card, episode_id })
}

/// AVS returns only the resume link on account pages. The last numeric part
/// of a tap-<label>-<id>.html link is data-id. Never infer it from a title,
/// episode number or the latest release displayed on the card.
fn avs_episode_id<'a>(item: &'a Value, anime_id: &str) -> Option<&'a str> {
    let url = field(item, &["resumeUrl"])?;
    let path = url.split(['?', '#']).next()?.trim_end_matches('/');
    let (parent, filename) = path.rsplit_once('/')?;
    if parent.rsplit('/').next()? != anime_id && !parent.ends_with("/xem-phim") {
        return None;
    }
    let (label, id) = filename
        .strip_suffix(".html")?
        .strip_prefix("tap-")?
        .rsplit_once('-')?;
    (!label.is_empty() && !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit())).then_some(id)
}

fn notification(row: &Value) -> Option<HistoryItem> {
    let title = field(row, &["title", "notif_title", "animeTitle"]);
    let message = field(
        row,
        &["message", "content", "body", "notif_content", "text"],
    );
    let title = title.or(message)?;
    let meta = message
        .filter(|text| *text != title)
        .or_else(|| field(row, &["created_at", "time", "date"]))
        .unwrap_or_default();
    Some(HistoryItem {
        card: Card {
            id: field(row, &["animeId"]).unwrap_or_default().into(),
            title: title.chars().take(512).collect(),
            meta: meta.chars().take(1024).collect(),
            ..Default::default()
        },
        episode_id: field(row, &["episodeId"]).unwrap_or_default().into(),
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FollowOp {
    Check,
    Add,
    Remove,
    Status(String),
    Preview(Box<FollowOp>),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FollowState {
    pub following: bool,
    pub memberships: Vec<String>,
    /// When present, whether the proposed edit would change the current state.
    pub preview: Option<bool>,
}

pub async fn follow(
    client: &ProviderClient,
    id: &str,
    op: &FollowOp,
) -> Result<FollowState, String> {
    let (action, dry_run) = match op {
        FollowOp::Preview(action) => (action.as_ref(), true),
        _ => (op, false),
    };
    let data = match action {
        FollowOp::Check if !dry_run => client.follow_state(id).await?,
        FollowOp::Add | FollowOp::Remove => {
            client
                .set_follow(id, *action == FollowOp::Add, dry_run)
                .await?
        }
        FollowOp::Status(status) if statuses(client.id()).iter().any(|(key, _)| key == status) => {
            client.set_list_status(id, Some(status), dry_run).await?
        }
        _ => return Err("invalid_follow_action".into()),
    };
    follow_state(client.id(), &data, dry_run)
}

fn follow_state(provider: &str, data: &Value, dry_run: bool) -> Result<FollowState, String> {
    let mut following = data["following"].as_bool().ok_or("invalid_data")?;
    let preview = if dry_run {
        let change = data["wouldChange"].as_bool().ok_or("invalid_data")?;
        // AnimeHay returns the target flag even on dry-run. Keep showing
        // the verified current membership until a write has succeeded.
        if provider == "animehay" && change {
            following = !following;
        }
        Some(change)
    } else {
        None
    };
    let mut memberships = Vec::new();
    if following {
        for key in data["listStatuses"]
            .as_array()
            .into_iter()
            .flatten()
            .chain([&data["listStatus"]])
            .filter_map(Value::as_str)
        {
            if statuses(provider).iter().any(|s| s.0 == key)
                && !memberships.iter().any(|s| s == key)
            {
                memberships.push(key.to_owned());
            }
        }
    }
    Ok(FollowState {
        following,
        memberships,
        preview,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn categories_are_provider_specific() {
        for provider in ProviderClient::SUPPORTED {
            for key in ["history", "notifications"] {
                assert!(lists(provider).iter().any(|(kind, _)| *kind == key));
            }
            for &(status, _) in statuses(provider) {
                let kind = if status == "favorite" {
                    "favorites"
                } else {
                    status
                };
                assert!(lists(provider).iter().any(|(k, _)| *k == kind));
            }
        }
        assert_eq!(statuses("anime47").len(), 6);
        assert_eq!(statuses("animetvn").len(), 3);
        assert!(statuses("animevietsub").is_empty());
        assert!(statuses("animehay").is_empty());
    }

    #[test]
    fn only_tvn_cookie_history_is_available_to_guests() {
        let data = json!({"success":true,"authenticated":false,"items":[{
            "animeId":"film-1", "episodeId":"film-1-tap-ova-342", "episodeLabel":"OVA"
        }]});
        let page = library_page("animetvn", "history", &data, 1, false).unwrap();
        assert_eq!(page.items[0].episode_id, "film-1-tap-ova-342");
        for (provider, kind) in [("animetvn", "favorites"), ("animevietsub", "history")] {
            let err = library_page(provider, kind, &data, 1, false).unwrap_err();
            assert!(err.starts_with("auth_required:"));
        }
    }

    #[test]
    fn episode_identity_and_progress_do_not_come_from_the_display_number() {
        let row = json!({"animeId":"fixture-34", "episodeId":"102", "episodeLabel":"1.5",
            "episodeTitle":"Tập 1.5", "progressPercent":25});
        let item = title_item("animehay", &row).unwrap();
        assert_eq!(item.episode_id, "102");
        assert_eq!(item.card.meta, "Tập 1.5 · 25%");
        let row = json!({"id":"fixture-m34", "currentEpisode":3,"episodeNumber":1.5});
        assert!(title_item("anime47", &row).unwrap().episode_id.is_empty());
        let row = json!({"animeId":"film-a2","resumeUrl":"/phim/other-a1/tap-1-3.html"});
        assert!(
            title_item("animevietsub", &row)
                .unwrap()
                .episode_id
                .is_empty()
        );
    }

    #[test]
    fn notification_rows_keep_only_public_text_and_explicit_anime_ids() {
        let data = json!({"success":true,"notifications":[{
            "id":"row-id","title":"Mới","message":"Tập 2","url":"not-for-display"
        }],"hasNextPage":true});
        let page = library_page("animehay", "notifications", &data, 3, false).unwrap();
        assert_eq!(page.next, Some(4));
        assert!(page.items[0].card.id.is_empty());
        assert_eq!(page.items[0].card.meta, "Tập 2");
        assert!(!format!("{page:?}").contains("not-for-display"));
        for (page, all) in [(100, false), (1, true)] {
            assert!(
                library_page("animehay", "notifications", &data, page, all)
                    .unwrap()
                    .next
                    .is_none()
            );
        }
    }

    #[test]
    fn preview_keeps_the_current_status_even_if_the_provider_returns_the_target() {
        let data = json!({"following":true, "wouldChange":true, "listStatus":"watching"});
        let current = follow_state("anime47", &data, true).unwrap();
        assert_eq!(current.memberships, ["watching"]);
        let mixed=follow_state("anime47",&json!({"following":true,"listStatuses":["favorite","plan_to_watch","unknown"],"listStatus":"favorite"}),false).unwrap();
        assert_eq!(mixed.memberships, ["favorite", "plan_to_watch"]);
        assert!(current.following);
        let current = follow_state("animehay", &data, true).unwrap();
        assert_eq!(current.preview, Some(true));
        assert!(!current.following);
        assert!(current.memberships.is_empty());
        assert!(follow_state("animehay", &json!({}), false).is_err());
    }

    #[tokio::test]
    async fn avs_adapter_reads_history_and_reconciles_each_bookmark_write() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let fixture = tokio::spawn(async move {
            let mut saved = false;
            loop {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut buf = [0; 8192];
                let n = socket.read(&mut buf).await.unwrap();
                let request = String::from_utf8_lossy(&buf[..n]);
                let path = request.split_whitespace().nth(1).unwrap_or_default();
                let body = match path {
                    "/lich-su/" => {
                        "<article class='TPost'><a href='/phim/test-a1/'><h2>Test</h2></a><a class='hc-resume' href='/phim/test-a1/tap-001-123.html?time=5'>Tập 1</a></article><a href='/lich-su/trang-3.html'>3</a>"
                    }
                    "/phim/test-a1/" => {
                        "<div class='Login'><span class='user-name-text'>Test</span></div><div class='tools-box-bookmark' data-filmid='1'></div>"
                    }
                    "/tu-phim/" if saved => {
                        "<div class='Login'><span class='user-name-text'>Test</span></div><div id='box-grid-container'><article class='TPost'><a href='/phim/test-a1/'><h2>Test</h2></a></article></div>"
                    }
                    "/tu-phim/" => {
                        "<div class='Login'><span class='user-name-text'>Test</span></div><div id='box-grid-container'></div>"
                    }
                    _ if path.starts_with("/ajax/notification?") => {
                        if path.contains("type=") {
                            saved = path.contains("type=add");
                            r#"{"status":1}"#
                        } else if saved {
                            r#"{"status":1}"#
                        } else {
                            r#"{"status":0}"#
                        }
                    }
                    _ => panic!("unexpected fixture request"),
                };
                let mime = if body.starts_with('{') {
                    "application/json"
                } else {
                    "text/html"
                };
                let response = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: {mime}; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                socket.write_all(response.as_bytes()).await.unwrap();
            }
        });
        let tmp = tempfile::tempdir().unwrap();
        let client = ProviderClient::new(
            "animevietsub",
            json!({"providerDomains":{"animevietsub":base}}),
            Some(json!({"authConfirmed":true,"cookies":[{"name":"fixture","value":"test","domain":"127.0.0.1","path":"/"}]})),
            tmp.path().to_owned(),
        ).unwrap();
        let page = load(&client, "history", 1, false).await.unwrap();
        assert_eq!(page.next, Some(2));
        assert_eq!(page.items[0].episode_id, "123");
        let id = &page.items[0].card.id;
        let preview = FollowOp::Preview(Box::new(FollowOp::Add));
        assert_eq!(
            follow(&client, id, &preview).await.unwrap().preview,
            Some(true)
        );
        assert!(
            !follow(&client, id, &FollowOp::Check)
                .await
                .unwrap()
                .following
        );
        assert!(follow(&client, id, &FollowOp::Add).await.unwrap().following);
        let favorites = load(&client, "favorites", 1, false).await.unwrap();
        let following = load(&client, "following", 1, true).await.unwrap();
        assert_eq!(favorites.items[0].card.id, *id);
        assert_eq!(favorites.items[0].card, following.items[0].card);
        assert!(
            !follow(&client, id, &FollowOp::Remove)
                .await
                .unwrap()
                .following
        );
        assert!(
            load(&client, "following", 1, false)
                .await
                .unwrap()
                .items
                .is_empty()
        );
        assert!(
            follow(&client, id, &FollowOp::Status("watching".into()))
                .await
                .is_err()
        );
        client.shutdown().await;
        fixture.abort();
    }
}
