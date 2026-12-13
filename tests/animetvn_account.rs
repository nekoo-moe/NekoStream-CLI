//! Synthetic copies of AnimeTVN's observed Laravel/mylist.js account contract.
use nekostream::{animetvn::AnimeTvnClient, storage::Storage};
use serde_json::{Value, json};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
    sync::Mutex,
};

#[derive(Default)]
struct State {
    modern: AtomicBool,
    homepage_down: AtomicBool,
    followed: AtomicBool,
    watching: AtomicBool,
    completed: AtomicBool,
    expired: AtomicBool,
    malformed: AtomicBool,
    reject: AtomicBool,
    lost_response: AtomicBool,
    requests: Mutex<Vec<String>>,
}
struct Fixture {
    base: String,
    state: Arc<State>,
    task: tokio::task::JoinHandle<()>,
}
impl Drop for Fixture {
    fn drop(&mut self) {
        self.task.abort();
    }
}
impl Fixture {
    fn client(&self, login: bool, path: &std::path::Path) -> AnimeTvnClient {
        self.client_with_session(login.then(||json!({"provider":"animetvn","authConfirmed":true,"cookies":[{"name":"session","value":"synthetic","domain":"127.0.0.1","path":"/"}]})),path)
    }
    fn client_with_session(
        &self,
        session: Option<Value>,
        path: &std::path::Path,
    ) -> AnimeTvnClient {
        AnimeTvnClient::new(
            json!({"providerDomains":{"animetvn":self.base}}),
            session,
            path.into(),
        )
        .unwrap()
    }
    async fn mutations(&self) -> Vec<String> {
        self.state
            .requests
            .lock()
            .await
            .iter()
            .filter(|r| r.starts_with("POST "))
            .cloned()
            .collect()
    }
}
fn header(auth: bool, modern: bool) -> String {
    if auth && modern {
        return include_str!("fixtures/animetvn/account-modern-header.html").into();
    }
    format!(
        "<meta name='csrf-token' content='fixture-csrf'>{}",
        if auth {
            "<div class='logged-in-header-box'><img class='header-avatar' src='/avatar.png'><a class='nav-playlist' href='/list-cua-ban/f42-fixture.html'>Kho phim</a><a class='nav-logout' href='/logout'>Logout</a></div>"
        } else {
            "<a href='/dang-nhap'>Login</a>"
        }
    )
}
async fn fixture() -> Fixture {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let state = Arc::new(State::default());
    let saved = state.clone();
    let task = tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let state = saved.clone();
            tokio::spawn(async move {
                let mut bytes = Vec::new();
                let mut buffer = [0; 4096];
                let header_end;
                loop {
                    let n = socket.read(&mut buffer).await.unwrap_or(0);
                    if n == 0 {
                        return;
                    }
                    bytes.extend_from_slice(&buffer[..n]);
                    if let Some(end) = bytes.windows(4).position(|w| w == b"\r\n\r\n") {
                        header_end = end + 4;
                        break;
                    }
                }
                let head = String::from_utf8_lossy(&bytes[..header_end]).into_owned();
                let length = head
                    .lines()
                    .find_map(|line| {
                        line.to_ascii_lowercase()
                            .strip_prefix("content-length:")
                            .and_then(|s| s.trim().parse::<usize>().ok())
                    })
                    .unwrap_or(0);
                while bytes.len() < header_end + length {
                    let n = socket.read(&mut buffer).await.unwrap_or(0);
                    if n == 0 {
                        break;
                    }
                    bytes.extend_from_slice(&buffer[..n]);
                }
                let first = head.lines().next().unwrap();
                let mut parts = first.split_whitespace();
                let method = parts.next().unwrap();
                let path = parts.next().unwrap();
                let body = String::from_utf8_lossy(&bytes[header_end..]).into_owned();
                state
                    .requests
                    .lock()
                    .await
                    .push(format!("{method} {path} {body}"));
                let authenticated = head.to_ascii_lowercase().contains("session=synthetic")
                    && !state.expired.load(Ordering::SeqCst);
                let mut status = 200;
                let response = if method == "POST" {
                    assert!(
                        head.to_ascii_lowercase()
                            .contains("x-csrf-token: fixture-csrf")
                    );
                    assert!(
                        head.to_ascii_lowercase()
                            .contains("x-requested-with: xmlhttprequest")
                    );
                    if !authenticated {
                        status = 401;
                        "login required".into()
                    } else if state.reject.load(Ordering::SeqCst) {
                        "{\"success\":false}".into()
                    } else if state.modern.load(Ordering::SeqCst) {
                        assert!(
                            head.to_ascii_lowercase()
                                .contains("content-type: application/json")
                        );
                        let args: Value = serde_json::from_str(&body).unwrap();
                        match path {
                            "/tu-phim/7602" => {
                                let followed = !state.followed.load(Ordering::SeqCst);
                                state.followed.store(followed, Ordering::SeqCst);
                                state.watching.store(false, Ordering::SeqCst);
                                state.completed.store(false, Ordering::SeqCst);
                            }
                            "/tu-phim/7602/trang-thai" => {
                                assert!(state.followed.load(Ordering::SeqCst));
                                let status = args["status"].as_u64().unwrap();
                                assert!(status <= 2);
                                state.watching.store(status == 1, Ordering::SeqCst);
                                state.completed.store(status == 2, Ordering::SeqCst);
                            }
                            _ => panic!("unexpected modern fixture mutation {path}"),
                        }
                        if state.lost_response.swap(false, Ordering::SeqCst) {
                            return;
                        }
                        json!({"in_list":state.followed.load(Ordering::SeqCst)}).to_string()
                    } else {
                        let args: std::collections::HashMap<_, _> =
                            url::form_urlencoded::parse(body.as_bytes())
                                .into_owned()
                                .collect();
                        match path {
                            "/ajax/likefilm" => {
                                assert_eq!(args["addid"], "7602");
                                state.followed.store(true, Ordering::SeqCst);
                            }
                            "/ajax/removeFFilm" => {
                                assert_eq!(args["filmid"], "7602");
                                state.followed.store(false, Ordering::SeqCst);
                                state.watching.store(false, Ordering::SeqCst);
                                state.completed.store(false, Ordering::SeqCst);
                            }
                            "/ajax/watchingFFilm" => state
                                .watching
                                .store(args["add_id"] == "7602", Ordering::SeqCst),
                            "/ajax/viewedFFilm" => state
                                .completed
                                .store(args["add_id"] == "7602", Ordering::SeqCst),
                            _ => panic!("unexpected fixture mutation {path}"),
                        }
                        if state.lost_response.swap(false, Ordering::SeqCst) {
                            return;
                        }
                        if path == "/ajax/likefilm" {
                            "{\"success\":true}".into()
                        } else {
                            "1".into()
                        }
                    }
                } else if path == "/" && state.homepage_down.load(Ordering::SeqCst) {
                    status = 500;
                    "Server Error".into()
                } else if matches!(path, "/" | "/nhom/anime.html") {
                    header(authenticated, state.modern.load(Ordering::SeqCst))
                } else if path.starts_with("/thong-tin-phim/") {
                    format!(
                        "{}{}",
                        header(authenticated, state.modern.load(Ordering::SeqCst)),
                        if state.malformed.load(Ordering::SeqCst) {
                            String::new()
                        } else if state.modern.load(Ordering::SeqCst) {
                            format!(
                                "<button x-data=\"listButton('/tu-phim/7602', {}, 17)\">Tủ phim</button>",
                                state.followed.load(Ordering::SeqCst)
                            )
                        } else {
                            format!(
                                "<a class='addToList {}' data-id='7602'>Thêm vào tủ</a>",
                                if state.followed.load(Ordering::SeqCst) {
                                    "film_already_in_like"
                                } else {
                                    ""
                                }
                            )
                        }
                    )
                } else if path.starts_with("/list-cua-ban/") {
                    let status = if state.completed.load(Ordering::SeqCst) {
                        "daxem"
                    } else if state.watching.load(Ordering::SeqCst) {
                        "dangxem"
                    } else {
                        "chuaxem"
                    };
                    let row = if state.followed.load(Ordering::SeqCst) {
                        format!(
                            "<tr id='ffilm-7602'><td><img src='/poster.jpg'></td><td><a href='/thong-tin-phim/f7602-title.html' title='Anime fixture'>Anime fixture</a></td><td><a class='list-ep-now' href='/xem-phim/f194022-title-tap-12-end.html'>12_End</a></td><td><button class='btnViewed' data-phimid='7602' data-text='{status}'>Status</button></td></tr>"
                        )
                    } else {
                        String::new()
                    };
                    if state.modern.load(Ordering::SeqCst) {
                        let row = if state.followed.load(Ordering::SeqCst) {
                            include_str!("fixtures/animetvn/account-modern-cabinet.html")
                                .replace(
                                    "status: 0",
                                    &format!(
                                        "status: {}",
                                        if state.completed.load(Ordering::SeqCst) {
                                            2
                                        } else if state.watching.load(Ordering::SeqCst) {
                                            1
                                        } else {
                                            0
                                        }
                                    ),
                                )
                                .to_owned()
                        } else {
                            "<main id='noi-dung'><section><h1>Tủ phim của bạn</h1><p>Kệ này còn trống.</p></section></main>".into()
                        };
                        format!("{}{}", header(authenticated, true), row)
                    } else if row.is_empty() {
                        format!(
                            "{}<div class='content parent-content'><div class='container'><div class='row2'><div class='gnarty-offads'></div><h1 class='main_page_title'>Danh sách phim của bạn</h1></div></div></div>",
                            header(authenticated, false)
                        )
                    } else {
                        format!(
                            "{}<table class='tbl-auth-list-film'>{row}</table>",
                            header(authenticated, false)
                        )
                    }
                } else if path.starts_with("/thong-bao") {
                    if state.modern.load(Ordering::SeqCst) {
                        format!(
                            "{}<main id='noi-dung'><section><h1>Thông báo</h1><p>Bạn chưa có thông báo nào. Thêm phim vào tủ phim để nhận thông báo khi có tập mới.</p></section></main>",
                            header(authenticated, true)
                        )
                    } else {
                        format!(
                            "{}<ul id='page_list_notifications'><li data-id='99'><a href='/xem-phim/f194022-title-tap-12-end.html'>Tập mới</a></li></ul>",
                            header(authenticated, false)
                        )
                    }
                } else if path == "/lich-su" {
                    if state.modern.load(Ordering::SeqCst) {
                        let fixture = include_str!("fixtures/animetvn/account-modern-history.html");
                        let body = if head.contains("7602|194022") {
                            fixture.to_owned()
                        } else {
                            "<main id='noi-dung'><section><h1>Lịch sử xem phim</h1><p>Bạn chưa xem phim nào trên trình duyệt này.</p></section></main>".into()
                        };
                        let response = format!("{}{}", header(authenticated, true), body);
                        let reply = format!(
                            "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{response}",
                            response.len()
                        );
                        let _ = socket.write_all(reply.as_bytes()).await;
                        return;
                    }
                    let row = if head.contains("7602|194022") {
                        "<div class='item'><span class='del-history' data-id='7602'></span><h3 class='title'>Anime fixture</h3><img src='/poster.jpg'><a class='history-continue-watching' href='/xem-phim/f194022-title-tap-12-end.html'><span class='r'>Tập 12_End</span></a></div>"
                    } else {
                        ""
                    };
                    format!(
                        "{}<div class='history-films-wrap'><div class='film-list'>{row}</div></div>",
                        header(authenticated, false)
                    )
                } else {
                    status = 404;
                    "Not found".into()
                };
                let header = format!(
                    "HTTP/1.1 {status} OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    response.len()
                );
                let _ = socket.write_all(header.as_bytes()).await;
                let _ = socket.write_all(response.as_bytes()).await;
            });
        }
    });
    Fixture { base, state, task }
}

