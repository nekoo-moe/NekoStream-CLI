use nekostream::{provider::ProviderClient, storage::Storage};
use serde_json::{Value, json};
use std::{sync::Arc, time::Duration};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
    sync::Mutex,
};
async fn fixture() -> (String, Arc<Mutex<Vec<String>>>, tokio::task::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let requests = Arc::new(Mutex::new(Vec::new()));
    let log = requests.clone();
    let task = tokio::spawn(async move {
        loop {
            let Ok((mut socket, _)) = listener.accept().await else {
                break;
            };
            let log = log.clone();
            tokio::spawn(async move {
                let mut data = Vec::new();
                let mut buffer = [0u8; 4096];
                loop {
                    let n = socket.read(&mut buffer).await.unwrap_or(0);
                    if n == 0 {
                        return;
                    }
                    data.extend_from_slice(&buffer[..n]);
                    if let Some(end) = data.windows(4).position(|w| w == b"\r\n\r\n") {
                        let head = String::from_utf8_lossy(&data[..end]);
                        let len = head
                            .lines()
                            .find_map(|l| {
                                l.to_ascii_lowercase()
                                    .strip_prefix("content-length:")
                                    .and_then(|v| v.trim().parse::<usize>().ok())
                            })
                            .unwrap_or(0);
                        if data.len() >= end + 4 + len {
                            break;
                        }
                    }
                }
                let request = String::from_utf8_lossy(&data).into_owned();
                let path = request
                    .lines()
                    .next()
                    .unwrap_or("")
                    .split_whitespace()
                    .nth(1)
                    .unwrap_or("");
                let private = request
                    .to_ascii_lowercase()
                    .contains("authorization: bearer fixture-token");
                let anime = json!({"id":7667,"link":"/phim/one-piece/m7667.html","title":"One Piece","titles":[{"title":"Đảo Hải Tặc"}],"poster":"/poster.jpg","description":"Luffy cùng băng Mũ Rơm vượt Đại Hải Trình để tìm kho báu One Piece.","genres":[{"name":"Action"},{"name":"Adventure"}],"year":1999,"score":9.2,"episodes":{"total":2},"studios":["Toei"],"duration":"24 min"});
                let response = if path.starts_with("/api/auth/refresh-token") {
                    assert!(request.contains("fixture-refresh"));
                    json!({"access_token":"fixture-token","expires_in":900})
                } else if path.starts_with("/api/anime/info/") {
                    if private {
                        json!({"data":anime})
                    } else {
                        json!({"success":false,"code":"PRIVATE_MODE","message":"Vui lòng đăng nhập"})
                    }
                } else if path.starts_with("/api/anime/7667/episodes") {
                    if private {
                        json!({"teams":[{"groups":[{"episodes":[{"number":2,"title":"Tập 2","link":"/xem/one-piece/ep-2-92"},{"number":1,"title":"Tập 1","link":"/xem/one-piece/ep-1-91"}]}]}]})
                    } else {
                        json!({"success":false,"code":"PRIVATE_MODE","message":"Vui lòng đăng nhập"})
                    }
                } else if path.starts_with("/api/anime/watch/episode/91") {
                    if private {
                        json!({"id":91,"streams":[
                            {"id":401,"server_name":"FE","url":"https://pl.vlogphim.net/file/synthetic?token=fixture","player_type":"jwplayer","quality":"1080p","subtitles":[{"file":"https://animevui.com/subtitles/fixture.vtt","label":"Tiếng Việt","default":true}]},
                            {"id":402,"server_name":"Watch Page","url":"/xem/one-piece/ep-1-91","player_type":"iframe","quality":"HD","is_default":1}
                        ]})
                    } else {
                        json!({"success":false,"code":"PRIVATE_MODE","message":"Vui lòng đăng nhập"})
                    }
                } else if path.starts_with("/api/anime/watch/episode/92") {
                    json!({"id":92,"streams":[],"access_mode":{"code":"upcoming","message":"Chưa phát hành"}})
                } else if path.starts_with("/api/search/full/") {
                    json!({"results":[anime]})
                } else if path.starts_with("/api/anime/filter") {
                    let page = if path.contains("page=2") { 2 } else { 1 };
                    json!({"success":true,"data":{"posts":[{"title":format!("Catalog {page}"),"id":100+page,"slug":format!("catalog-{page}"),"link":format!("/phim/catalog-{page}-{}",100+page),"posterUrl":"/poster.jpg","synopsis":"Full catalog synopsis","type":"TV","status":"Ongoing","current_episode":"8","episodes":"12","lang_subs":"Vi,En","rating":"2","year":2026,"views":1577,"genres":[{"name":"Action"}],"studios":[{"titles":{"en":"Studio Name"}}]}],"pagination":{"last_page":2,"current_page":page,"per_page":24,"total":25,"from":1+(page-1)*24,"to":if page==1{24}else{25}}}})
                } else if path.starts_with("/api/profile/42/list") {
                    assert!(path.contains("status=favorite"));
                    let page = if path.contains("page=2") { 2 } else { 1 };
                    json!({"items":[{"anime_id":100+page,"anime_title":format!("Saved {page}"),"poster":"/poster.jpg"}],"pagination":{"last_page":2,"current_page":page}})
                } else if path.starts_with("/api/home-page/") {
                    json!({"data":[anime]})
                } else if path.starts_with("/api/genres") {
                    json!([{"slug":"action","name":"Hành động"}])
                } else {
                    json!({"data":[]})
                };
                log.lock().await.push(request);
                let body = response.to_string();
                let reply = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = socket.write_all(reply.as_bytes()).await;
            });
        }
    });
    (origin, requests, task)
}

