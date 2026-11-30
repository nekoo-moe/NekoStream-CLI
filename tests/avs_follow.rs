use nekostream::avs::AvsClient;
use serde_json::json;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
    sync::Mutex,
};

// Mirrors the current website's home-v1.js click handler: GET notification
// Bookmark=true, filmId=<DOM id>, type=add/remove; no type reads membership.
struct Fixture {
    base: String,
    following: Arc<AtomicBool>,
    authenticated: Arc<AtomicBool>,
    lose_response: Arc<AtomicBool>,
    reject_mutation: Arc<AtomicBool>,
    malformed_state: Arc<AtomicBool>,
    requests: Arc<Mutex<Vec<String>>>,
    task: tokio::task::JoinHandle<()>,
}
impl Drop for Fixture {
    fn drop(&mut self) {
        self.task.abort();
    }
}
impl Fixture {
    fn client(&self, logged_in: bool) -> AvsClient {
        AvsClient::new(json!({"providerDomains":{"animevietsub":self.base}}), logged_in.then(|| json!({"authConfirmed":true,"cookies":[{"name":"session","value":"fixture","domain":"127.0.0.1","path":"/"}]})), tempfile::tempdir().unwrap().keep()).unwrap()
    }
    async fn mutations(&self) -> Vec<String> {
        self.requests
            .lock()
            .await
            .iter()
            .filter(|r| r.contains("type="))
            .cloned()
            .collect()
    }
}
async fn fixture() -> Fixture {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let following = Arc::new(AtomicBool::new(false));
    let authenticated = Arc::new(AtomicBool::new(true));
    let lose_response = Arc::new(AtomicBool::new(false));
    let reject_mutation = Arc::new(AtomicBool::new(false));
    let malformed_state = Arc::new(AtomicBool::new(false));
    let requests = Arc::new(Mutex::new(Vec::new()));
    let (state, auth, lost, reject, malformed, log) = (
        following.clone(),
        authenticated.clone(),
        lose_response.clone(),
        reject_mutation.clone(),
        malformed_state.clone(),
        requests.clone(),
    );
    let task = tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let (state, auth, lost, reject, malformed, log) = (
                state.clone(),
                auth.clone(),
                lost.clone(),
                reject.clone(),
                malformed.clone(),
                log.clone(),
            );
            tokio::spawn(async move {
                let mut bytes = Vec::new();
                let mut buf = [0; 4096];
                loop {
                    let n = socket.read(&mut buf).await.unwrap_or(0);
                    if n == 0 {
                        return;
                    }
                    bytes.extend_from_slice(&buf[..n]);
                    if bytes.windows(4).any(|b| b == b"\r\n\r\n") {
                        break;
                    }
                }
                let request = String::from_utf8_lossy(&bytes).to_string();
                log.lock().await.push(request.clone());
                let target = request
                    .lines()
                    .next()
                    .unwrap()
                    .split_whitespace()
                    .nth(1)
                    .unwrap();
                let url = url::Url::parse(&format!("http://localhost{target}")).unwrap();
                let params: std::collections::HashMap<_, _> =
                    url.query_pairs().into_owned().collect();
                let body = if url.path() == "/ajax/notification" {
                    assert_eq!(params.get("Bookmark").map(String::as_str), Some("true"));
                    assert_eq!(params.get("filmId").map(String::as_str), Some("6135"));
                    assert!(
                        request
                            .to_lowercase()
                            .contains("x-requested-with: xmlhttprequest")
                    );
                    assert!(request.contains("session=fixture"));
                    if let Some(action) = params.get("type") {
                        if reject.load(Ordering::SeqCst) {
                            json!({"status":0}).to_string()
                        } else {
                            state.store(action == "add", Ordering::SeqCst);
                            if lost.load(Ordering::SeqCst) {
                                return;
                            }
                            json!({"status":1}).to_string()
                        }
                    } else if malformed.load(Ordering::SeqCst) {
                        json!({"unexpected":true}).to_string()
                    } else {
                        json!({"status":u8::from(state.load(Ordering::SeqCst))}).to_string()
                    }
                } else if url.path().starts_with("/tu-phim/") {
                    let card = if state.load(Ordering::SeqCst) {
                        "<ul class=MovieList><li class=TPostMv><article class='TPost C'><a href='/phim/fixture-a6135/'><h2>Fixture anime</h2></a></article></li></ul>"
                    } else {
                        ""
                    };
                    format!(
                        "<html><main><div class=Login><div class=user-name-text>Fixture</div></div><div id=box-grid-container>{card}</div></main><aside><article class=TPost><a href='/phim/not-followed-a1/'><h2>Unrelated recommendation</h2></a></article></aside></html>"
                    )
                } else {
                    format!(
                        "<html><div class=Login>{}</div><div class=tools-box-bookmark data-filmid=6135 data-added=false></div></html>",
                        if auth.load(Ordering::SeqCst) {
                            "<div class=user-name-text>Fixture</div><a href=/thoat>Thoát</a>"
                        } else {
                            "<a href=/account/login/>Đăng nhập</a>"
                        }
                    )
                };
                let response = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = socket.write_all(response.as_bytes()).await;
            });
        }
    });
    Fixture {
        base,
        following,
        authenticated,
        lose_response,
        reject_mutation,
        malformed_state,
        requests,
        task,
    }
}