#[tokio::test]
async fn modern_browser_history_preserves_movie_and_resume_episode() {
    let f = fixture().await;
    f.state.modern.store(true, Ordering::SeqCst);
    let temp = tempfile::tempdir().unwrap();
    let c = f.client(false, temp.path());
    let empty = c.list("history", 1).await.unwrap();
    assert_eq!(empty["items"], json!([]));
    c.record_watch("7602", &json!({"providerId":194022}))
        .await
        .unwrap();
    let history = c.list("history", 1).await.unwrap();
    assert_eq!(history["historyScope"], "browser-cookie");
    assert_eq!(history["authenticated"], false);
    assert_eq!(history["items"].as_array().unwrap().len(), 1);
    assert_eq!(history["items"][0]["animeId"], "f7602-tai-ari");
    assert_eq!(
        history["items"][0]["episodeId"],
        "f194022-tai-ari-tap-12-end"
    );
    assert_eq!(history["items"][0]["title"], "Tai-Ari deshita.");
    assert_eq!(history["items"][0]["episodeLabel"], "Xem tiếp tập 12 (hết)");
    assert_eq!(
        history["items"][0]["thumbnail"],
        "https://cdn.myanimelist.net/images/anime/1343/156268.jpg"
    );
}

#[tokio::test]
async fn catalog_header_confirms_the_account_during_a_homepage_outage() {
    let f = fixture().await;
    f.state.modern.store(true, Ordering::SeqCst);
    f.state.homepage_down.store(true, Ordering::SeqCst);
    let temp = tempfile::tempdir().unwrap();
    let c = f.client(true, temp.path());
    assert_eq!(c.auth_status().await["username"], "fixture");
    assert_eq!(
        c.set_follow("f7602-title", true, false).await.unwrap()["following"],
        true
    );
    assert_eq!(f.mutations().await.len(), 1);
    f.state.expired.store(true, Ordering::SeqCst);
    assert_eq!(c.auth_status().await["authenticated"], false);
    c.shutdown().await;
}