async fn list_fixture() -> (String, Arc<Mutex<Vec<String>>>, tokio::task::JoinHandle<()>) {
    list_fixture_with_options(false).await
}
async fn list_fixture_with_options(
    malformed: bool,
) -> (String, Arc<Mutex<Vec<String>>>, tokio::task::JoinHandle<()>) {
    use std::collections::HashSet;
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let requests = Arc::new(Mutex::new(Vec::new()));
    let log = requests.clone();
    let memberships = Arc::new(Mutex::new(HashSet::from([(
        "completed".to_owned(),
        9999u64,
    )])));
    let state = memberships.clone();
    let task = tokio::spawn(async move {
        loop {
            let Ok((mut socket, _)) = listener.accept().await else {
                break;
            };
            let log = log.clone();
            let state = state.clone();
            tokio::spawn(async move {
                let mut data = Vec::new();
                let mut buffer = [0u8; 4096];
                loop {
                    let n = socket.read(&mut buffer).await.unwrap_or(0);
                    if n == 0 {
                        return;
                    }
                    data.extend_from_slice(&buffer[..n]);
                    if let Some(end) = data.windows(4).position(|w| w == b"\r\n\r\n") {
                        let head = String::from_utf8_lossy(&data[..end]);
                        let len = head
                            .lines()
                            .find_map(|line| {
                                line.to_ascii_lowercase()
                                    .strip_prefix("content-length:")
                                    .and_then(|v| v.trim().parse::<usize>().ok())
                            })
                            .unwrap_or(0);
                        if data.len() >= end + 4 + len {
                            break;
                        }
                    }
                }
                let request = String::from_utf8_lossy(&data).into_owned();
                let request_line = request.lines().next().unwrap_or("");
                let path = request_line.split_whitespace().nth(1).unwrap_or("");
                let body = request.split_once("\r\n\r\n").map(|(_, b)| b).unwrap_or("");
                let authenticated = request
                    .to_ascii_lowercase()
                    .contains("authorization: bearer fixture-token");
                let response = if !authenticated {
                    json!({"success":false,"code":"PRIVATE_MODE","message":"Vui lòng đăng nhập"})
                } else if path.starts_with("/api/profile/add-anime") {
                    let payload: Value = serde_json::from_str(body).unwrap();
                    match payload["post_id"].as_u64().unwrap() {
                        7668 => json!({"success":true}), // Provider says success but did not persist.
                        7669 => json!({"success":false,"message":"Không thể cập nhật danh sách"}),
                        post_id => {
                            let mut state = state.lock().await;
                            state.retain(|(_, id)| *id != post_id);
                            state.insert((payload["status"].as_str().unwrap().to_owned(), post_id));
                            json!({"success":true})
                        }
                    }
                } else if path.starts_with("/api/profile/delete-anime") {
                    let payload: Value = serde_json::from_str(body).unwrap();
                    state.lock().await.remove(&(
                        payload["status"].as_str().unwrap().to_owned(),
                        payload["post_id"].as_u64().unwrap(),
                    ));
                    json!({"success":true})
                } else if malformed {
                    json!({"success":true,"payload":{}})
                } else if path.starts_with("/api/profile/42/list") {
                    let status = path
                        .split("status=")
                        .nth(1)
                        .and_then(|s| s.split('&').next())
                        .unwrap_or("");
                    let items: Vec<_> = state
                        .lock()
                        .await
                        .iter()
                        .filter(|(category, _)| category == status)
                        .map(|(_, post_id)| {
                            json!({"anime_id":post_id,"anime_title":"Fixture Anime","poster":"/poster.jpg"})
                        })
                        .collect();
                    if status == "completed" {
                        if path.contains("page=2") {
                            json!({"items":items,"pagination":{"last_page":2,"current_page":2}})
                        } else {
                            json!({"items":[{"anime_id":8888,"anime_title":"Unrelated first page","slug":"first-page"}],"pagination":{"last_page":2,"current_page":1}})
                        }
                    } else {
                        json!({"items":items,"pagination":{"last_page":1,"current_page":1}})
                    }
                } else {
                    json!({"data":[]})
                };
                log.lock().await.push(request);
                let body = response.to_string();
                let reply = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = socket.write_all(reply.as_bytes()).await;
            });
        }
    });
    (origin, requests, task)
}
fn settings(base: &str) -> Value {
    json!({"providerDomains":{"anime47":base}})
}
fn session() -> Value {
    json!({"provider":"anime47","authConfirmed":true,"accessToken":"fixture-token","cookies":[],"localStorageState":{"refresh_token":"fixture-refresh","device_name":"test"},"sessionStorageState":{"access_token":"fixture-token","user":"{\"id\":42,\"username\":\"fixture\"}"},"userId":42})
}
#[tokio::test]
async fn native_provider_keeps_full_metadata_episode_urls_and_iframe_auth() {
    let (base, requests, task) = fixture().await;
    let temp = tempfile::tempdir().unwrap();
    let client = ProviderClient::new(
        "anime47",
        settings(&base),
        Some(session()),
        temp.path().into(),
    )
    .unwrap();
    let search = client.search("one piece").await.unwrap();
    assert_eq!(search[0]["id"], "one-piece-m7667");
    assert_eq!(search[0]["titleAlt"], "Đảo Hải Tặc");
    let detail = client.detail("one-piece-m7667").await.unwrap();
    assert_eq!(detail["year"], 1999);
    assert_eq!(detail["episodeCount"], 2);
    assert_eq!(detail["genres"], json!(["Action", "Adventure"]));
    assert_eq!(detail["studios"], json!(["Toei"]));
    assert!(detail["description"].as_str().unwrap().contains("Mũ Rơm"));
    let episodes = client.episodes("one-piece-m7667").await.unwrap();
    assert_eq!(episodes[0]["number"], 1);
    assert_eq!(episodes[0]["href"], format!("{base}/xem/one-piece/ep-1-91"));
    let servers = client
        .servers(episodes[0]["href"].as_str().unwrap())
        .await
        .unwrap();
    assert_eq!(servers[0]["name"], "Watch Page");
    assert_eq!(servers[1]["name"], "FE");
    let hls = client.resolve(&servers[1]).await.unwrap();
    assert_eq!(hls["type"], "hls");
    assert!(
        hls["url"]
            .as_str()
            .unwrap()
            .starts_with("nekostream-media://proxy?")
    );
    assert_eq!(hls["subtitles"][0]["label"], "Tiếng Việt");
    assert_eq!(hls["subtitles"][0]["default"], true);
    assert!(hls.get("sessionStorageState").is_none());
    assert!(hls.get("localStorageState").is_none());
    assert!(
        client
            .servers("/xem/one-piece/ep-2-92")
            .await
            .unwrap_err()
            .contains("Chưa phát hành")
    );
    assert!(
        client
            .servers("https://attacker.example/xem/ep-1-91")
            .await
            .is_err()
    );
    let stream = client.resolve(&servers[0]).await.unwrap();
    assert_eq!(stream["type"], "iframe");
    assert_eq!(stream["provider"], "anime47");
    assert_eq!(
        stream["sessionStorageState"]["access_token"],
        "fixture-token"
    );
    assert_eq!(
        stream["localStorageState"]["refresh_token"],
        "fixture-refresh"
    );
    assert!(requests.lock().await.iter().all(|r| {
        r.to_ascii_lowercase()
            .contains("authorization: bearer fixture-token")
    }));
    client.shutdown().await;
    task.abort();
}
#[tokio::test]
async fn private_mode_returns_login_action_without_html_retry() {
    let (base, requests, task) = fixture().await;
    let temp = tempfile::tempdir().unwrap();
    let client = ProviderClient::new("anime47", settings(&base), None, temp.path().into()).unwrap();
    let error = client.detail("one-piece-m7667").await.unwrap_err();
    assert!(error.starts_with("auth_required:"));
    assert!(error.contains("--provider anime47 auth login"));
    assert_eq!(requests.lock().await.len(), 1);
    client.shutdown().await;
    task.abort();
}
#[tokio::test]
async fn expired_token_refreshes_and_persists_native_session() {
    let (base, requests, task) = fixture().await;
    let temp = tempfile::tempdir().unwrap();
    let mut s = session();
    s["accessToken"] = json!("expired");
    s["sessionStorageState"]["token_expires_at"] = json!("100");
    let client =
        ProviderClient::new("anime47", settings(&base), Some(s), temp.path().into()).unwrap();
    let servers = client.servers("/xem/one-piece/ep-1-91").await.unwrap();
    let stream = client.resolve(&servers[0]).await.unwrap();
    assert_eq!(
        stream["sessionStorageState"]["access_token"],
        "fixture-token"
    );
    assert_eq!(
        client
            .episodes("one-piece-m7667")
            .await
            .unwrap()
            .as_array()
            .unwrap()
            .len(),
        2
    );
    let saved = Storage::new(temp.path().into())
        .auth_session("anime47")
        .unwrap();
    assert_eq!(saved["accessToken"], "fixture-token");
    assert!(
        saved["sessionStorageState"]["token_expires_at"]
            .as_str()
            .unwrap()
            .parse::<i64>()
            .unwrap()
            > chrono::Utc::now().timestamp_millis() + Duration::from_secs(600).as_millis() as i64
    );
    assert!(
        requests
            .lock()
            .await
            .iter()
            .any(|r| r.contains("/auth/refresh-token"))
    );
    client.shutdown().await;
    task.abort();
}

