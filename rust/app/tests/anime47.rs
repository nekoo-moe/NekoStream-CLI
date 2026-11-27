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