#[tokio::test]
async fn modern_account_uses_current_header_shelf_and_json_toggle_status_routes() {
    let f = fixture().await;
    f.state.modern.store(true, Ordering::SeqCst);
    let temp = tempfile::tempdir().unwrap();
    let c = f.client(true, temp.path());
    let user = c.auth_status().await;
    assert_eq!(user["authenticated"], true);
    assert_eq!(user["username"], "fixture");
    assert_eq!(user["userDisplayName"], "Fixture User");
    assert_eq!(user["userAvatarUrl"], format!("{}/avatar.png", f.base));
    assert_eq!(c.list("following", 1).await.unwrap()["items"], json!([]));
    assert_eq!(
        c.list("notifications", 1).await.unwrap()["notifications"],
        json!([])
    );
    assert_eq!(
        c.follow_state("f7602-title").await.unwrap()["following"],
        false
    );
    assert_eq!(
        c.set_follow("f7602-title", true, true).await.unwrap()["wouldChange"],
        true
    );
    assert_eq!(f.mutations().await.len(), 0);
    let added = c.set_follow("f7602-title", true, false).await.unwrap();
    assert_eq!(added["following"], true);
    assert_eq!(added["listStatus"], "plan_to_watch");
    assert_eq!(
        c.set_follow("f7602-title", true, false).await.unwrap()["changed"],
        false
    );
    for status in ["watching", "completed", "plan_to_watch"] {
        assert_eq!(
            c.set_list_status("f7602-title", Some(status), false)
                .await
                .unwrap()["listStatus"],
            status
        );
    }
    let cabinet = c.list("following", 1).await.unwrap();
    assert_eq!(cabinet["items"][0]["title"], "Anime fixture");
    assert_eq!(cabinet["items"][0]["animeId"], "f7602-title");
    assert_eq!(
        cabinet["items"][0]["thumbnail"],
        format!("{}/poster.jpg", f.base)
    );
    assert_eq!(
        c.set_follow("f7602-title", false, false).await.unwrap()["following"],
        false
    );
    let mutations = f.mutations().await;
    assert_eq!(mutations.len(), 5);
    assert!(
        mutations
            .iter()
            .all(|request| request.starts_with("POST /tu-phim/7602"))
    );
    c.shutdown().await;
}