#[tokio::test]
async fn token_refresh_cannot_undo_a_concurrent_logout_or_account_switch() {
    for replace in [false, true] {
        let temp = tempfile::tempdir().unwrap();
        let store = Storage::new(temp.path().into());
        let mut old = session();
        old["sessionStorageState"]["token_expires_at"] = json!("100");
        store.save_auth_session("anime47", old.clone()).unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let client =
            ProviderClient::new("anime47", settings(&base), Some(old), temp.path().into()).unwrap();
        let replacement = json!({"provider":"anime47", "userId":99});
        let during_refresh = async {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut buf = [0; 4096];
            let n = socket.read(&mut buf).await.unwrap();
            assert!(buf[..n].starts_with(b"POST /api/auth/refresh-token "));
            if replace {
                store
                    .save_auth_session("anime47", replacement.clone())
                    .unwrap();
            } else {
                store.clear_auth_session("anime47").unwrap();
            }
            let body = r#"{"access_token":"fixture-new","expires_in":900}"#;
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            socket.write_all(response.as_bytes()).await.unwrap();
        };
        let server = json!({"embedUrl":"/xem/fixture", "type":"iframe"});
        let (result, ()) = tokio::time::timeout(Duration::from_secs(5), async {
            tokio::join!(client.resolve(&server), during_refresh)
        })
        .await
        .unwrap();
        assert_eq!(
            store.auth_session("anime47"),
            replace.then_some(replacement)
        );
        assert!(result.is_err());
        client.shutdown().await;
    }
}