#[tokio::test]
async fn remote_add_remove_are_verified_idempotent_and_not_local_only() {
    let f = fixture().await;
    let c = f.client(true);
    assert_eq!(
        c.follow_state("fixture-a6135").await.unwrap()["following"],
        false
    );
    let preview = c.set_follow("fixture-a6135", true, true).await.unwrap();
    assert_eq!(preview["wouldChange"], true);
    assert_eq!(preview["changed"], false);
    assert!(f.mutations().await.is_empty());
    assert_eq!(
        c.set_follow("fixture-a6135", true, false).await.unwrap()["changed"],
        true
    );
    assert!(f.following.load(Ordering::SeqCst));
    assert_eq!(
        c.set_follow("fixture-a6135", true, false).await.unwrap()["changed"],
        false
    );
    // Another client reads the provider account; no device-local follow storage.
    let other = f.client(true);
    assert_eq!(
        other.follow_state("fixture-a6135").await.unwrap()["following"],
        true
    );
    assert_eq!(
        other
            .set_follow("fixture-a6135", false, false)
            .await
            .unwrap()["following"],
        false
    );
    assert_eq!(
        c.follow_state("fixture-a6135").await.unwrap()["following"],
        false
    );
    let mutations = f.mutations().await;
    assert_eq!(mutations.len(), 2);
    assert!(mutations[0].contains("type=add"));
    assert!(mutations[1].contains("type=remove"));
}

#[tokio::test]
async fn remote_state_changes_bypass_cached_detail_and_initial_dom_default() {
    let f = fixture().await;
    let c = f.client(true);
    c.detail("fixture-a6135").await.unwrap();
    assert_eq!(
        c.follow_state("fixture-a6135").await.unwrap()["following"],
        false
    );
    f.following.store(true, Ordering::SeqCst);
    assert_eq!(
        c.follow_state("fixture-a6135").await.unwrap()["following"],
        true
    );
    assert!(f.mutations().await.is_empty());
}

#[tokio::test]
async fn missing_and_expired_login_never_mutate_or_report_an_empty_remote_list() {
    let f = fixture().await;
    assert!(
        f.client(false)
            .set_follow("fixture-a6135", true, false)
            .await
            .unwrap_err()
            .starts_with("auth_required:")
    );
    assert!(f.requests.lock().await.is_empty());
    f.authenticated.store(false, Ordering::SeqCst);
    assert!(
        f.client(true)
            .follow_state("fixture-a6135")
            .await
            .unwrap_err()
            .starts_with("auth_required:")
    );
    assert!(f.mutations().await.is_empty());
}

#[tokio::test]
async fn lost_mutation_response_is_reconciled_without_replaying_the_write() {
    let f = fixture().await;
    let c = f.client(true);
    f.lose_response.store(true, Ordering::SeqCst);
    assert_eq!(
        c.set_follow("fixture-a6135", true, false).await.unwrap()["following"],
        true
    );
    assert_eq!(f.mutations().await.len(), 1);
}

#[tokio::test]
async fn rejected_or_malformed_responses_do_not_claim_success() {
    let f = fixture().await;
    let c = f.client(true);
    f.reject_mutation.store(true, Ordering::SeqCst);
    assert!(
        c.set_follow("fixture-a6135", true, false)
            .await
            .unwrap_err()
            .starts_with("auth_required:")
    );
    assert!(!f.following.load(Ordering::SeqCst));
    f.malformed_state.store(true, Ordering::SeqCst);
    assert!(
        c.follow_state("fixture-a6135")
            .await
            .unwrap_err()
            .contains("không hợp lệ")
    );
}

#[tokio::test]
async fn concurrent_identical_updates_only_write_once() {
    let f = fixture().await;
    let c = f.client(true);
    let (a, b) = tokio::join!(
        c.set_follow("fixture-a6135", true, false),
        c.set_follow("fixture-a6135", true, false)
    );
    assert_eq!(a.unwrap()["following"], true);
    assert_eq!(b.unwrap()["following"], true);
    assert_eq!(f.mutations().await.len(), 1);
}

#[tokio::test]
async fn following_reads_real_userbox_and_mutations_invalidate_its_cache() {
    let f = fixture().await;
    let c = f.client(true);
    assert_eq!(c.list("following", 1).await.unwrap()["items"], json!([]));
    c.set_follow("fixture-a6135", true, false).await.unwrap();
    let list = c.list("following", 1).await.unwrap();
    assert_eq!(list["items"][0]["animeId"], "fixture-a6135");
    c.set_follow("fixture-a6135", false, false).await.unwrap();
    assert_eq!(c.list("following", 1).await.unwrap()["items"], json!([]));
    c.list("following", 2).await.unwrap();
    let log = f.requests.lock().await;
    assert!(log.iter().any(|r| r.starts_with("GET /tu-phim/ ")));
    assert!(
        log.iter()
            .any(|r| r.starts_with("GET /tu-phim/trang-2.html "))
    );
    assert!(!log.iter().any(|r| r.contains("/theo-doi/")));
}