#[tokio::test]
async fn modern_lost_toggle_response_is_reconciled_without_replaying_toggle() {
    let f = fixture().await;
    f.state.modern.store(true, Ordering::SeqCst);
    f.state.lost_response.store(true, Ordering::SeqCst);
    let temp = tempfile::tempdir().unwrap();
    let c = f.client(true, temp.path());
    let result = c.set_follow("f7602-title", true, false).await.unwrap();
    assert_eq!(result["following"], true);
    assert_eq!(f.mutations().await.len(), 1);
    c.shutdown().await;
}

#[tokio::test]
async fn follow_is_remote_idempotent_dry_run_and_removable() {
    let f = fixture().await;
    let temp = tempfile::tempdir().unwrap();
    let c = f.client(true, temp.path());
    assert_eq!(c.auth_status().await["authenticated"], true);
    assert_eq!(
        c.follow_state("f7602-title").await.unwrap()["following"],
        false
    );
    let dry = c.set_follow("f7602-title", true, true).await.unwrap();
    assert_eq!(dry["wouldChange"], true);
    assert_eq!(dry["changed"], false);
    assert_eq!(f.mutations().await.len(), 0);
    assert_eq!(
        c.set_follow("f7602-title", true, false).await.unwrap()["following"],
        true
    );
    assert_eq!(
        c.set_follow("f7602-title", true, false).await.unwrap()["changed"],
        false
    );
    assert_eq!(f.mutations().await.len(), 1);
    let list = c.list("following", 1).await.unwrap();
    assert_eq!(list["items"][0]["animeId"], "f7602-title");
    assert_eq!(list["items"][0]["listStatus"], "plan_to_watch");
    assert!(
        c.list("following", 2).await.unwrap()["items"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        c.set_follow("f7602-title", false, false).await.unwrap()["following"],
        false
    );
    assert_eq!(f.mutations().await.len(), 2);
}
#[tokio::test]
async fn watch_categories_are_synced_and_filtered_without_invented_statuses() {
    let f = fixture().await;
    let temp = tempfile::tempdir().unwrap();
    let c = f.client(true, temp.path());
    for status in ["watching", "completed", "plan_to_watch"] {
        let current = c
            .set_list_status("f7602-title", Some(status), false)
            .await
            .unwrap();
        assert_eq!(current["listStatus"], status);
        assert_eq!(
            c.list(status, 1).await.unwrap()["items"]
                .as_array()
                .unwrap()
                .len(),
            1
        );
    }
    assert!(
        c.set_list_status("f7602-title", Some("on_hold"), false)
            .await
            .unwrap_err()
            .starts_with("usage:")
    );
    assert!(
        c.list("dropped", 1)
            .await
            .unwrap_err()
            .starts_with("usage:")
    );
}
#[tokio::test]
async fn rejected_expired_and_malformed_accounts_never_claim_success() {
    let f = fixture().await;
    let temp = tempfile::tempdir().unwrap();
    let c = f.client(true, temp.path());
    f.state.reject.store(true, Ordering::SeqCst);
    assert!(c.set_follow("f7602-title", true, false).await.is_err());
    assert_eq!(
        c.follow_state("f7602-title").await.unwrap()["following"],
        false
    );
    f.state.expired.store(true, Ordering::SeqCst);
    assert_eq!(c.auth_status().await["authenticated"], false);
    assert!(
        c.set_follow("f7602-title", true, false)
            .await
            .unwrap_err()
            .starts_with("auth_required:")
    );
    assert!(
        c.list("following", 1)
            .await
            .unwrap_err()
            .starts_with("auth_required:")
    );
    f.state.expired.store(false, Ordering::SeqCst);
    f.state.malformed.store(true, Ordering::SeqCst);
    assert!(c.follow_state("f7602-title").await.is_err());
    assert_eq!(f.mutations().await.len(), 1);
    let anonymous = f.client(false, temp.path());
    assert_eq!(anonymous.auth_status().await["authenticated"], false);
    assert!(
        anonymous
            .follow_state("f7602-title")
            .await
            .unwrap_err()
            .starts_with("auth_required:")
    );
}
#[tokio::test]
async fn lost_response_reconciles_once_and_concurrent_follow_is_serialized() {
    let f = fixture().await;
    let temp = tempfile::tempdir().unwrap();
    let c = f.client(true, temp.path());
    f.state.lost_response.store(true, Ordering::SeqCst);
    let (a, b) = tokio::join!(
        c.set_follow("f7602-title", true, false),
        c.set_follow("f7602-title", true, false)
    );
    assert_eq!(a.unwrap()["following"], true);
    assert_eq!(b.unwrap()["following"], true);
    assert_eq!(f.mutations().await.len(), 1);
}
#[tokio::test]
async fn history_uses_same_browser_cookie_and_survives_encrypted_session_reload() {
    let f = fixture().await;
    let temp = tempfile::tempdir().unwrap();
    let c = f.client(false, temp.path());
    c.record_watch(
        "7602",
        &json!({"id":"f194022-title-tap-12-end","providerId":194022}),
    )
    .await
    .unwrap();
    let stored = Storage::new(temp.path().into())
        .auth_session("animetvn")
        .unwrap();
    assert_eq!(stored["authConfirmed"], false);
    let cookie = stored["cookies"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["name"] == "animetvn_saved_films1")
        .unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(cookie["value"].as_str().unwrap()).unwrap(),
        json!(["7602|194022"])
    );
    let reloaded = f.client_with_session(Some(stored), temp.path());
    let history = reloaded.list("history", 1).await.unwrap();
    assert_eq!(history["historyScope"], "browser-cookie");
    assert_eq!(history["items"][0]["animeId"], "f7602-anime");
    assert_eq!(history["items"][0]["episodeId"], "f194022-title-tap-12-end");
    assert!(
        reloaded.list("history", 2).await.unwrap()["items"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert_eq!(f.mutations().await.len(), 0);
}
#[tokio::test]
async fn notifications_have_distinct_payload_and_exhausted_pages_stay_empty() {
    let f = fixture().await;
    let temp = tempfile::tempdir().unwrap();
    let c = f.client(true, temp.path());
    let first = c.list("notifications", 1).await.unwrap();
    assert_eq!(first["notifications"][0]["id"], "99");
    assert!(first["items"].as_array().unwrap().is_empty());
    assert!(
        c.list("notifications", 2).await.unwrap()["notifications"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        c.list_all("notifications").await.unwrap()["notifications"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
}

fn live_client() -> AnimeTvnClient {
    let path = std::path::PathBuf::from(
        std::env::var("NEKOSTREAM_ANIMETVN_TEST_DATA_DIR")
            .expect("set an isolated AnimeTVN login directory"),
    );
    let session = if let Some(file) = std::env::var_os("NEKOSTREAM_ANIMETVN_TEST_SESSION_FILE") {
        // Read an authorized session into the isolated client; never copy or
        // print its cookie/token values in test output or repository fixtures.
        let bytes = std::fs::read(file).expect("read private AnimeTVN session");
        assert!(bytes.len() <= 1024 * 1024, "private session too large");
        serde_json::from_slice(&bytes).expect("private session must be JSON")
    } else {
        Storage::new(path.clone())
            .auth_session("animetvn")
            .expect("log into AnimeTVN in the isolated directory first")
    };
    let origin = std::env::var("NEKOSTREAM_ANIMETVN_TEST_BASE_URL")
        .unwrap_or_else(|_| "https://animetvn.gay".into());
    AnimeTvnClient::new(
        json!({"providerDomains":{"animetvn":origin}}),
        Some(session),
        path,
    )
    .unwrap()
}

#[tokio::test]
#[ignore = "requires an isolated existing AnimeTVN session; reads real account lists without printing credentials"]
async fn live_account_lists_and_expired_session_are_verified() {
    let client = live_client();
    assert_eq!(client.auth_status().await["authenticated"], true);
    for kind in [
        "following",
        "favorites",
        "watching",
        "completed",
        "plan_to_watch",
        "history",
        "notifications",
    ] {
        let page = client.list(kind, 1).await.expect(kind);
        let all = client.list_all(kind).await.expect(kind);
        let key = if kind == "notifications" {
            "notifications"
        } else {
            "items"
        };
        assert!(all[key].as_array().expect(kind).len() >= page[key].as_array().expect(kind).len());
        if page["hasNextPage"] == false {
            assert!(
                client.list(kind, 2).await.expect(kind)[key]
                    .as_array()
                    .expect(kind)
                    .is_empty()
            );
        }
    }
    client.set_session(None).await;
    assert_eq!(client.auth_status().await["authenticated"], false);
    assert!(
        client
            .list("following", 1)
            .await
            .unwrap_err()
            .starts_with("auth_required:")
    );
    client.shutdown().await;
}

#[tokio::test]
#[ignore = "requires an isolated AnimeTVN account and test movie; reversibly checks follow/categories and restores original membership"]
async fn live_follow_category_roundtrip_restores_original_membership() {
    let client = live_client();
    let id = std::env::var("NEKOSTREAM_ANIMETVN_TEST_FILM")
        .expect("set a test movie ID from search/catalog");
    let original = client.follow_state(&id).await.unwrap();
    let check = async {
        for status in ["watching", "completed", "plan_to_watch"] {
            let state = client.set_list_status(&id, Some(status), false).await?;
            if state["listStatus"] != status {
                return Err(format!("unconfirmed status {status}"));
            }
        }
        let state = client.set_follow(&id, false, false).await?;
        if state["following"] != false {
            return Err("unconfirmed removal".into());
        }
        Ok::<(), String>(())
    }
    .await;
    let restored = if original["following"] == true {
        client
            .set_list_status(&id, original["listStatus"].as_str(), false)
            .await
    } else {
        client.set_follow(&id, false, false).await
    };
    let restored = restored.expect("restore original provider membership");
    assert_eq!(restored["following"], original["following"]);
    assert_eq!(restored["listStatus"], original["listStatus"]);
    client.shutdown().await;
    check.unwrap();
}

#[tokio::test]
async fn cli_anonymous_history_keeps_provider_cookie_scope_without_login_prompt() {
    let fixture = fixture().await;
    let temp = tempfile::tempdir().unwrap();
    let client = fixture.client(false, temp.path());
    client
        .record_watch(
            "f7602-title",
            &json!({"id":"f194022-title-tap-12-end","providerId":194022}),
        )
        .await
        .unwrap();
    let output = tokio::process::Command::new(env!("CARGO_BIN_EXE_nekostream"))
        .args([
            "--provider",
            "animetvn",
            "--base-url",
            &fixture.base,
            "--data-dir",
        ])
        .arg(temp.path())
        .args(["account", "history", "--json"])
        .stdin(std::process::Stdio::null())
        .kill_on_drop(true)
        .output()
        .await
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let result: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(result["status"], "ok");
    assert_eq!(result["data"]["historyScope"], "browser-cookie");
    assert_eq!(result["data"]["authenticated"], false);
    assert_eq!(
        result["data"]["items"][0]["episodeId"],
        "f194022-title-tap-12-end"
    );
    assert_eq!(fixture.mutations().await.len(), 0);
}