#[tokio::test]
async fn catalog_uses_real_filter_pagination_and_account_maps_current_profile_shape() {
    let (base, requests, task) = fixture().await;
    let temp = tempfile::tempdir().unwrap();
    let client = ProviderClient::new(
        "anime47",
        settings(&base),
        Some(session()),
        temp.path().into(),
    )
    .unwrap();
    let p1 = client.catalog_page("latest", 1).await.unwrap();
    let p2 = client.catalog_page("latest", 2).await.unwrap();
    assert_ne!(p1[0]["id"], p2[0]["id"]);
    assert_eq!(p1[0]["thumbnail"], format!("{base}/poster.jpg"));
    assert_eq!(p1[0]["id"], "catalog-1-m101");
    assert_eq!(p1[0]["url"], format!("{base}/phim/catalog-1-101"));
    assert_eq!(p1[0]["description"], "Full catalog synopsis");
    assert_eq!(p1[0]["currentEpisode"], 8);
    assert_eq!(p1[0]["totalEpisodes"], 12);
    assert_eq!(p1[0]["subtitleLanguages"], "Vi,En");
    assert!(
        p1[0].get("rating").is_none(),
        "age code must not become score"
    );
    assert_eq!(p1[0]["contentRating"], "2");
    let listing = client.catalog_listing("upcoming", 2).await.unwrap();
    assert_eq!(listing["pagination"]["totalItems"], 25);
    assert_eq!(listing["pagination"]["totalPages"], 2);
    assert_eq!(listing["pagination"]["hasNextPage"], false);
    assert!(listing["pagination"]["nextPage"].is_null());
    assert!(
        requests
            .lock()
            .await
            .iter()
            .any(|r| r.contains("/anime/filter?page=2&sort=latest&status=upcoming"))
    );
    let list = client.list_all("favorites").await.unwrap();
    assert_eq!(list["items"].as_array().unwrap().len(), 2);
    assert_eq!(list["items"][0]["animeId"], "m101");
    assert_eq!(list["items"][1]["title"], "Saved 2");
    assert_eq!(list["currentPage"], 2);
    assert!(
        requests
            .lock()
            .await
            .iter()
            .any(|r| r.contains("/anime/filter?page=2&sort=latest"))
    );
    client.shutdown().await;
    task.abort();
}

#[tokio::test]
async fn anime47_list_memberships_are_provider_synced_idempotent_and_removable() {
    let (base, requests, task) = list_fixture().await;
    let temp = tempfile::tempdir().unwrap();
    let client = ProviderClient::new(
        "anime47",
        settings(&base),
        Some(session()),
        temp.path().into(),
    )
    .unwrap();

    let state = client.follow_state("one-piece-m7667").await.unwrap();
    assert_eq!(state["provider"], "anime47");
    assert_eq!(state["following"], false);
    assert_eq!(state["listStatuses"], json!([]));

    let preview = client
        .set_list_status("one-piece-m7667", Some("favorite"), true)
        .await
        .unwrap();
    assert_eq!(preview["wouldChange"], true);
    assert_eq!(preview["changed"], false);
    assert_eq!(
        client.follow_state("one-piece-m7667").await.unwrap()["following"],
        false
    );

    let favorite = client
        .set_list_status("one-piece-m7667", Some("favorite"), false)
        .await
        .unwrap();
    assert_eq!(favorite["changed"], true);
    assert_eq!(favorite["listStatuses"], json!(["favorite"]));
    let moved = client
        .set_list_status("one-piece-m7667", Some("watching"), false)
        .await
        .unwrap();
    assert_eq!(moved["listStatuses"], json!(["watching"]));
    let already_watching = client
        .set_follow("one-piece-m7667", true, false)
        .await
        .unwrap();
    assert_eq!(already_watching["changed"], false);

    for category in ["completed", "on_hold", "dropped", "plan_to_watch"] {
        let updated = client
            .set_list_status("one-piece-m7667", Some(category), false)
            .await
            .unwrap();
        assert!(
            updated["listStatuses"]
                .as_array()
                .unwrap()
                .contains(&json!(category))
        );
    }
    assert!(
        client
            .set_list_status("one-piece-m7667", Some("unsupported"), false)
            .await
            .unwrap_err()
            .starts_with("usage:")
    );
    assert!(
        client
            .set_follow("one-piece-m7668", true, false)
            .await
            .unwrap_err()
            .contains("chưa được đồng bộ")
    );
    assert!(
        client
            .set_follow("one-piece-m7669", true, false)
            .await
            .unwrap_err()
            .contains("Không thể cập nhật danh sách")
    );

    let unfollowed = client
        .set_follow("one-piece-m7667", false, false)
        .await
        .unwrap();
    assert_eq!(unfollowed["following"], false);
    assert_eq!(unfollowed["listStatuses"], json!([]));

    let requests = requests.lock().await;
    assert!(requests.iter().any(|request| {
        request.starts_with("POST /api/profile/add-anime?lang=vi")
            && request.contains("\"status\":\"favorite\"")
            && request.contains("\"post_id\":7667")
    }));
    assert!(requests.iter().any(|request| {
        request.starts_with("DELETE /api/profile/delete-anime?lang=vi")
            && request.contains("\"status\":\"plan_to_watch\"")
            && request.contains("\"post_id\":7667")
    }));
    drop(requests);
    client.shutdown().await;
    task.abort();
}

#[tokio::test]
async fn anime47_follow_requires_an_authenticated_provider_session() {
    let (base, requests, task) = list_fixture().await;
    let temp = tempfile::tempdir().unwrap();
    let client = ProviderClient::new("anime47", settings(&base), None, temp.path().into()).unwrap();
    let error = client
        .set_follow("one-piece-m7667", true, false)
        .await
        .unwrap_err();
    assert!(error.starts_with("auth_required:"));
    assert!(error.contains("--provider anime47 auth login"));
    assert!(requests.lock().await.is_empty());
    client.shutdown().await;
    task.abort();
}

#[tokio::test]
async fn anime47_follow_uses_terminal_post_id_after_numbers_in_the_title() {
    let (base, requests, task) = list_fixture().await;
    let temp = tempfile::tempdir().unwrap();
    let client = ProviderClient::new(
        "anime47",
        settings(&base),
        Some(session()),
        temp.path().into(),
    )
    .unwrap();
    for id in [
        "https://unrelated.invalid/phim/movie/m10191.html",
        "../../m10191",
    ] {
        assert!(
            client
                .set_list_status(id, Some("favorite"), false)
                .await
                .unwrap_err()
                .starts_with("usage:")
        );
    }
    assert!(requests.lock().await.is_empty());
    for id in [
        "tensei-shitara-slime-datta-ken-movie-2-soukai-no-namida-hen-1-m10191".to_owned(),
        format!(
            "{base}/phim/tensei-shitara-slime-datta-ken-movie-2-soukai-no-namida-hen-1/m10191.html"
        ),
    ] {
        let state = client
            .set_list_status(&id, Some("favorite"), false)
            .await
            .unwrap();
        assert_eq!(state["providerId"], "10191");
    }
    assert!(
        client
            .follow_state("movie-2-without-terminal-id")
            .await
            .unwrap_err()
            .starts_with("usage:")
    );
    let requests = requests.lock().await;
    let mutation = requests
        .iter()
        .find(|request| request.starts_with("POST "))
        .unwrap();
    assert!(mutation.contains("\"post_id\":10191"));
    assert!(!mutation.contains("\"post_id\":2,"));
    drop(requests);
    client.shutdown().await;
    task.abort();
}

#[tokio::test]
async fn anime47_follow_checks_pagination_and_rejects_malformed_list_state() {
    let temp = tempfile::tempdir().unwrap();
    let (base, requests, task) = list_fixture().await;
    let client = ProviderClient::new(
        "anime47",
        settings(&base),
        Some(session()),
        temp.path().into(),
    )
    .unwrap();
    let state = client.follow_state("different-slug-m9999").await.unwrap();
    assert_eq!(state["following"], true);
    assert_eq!(state["listStatus"], "completed");
    assert!(
        requests
            .lock()
            .await
            .iter()
            .any(|request| request.contains("status=completed&page=2"))
    );
    client.shutdown().await;
    task.abort();

    let (base, requests, task) = list_fixture_with_options(true).await;
    let client = ProviderClient::new(
        "anime47",
        settings(&base),
        Some(session()),
        temp.path().into(),
    )
    .unwrap();
    assert!(
        client
            .set_follow("one-piece-m7667", false, false)
            .await
            .unwrap_err()
            .contains("phản hồi danh sách không hợp lệ")
    );
    assert!(
        !requests
            .lock()
            .await
            .iter()
            .any(|request| request.starts_with("POST ") || request.starts_with("DELETE "))
    );
    client.shutdown().await;
    task.abort();
}
