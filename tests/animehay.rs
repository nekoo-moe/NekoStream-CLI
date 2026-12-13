use nekostream::{animehay::parsers, domains, provider::ProviderClient};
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

const DETAIL: &str = include_str!("fixtures/animehay/detail.html");
const CATALOG: &str = include_str!("fixtures/animehay/catalog.html");
const WATCH: &str = include_str!("fixtures/animehay/watch.html");
const MODERN_DETAIL: &str = include_str!("fixtures/animehay/detail-modern.html");

#[test]
fn current_filter_config_exposes_browsable_genres() {
    let html = r#"<script type="application/json" id="fsheet-cfg">{"GENRES":{"2":"Hành động","3":"Hài hước"},"SECS":{"1":"Anime"}}</script>"#;
    let genres = parsers::genres(html, "https://animehay17.site");
    assert_eq!(genres.len(), 2);
    assert_eq!(genres[0]["slug"], "2");
    assert_eq!(genres[0]["name"], "Hành động");
    assert_eq!(
        genres[1]["url"],
        "https://animehay17.site/loc-phim/?cates%5B0%5D=3"
    );
}

#[test]
fn current_detail_layout_preserves_full_genres_and_formatted_counts() {
    let detail = parsers::detail(MODERN_DETAIL, "34", "https://animehay17.site")
        .expect("current ib-title layout is a valid detail page");
    assert_eq!(detail["id"], "fixture-34");
    assert_eq!(detail["title"], "Fixture Anime");
    assert_eq!(detail["titleAlt"], "Tên tiếng Việt | 日本語");
    assert_eq!(detail["thumbnail"], "https://animehay17.site/poster.png");
    assert_eq!(detail["status"], "Completed");
    assert_eq!(detail["statusLabel"], "Hoàn thành");
    assert_eq!(detail["year"], 2026);
    assert_eq!(detail["rating"], 8.9);
    assert_eq!(detail["ratingCount"], 16494);
    assert_eq!(detail["commentCount"], 12417);
    assert_eq!(detail["genres"], json!(["Hành động", "Shounen", "Drama"]));
    assert_eq!(detail["genreDetails"][2]["slug"], "drama-25");
    assert_eq!(detail["availableEpisodeCount"], 2);
    assert_eq!(detail["currentEpisode"], 2.0);
    assert!(detail["episodeCount"].is_null());
    assert_eq!(detail["following"], false);
}

#[test]
fn current_detail_layout_reads_ongoing_status_and_known_episode_total() {
    for (label, total) in [("2/12 tập", 12), ("183 tập", 183)] {
        let html = MODERN_DETAIL
            .replace("ib-chip--done", "ib-chip--live")
            .replace("Hoàn thành", "● Đang chiếu")
            .replace("2/?? tập", label);
        let detail = parsers::detail(&html, "34", "https://animehay17.site").unwrap();
        assert_eq!(detail["status"], "Ongoing");
        assert_eq!(detail["episodeCount"], total);
    }
}

#[test]
fn current_cards_publish_watch_label_and_url_without_inventing_missing_links() {
    let html = r#"<article class="mc"><a class="mc__link" href="/thong-tin-phim/fixture-34.html"><div class="mc__name">Fixture Anime</div></a><div class="mc__foot"><a class="mc__watch" href="/xem-phim/fixture-tap-1180-77715.html"><span class="material-icons-round">play_arrow</span><span class="mc__watch-text">Tập 1180</span></a></div></article>
    <article class="mc"><a class="mc__link" href="/thong-tin-phim/fixture-35.html"><div class="mc__name">No episode yet</div></a></article>"#;
    let cards = parsers::cards(html, "https://animehay17.site");
    assert_eq!(cards[0]["episodeLabel"], "Tập 1180");
    assert_eq!(cards[0]["currentEpisode"], 1180.0);
    assert_eq!(
        cards[0]["latestEpisodeUrl"],
        "https://animehay17.site/xem-phim/fixture-tap-1180-77715.html"
    );
    assert!(cards[1]["latestEpisodeUrl"].is_null());
    assert!(cards[1]["thumbnail"].is_null());
}

#[test]
fn special_card_labels_do_not_become_numbered_episodes() {
    let html = r#"<article class="mc"><a class="mc__link" href="/thong-tin-phim/fixture-34.html"><div class="mc__name">Fixture Anime</div></a><a class="mc__watch" href="/xem-phim/fixture-tap-sp-101.html"><span class="mc__watch-text">Tập SP 1</span></a></article>"#;
    let cards = parsers::cards(html, "https://animehay17.site");
    assert_eq!(cards[0]["episodeLabel"], "Tập SP 1");
    assert!(cards[0]["currentEpisode"].is_null());
}

#[test]
fn current_schedule_includes_hidden_weekdays_and_excludes_icon_text_from_time() {
    let schedule = parsers::schedule(
        include_str!("fixtures/animehay/schedule-modern.html"),
        "https://animehay17.site",
    );
    assert_eq!(schedule.len(), 2);
    assert_eq!(schedule[0]["day"], "Thứ 2 · 07/12");
    assert_eq!(schedule[0]["animes"][0]["id"], "fixture-4809");
    assert_eq!(schedule[0]["animes"][0]["title"], "Fixture Anime");
    assert_eq!(schedule[0]["animes"][0]["time"], "khoảng 10:58");
    assert_eq!(schedule[0]["animes"][0]["episodeLabel"], "Tập 21");
    assert_eq!(schedule[1]["day"], "Thứ 6 · hôm nay");
    assert_eq!(schedule[1]["animes"], json!([]));
}

#[test]
fn complete_metadata_and_episode_identifiers_preserve_fractional_and_special_episodes() {
    let detail = parsers::detail(DETAIL, "fixture-34", "https://animehay17.site").unwrap();
    assert_eq!(detail["id"], "fixture-34");
    assert_eq!(detail["providerId"], 34);
    assert_eq!(detail["titleAlt"], "Tên tiếng Việt | 日本語");
    assert_eq!(detail["genres"], json!(["Anime", "Hành động"]));
    assert_eq!(detail["year"], 2026);
    assert_eq!(detail["rating"], 8.9);
    assert_eq!(detail["ratingCount"], 16494);
    assert_eq!(detail["availableEpisodeCount"], 4);
    assert!(detail["episodeCount"].is_null());
    assert_eq!(detail["commentCount"], 51);
    assert!(
        detail["description"]
            .as_str()
            .unwrap()
            .contains("Đoạn thứ hai")
    );
    let episodes = parsers::episodes(DETAIL, "fixture-34", "https://animehay17.site");
    assert_eq!(
        episodes
            .iter()
            .map(|e| e["id"].as_str().unwrap())
            .collect::<Vec<_>>(),
        ["101", "102", "104", "103"]
    );
    assert_eq!(episodes[1]["number"], 1.5);
    assert!(episodes[3]["number"].is_null());
    assert_eq!(episodes[3]["label"], "SP 1");
    assert_eq!(parsers::user(DETAIL)["nickname"], "Fixture");
}
#[test]
fn all_servers_are_read_without_evaluating_javascript_or_truncating_signed_urls() {
    let servers = parsers::servers(
        WATCH,
        "https://animehay17.site/xem-phim/fixture-tap-1-101.html",
        "https://animehay17.site",
    );
    assert_eq!(servers.len(), 3);
    assert_eq!(servers[0]["name"], "AHS");
    assert_eq!(servers[1]["name"], "HY");
    assert_eq!(servers[2]["name"], "EXTRA");
    assert_eq!(
        servers[0]["embedUrl"],
        "https://main.vipah06.xyz/embed/fixture?sig=a%2Fb&part=1"
    );
    assert_eq!(servers[0]["quality"], "HD");
    assert!(servers.iter().all(|s| s["type"] == "iframe"));
    let unsafe_map = WATCH.replace(
        "https://new-player.example/embed/extra",
        "javascript:alert(1)",
    );
    assert_eq!(
        parsers::servers(
            &unsafe_map,
            "https://animehay17.site/watch",
            "https://animehay17.site"
        )
        .len(),
        2
    );
}
#[test]
fn checker_only_accepts_provider_origins_and_numbered_domains_have_bounded_identity() {
    let html = r#"<a href="https://animehay17.site/">current</a><a href="https://animehay16.site/">backup</a><a href="https://animehay17.site/path">duplicate</a><a href="https://animehay17.site.attacker.test/">evil</a><a href="https://attacker.test/?animehay17.site">evil</a><a href="https://animehay.tv/">checker</a>"#;
    assert_eq!(
        domains::animehay_checker_origins(html),
        ["https://animehay17.site", "https://animehay16.site"]
    );
    assert!(domains::matches_provider("cdn.animehay17.site", "animehay"));
    assert!(!domains::matches_provider(
        "animehay17.site.attacker.test",
        "animehay"
    ));
    assert!(!domains::matches_provider("animehayevil.site", "animehay"));
    assert!(nekostream::player::policy::is_provider_host(
        "animehay17.site"
    ));
    assert!(!nekostream::player::policy::is_provider_host(
        "animehay17.attacker.test"
    ));
}

struct Fixture {
    base: String,
    requests: Arc<Mutex<Vec<String>>>,
    followed: Arc<AtomicBool>,
    task: tokio::task::JoinHandle<()>,
}
impl Drop for Fixture {
    fn drop(&mut self) {
        self.task.abort();
    }
}
async fn fixture() -> Fixture {
    fixture_with_notifications(Vec::new()).await
}
async fn fixture_with_notifications(notification_pages: Vec<(u64, Value)>) -> Fixture {
    let notification_pages = Arc::new(notification_pages);
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let requests = Arc::new(Mutex::new(Vec::new()));
    let log = requests.clone();
    let followed = Arc::new(AtomicBool::new(false));
    let state = followed.clone();
    let task = tokio::spawn(async move {
        loop {
            let Ok((mut socket, _)) = listener.accept().await else {
                break;
            };
            let log = log.clone();
            let state = state.clone();
            let notification_pages = notification_pages.clone();
            tokio::spawn(async move {
                let mut bytes = Vec::new();
                let mut buffer = [0; 4096];
                let end = loop {
                    let n = socket.read(&mut buffer).await.unwrap_or(0);
                    if n == 0 {
                        return;
                    }
                    bytes.extend_from_slice(&buffer[..n]);
                    if let Some(end) = bytes.windows(4).position(|w| w == b"\r\n\r\n") {
                        let head = String::from_utf8_lossy(&bytes[..end]);
                        let size = head
                            .lines()
                            .find_map(|l| {
                                l.to_ascii_lowercase()
                                    .strip_prefix("content-length:")
                                    .and_then(|v| v.trim().parse::<usize>().ok())
                            })
                            .unwrap_or(0);
                        if bytes.len() >= end + 4 + size {
                            break end;
                        }
                    }
                };
                let request = String::from_utf8_lossy(&bytes).into_owned();
                let head = &request[..end];
                let path = head
                    .lines()
                    .next()
                    .unwrap()
                    .split_whitespace()
                    .nth(1)
                    .unwrap();
                let authenticated = head.contains("session=fixture-session");
                let body =
                    serde_json::from_str::<Value>(&request[end + 4..]).unwrap_or(Value::Null);
                let response = if path == "/" {
                    format!(
                        "<html>AnimeHay<script>const $user = {};</script></html>",
                        if authenticated {
                            json!({"id":42,"nickname":"Fixture"})
                        } else {
                            json!({"id":0,"nickname":""})
                        }
                    )
                } else if path.starts_with("/thong-tin-phim/") {
                    DETAIL.replace(
                        "$user_followed = false",
                        if state.load(Ordering::Relaxed) {
                            "$user_followed = true"
                        } else {
                            "$user_followed = false"
                        },
                    )
                } else if path.starts_with("/xem-phim/") {
                    WATCH.into()
                } else if path == "/api" {
                    if !authenticated {
                        json!({"authenticated":false}).to_string()
                    } else {
                        match body["action"].as_str().unwrap_or(""){
                    "data_follow"=>json!({"html":if state.load(Ordering::Relaxed){CATALOG}else{""},"pages":1,"total":u8::from(state.load(Ordering::Relaxed))}).to_string(),
                    "add_follow"=>{state.store(true,Ordering::Relaxed);"success".into()},
                    "del_follow"=>{state.store(false,Ordering::Relaxed);"success".into()},
                    "data_history"=>json!({"items":[{"movie_id":34,"name":"Fixture Anime","movie_url":"/thong-tin-phim/fixture-34.html","episode_id":102,"episode_url":"/xem-phim/fixture-tap-1.5-102.html","no_ep":"1.5","poster":"/poster.png","viewed_time":123}],"pages":1,"total":1}).to_string(),
                    "continue_watching"=>json!([{"movie_id":34,"name":"Fixture Anime","movie_url":"/thong-tin-phim/fixture-34.html","episode_id":102,"episode_url":"/xem-phim/fixture-tap-1.5-102.html","no_ep":"1.5","poster":"/poster.png","progress_pct":25}]).to_string(),
                    "load_noti_json"=>notification_pages.iter().find(|(cursor, _)| body["id_load_more"] == *cursor).map(|(_, response)| response.clone()).unwrap_or_else(||json!({"ok":true,"items":[{"notif_id":if body["id_load_more"]==0{100}else{99},"title":"Fixture notification"}],"has_more":body["id_load_more"]==0})).to_string(),
                    "save_history"=>json!({"ok":true}).to_string(),
                    _=>json!({"ok":false,"msg":"Unknown action"}).to_string(),
                }
                    }
                } else if path.contains("trang-2") {
                    CATALOG
                        .replace("fixture-34", "other-35")
                        .replace("Fixture Anime", "Other Anime")
                        .replace("1 / 2", "2 / 2")
                } else {
                    CATALOG.into()
                };
                log.lock().await.push(request);
                let reply = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    response.len(),
                    response
                );
                let _ = socket.write_all(reply.as_bytes()).await;
            });
        }
    });
    Fixture {
        base,
        requests,
        followed,
        task,
    }
}
fn client(fixture: &Fixture, authenticated: bool, dir: &std::path::Path) -> ProviderClient {
    ProviderClient::new("animehay",json!({"providerDomains":{"animehay":fixture.base}}),authenticated.then(||json!({"provider":"animehay","authConfirmed":true,"cookies":[{"name":"session","value":"fixture-session","domain":"127.0.0.1","path":"/","secure":false}]})),dir.into()).unwrap()
}
#[tokio::test]
async fn provider_contract_fetches_metadata_pagination_and_every_iframe_server() {
    let fixture = fixture().await;
    let temp = tempfile::tempdir().unwrap();
    let client = client(&fixture, false, temp.path());
    let listing = client.catalog_listing("latest", 1).await.unwrap();
    assert_eq!(listing["pagination"]["totalPages"], 2);
    assert_eq!(listing["pagination"]["totalItems"], 31);
    let second = client.catalog_listing("latest", 2).await.unwrap();
    assert_ne!(listing["items"][0]["id"], second["items"][0]["id"]);
    let detail = client.detail("fixture-34").await.unwrap();
    assert_eq!(detail["title"], "Fixture Anime");
    let episodes = client.episodes("fixture-34").await.unwrap();
    let servers = client
        .servers(episodes[0]["href"].as_str().unwrap())
        .await
        .unwrap();
    assert_eq!(servers.as_array().unwrap().len(), 3);
    for server in servers.as_array().unwrap() {
        let stream = client.resolve(server).await.unwrap();
        assert_eq!(stream["type"], "iframe");
        assert_eq!(stream["serverName"], server["name"]);
        assert_eq!(stream["headers"]["Origin"], fixture.base);
        assert!(stream.get("localStorageState").is_none());
    }
    assert!(
        client
            .servers("https://attacker.test/xem-phim/1.html")
            .await
            .unwrap_err()
            .starts_with("usage:")
    );
    assert!(
        client
            .catalog_listing("upcoming", 1)
            .await
            .unwrap_err()
            .contains("không công bố")
    );
    client.shutdown().await;
}
#[tokio::test]
async fn authenticated_accounts_follow_idempotency_history_and_notification_cursors() {
    let fixture = fixture().await;
    let temp = tempfile::tempdir().unwrap();
    let client = client(&fixture, true, temp.path());
    assert_eq!(client.auth_status().await["authenticated"], true);
    let preview = client.set_follow("fixture-34", true, true).await.unwrap();
    assert_eq!(preview["wouldChange"], true);
    assert!(!fixture.followed.load(Ordering::Relaxed));
    assert_eq!(
        client.set_follow("fixture-34", true, false).await.unwrap()["changed"],
        true
    );
    assert_eq!(
        client.set_follow("fixture-34", true, false).await.unwrap()["changed"],
        false
    );
    assert_eq!(
        client.list("following", 1).await.unwrap()["items"][0]["animeId"],
        "fixture-34"
    );
    let history = client.list("history", 1).await.unwrap();
    assert_eq!(history["items"][0]["episodeId"], "102");
    assert_eq!(history["items"][0]["episodeLabel"], "1.5");
    let notifications = client.list_all("notifications").await.unwrap();
    assert_eq!(notifications["notifications"].as_array().unwrap().len(), 2);
    assert_eq!(notifications["limitReached"], false);
    let episodes = client.episodes("fixture-34").await.unwrap();
    client
        .record_watch("fixture-34", &episodes[1])
        .await
        .unwrap();
    assert_eq!(
        client.set_follow("fixture-34", false, false).await.unwrap()["following"],
        false
    );
    let requests = fixture.requests.lock().await;
    let api: Vec<Value> = requests
        .iter()
        .filter(|r| r.starts_with("POST /api "))
        .map(|r| serde_json::from_str(r.split("\r\n\r\n").nth(1).unwrap()).unwrap())
        .collect();
    assert_eq!(
        api.iter().filter(|v| v["action"] == "add_follow").count(),
        1
    );
    assert!(
        api.iter().any(|v| v["action"] == "save_history"
            && v["episode_id"] == 102
            && v["no_ep"] == "1.5")
    );
    assert_eq!(
        api.iter()
            .filter(|v| v["action"] == "load_noti_json")
            .count(),
        2
    );
    drop(requests);
    client.shutdown().await;
}
#[tokio::test]
async fn account_pages_past_the_end_do_not_repeat_the_last_page() {
    let fixture = fixture().await;
    let temp = tempfile::tempdir().unwrap();
    let client = client(&fixture, true, temp.path());
    client.set_follow("fixture-34", true, false).await.unwrap();
    for kind in ["following", "history", "watching", "continue-watching"] {
        assert!(
            !client.list(kind, 1).await.unwrap()["items"]
                .as_array()
                .unwrap()
                .is_empty()
        );
        let second = client.list(kind, 2).await.unwrap();
        assert_eq!(second["items"], json!([]));
        assert_eq!(second["currentPage"], 2);
        assert_eq!(second["hasNextPage"], false);
    }
    client.shutdown().await;
}

#[tokio::test]
async fn notifications_beyond_the_final_cursor_return_an_empty_page() {
    let fixture = fixture().await;
    let temp = tempfile::tempdir().unwrap();
    let client = client(&fixture, true, temp.path());
    let page = client.list("notifications", 3).await.unwrap();
    assert_eq!(page["notifications"], json!([]));
    assert_eq!(page["currentPage"], 3);
    assert_eq!(page["hasNextPage"], false);
    let requests = fixture.requests.lock().await;
    let cursors: Vec<_> = requests.iter()
        .filter(|request| request.starts_with("POST /api "))
        .map(|request| serde_json::from_str::<Value>(request.split("\r\n\r\n").nth(1).unwrap()).unwrap()["id_load_more"].clone())
        .collect();
    assert_eq!(cursors, json!([0, 100]).as_array().unwrap().clone());
    drop(requests);
    client.shutdown().await;
}

#[tokio::test]
async fn notification_pagination_rejects_stalled_cyclic_and_missing_cursors() {
    for pages in [
        vec![(0, json!({"items":[],"has_more":true}))],
        vec![
            (0, json!({"items":[{"notif_id":100}],"has_more":true})),
            (100, json!({"items":[{"notif_id":100}],"has_more":true})),
        ],
        vec![
            (0, json!({"items":[{"notif_id":100}],"has_more":true})),
            (100, json!({"items":[{"notif_id":99}],"has_more":true})),
            (99, json!({"items":[{"notif_id":100}],"has_more":true})),
        ],
    ] {
        let fixture = fixture_with_notifications(pages).await;
        let temp = tempfile::tempdir().unwrap();
        let client = client(&fixture, true, temp.path());
        assert!(
            client
                .list("notifications", 3)
                .await
                .unwrap_err()
                .contains("cursor")
        );
        assert!(
            client
                .list_all("notifications")
                .await
                .unwrap_err()
                .contains("cursor")
        );
        client.shutdown().await;
    }
}

#[tokio::test]
async fn notification_pages_require_an_items_array_and_positive_page_number() {
    let fixture = fixture_with_notifications(vec![(0, json!({"ok":true,"has_more":false}))]).await;
    let temp = tempfile::tempdir().unwrap();
    let client = client(&fixture, true, temp.path());
    assert!(
        client
            .list("notifications", 0)
            .await
            .unwrap_err()
            .starts_with("usage:")
    );
    assert!(fixture.requests.lock().await.is_empty());
    assert!(
        client
            .list("notifications", 1)
            .await
            .unwrap_err()
            .contains("thiếu items")
    );
    assert!(
        client
            .list_all("notifications")
            .await
            .unwrap_err()
            .contains("thiếu items")
    );
    client.shutdown().await;
}

#[tokio::test]
async fn anonymous_account_reads_require_login_without_returning_empty_success() {
    let fixture = fixture().await;
    let temp = tempfile::tempdir().unwrap();
    let client = client(&fixture, false, temp.path());
    assert!(
        client
            .list("history", 1)
            .await
            .unwrap_err()
            .starts_with("auth_required:")
    );
    assert!(fixture.requests.lock().await.is_empty());
    client.shutdown().await;
}

#[cfg(unix)]
fn fake_player_bundle(root: &std::path::Path, script: &str) -> std::path::PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let bundle = root.join("player");
    std::fs::create_dir_all(bundle.join("cef/locales")).unwrap();
    for file in [
        "libcef.so",
        "icudtl.dat",
        "resources.pak",
        "chrome_100_percent.pak",
        "chrome_200_percent.pak",
        "locales/en-US.pak",
    ] {
        std::fs::write(bundle.join("cef").join(file), "fixture").unwrap();
    }
    std::fs::write(bundle.join("player-bundle.json"),json!({"schemaVersion":1,"cliVersion":env!("CARGO_PKG_VERSION"),"cefVersion":nekostream::playback::CEF_VERSION}).to_string()).unwrap();
    let helper = bundle.join("nekostream-player");
    std::fs::write(&helper, script).unwrap();
    std::fs::set_permissions(&helper, std::fs::Permissions::from_mode(0o700)).unwrap();
    bundle
}

#[cfg(unix)]
#[tokio::test]
async fn cli_watch_selects_fractional_episode_by_id_and_passes_selected_server_to_private_handoff()
{
    let fixture = fixture().await;
    let temp = tempfile::tempdir().unwrap();
    let bundle = fake_player_bundle(
        temp.path(),
        r#"#!/usr/bin/env python3
import json,sys
with open(sys.argv[2]) as f: context=json.load(f)
assert context['stream']['type']=='iframe'
assert context['stream']['provider']=='animehay'
assert context['stream']['serverName']=='HY'
assert context['stream']['episodeNumber']==1.5
assert context['stream']['episodeTitle']=='Tập 1.5'
assert context['stream']['url']=='https://abyss.ahay.stream/fixture'
"#,
    );
    let data = temp.path().join("data");
    nekostream::storage::Storage::new(data.clone())
        .save_settings(&json!({"discordRpcEnabled":false}))
        .unwrap();
    let output = tokio::process::Command::new(env!("CARGO_BIN_EXE_nekostream"))
        .args([
            "--provider",
            "animehay",
            "--base-url",
            &fixture.base,
            "--data-dir",
        ])
        .arg(&data)
        .arg("--player-dir")
        .arg(&bundle)
        .args([
            "watch",
            "fixture-34",
            "--episode-id",
            "102",
            "--server",
            "HY",
            "--json",
        ])
        .output()
        .await
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        serde_json::from_slice::<Value>(&output.stdout).unwrap()["data"]["played"],
        true
    );
    assert_eq!(
        nekostream::storage::Storage::new(data).history()[0]["episodeId"],
        "102"
    );
}

#[cfg(unix)]
#[tokio::test]
async fn authenticated_cli_auto_next_preserves_fractional_special_order_and_syncs_each_history() {
    let fixture = fixture().await;
    let temp = tempfile::tempdir().unwrap();
    let bundle = fake_player_bundle(
        temp.path(),
        r#"#!/usr/bin/env python3
import json, pathlib, sqlite3, stat, sys
context_path = pathlib.Path(sys.argv[2])
assert stat.S_IMODE(context_path.stat().st_mode) == 0o600
context = json.loads(context_path.read_text())
stream = context['stream']
assert stream['type'] == 'iframe'
assert stream['provider'] == 'animehay'
assert stream['serverName'] == 'HY'
assert len(context['sessions']) == 1
assert context['sessions'][0]['cookies'][0]['value'] == 'fixture-session'
database = sqlite3.connect(pathlib.Path(context['dataDir']) / 'nekostream.db')
row = database.execute("SELECT value FROM json_documents WHERE name='history.json'").fetchone()
history = json.loads(row[0]) if row else []
database.close()
record = {
    'number': stream['episodeNumber'],
    'title': stream['episodeTitle'],
    'previousLocalEpisode': history[0]['episodeId'] if history else None,
}
with pathlib.Path(__file__).with_name('handoffs.jsonl').open('a') as report:
    report.write(json.dumps(record) + '\n')
"#,
    );
    let data = temp.path().join("data");
    let storage = nekostream::storage::Storage::new(data.clone());
    storage
        .save_settings(&json!({"discordRpcEnabled":false,"autoPlayNext":true}))
        .unwrap();
    storage.save_auth_session("animehay", json!({"provider":"animehay","authConfirmed":true,"cookies":[{"name":"session","value":"fixture-session","domain":"127.0.0.1","path":"/","secure":false}]})).unwrap();
    let output = tokio::time::timeout(
        std::time::Duration::from_secs(30),
        tokio::process::Command::new(env!("CARGO_BIN_EXE_nekostream"))
            .args([
                "--provider",
                "animehay",
                "--base-url",
                &fixture.base,
                "--data-dir",
            ])
            .arg(&data)
            .arg("--player-dir")
            .arg(&bundle)
            .args([
                "watch",
                "fixture-34",
                "--episode-id",
                "101",
                "--server",
                "HY",
                "--json",
            ])
            .kill_on_drop(true)
            .output(),
    )
    .await
    .expect("auto-next must stop after the final special episode")
    .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        serde_json::from_slice::<Value>(&output.stdout).unwrap()["data"]["played"],
        true
    );
    assert!(!String::from_utf8_lossy(&output.stderr).contains("lịch sử trên máy đã được lưu"));
    for bytes in [&output.stdout, &output.stderr] {
        assert!(!String::from_utf8_lossy(bytes).contains("fixture-session"));
    }
    let handoffs: Vec<Value> = std::fs::read_to_string(bundle.join("handoffs.jsonl"))
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(
        json!(handoffs),
        json!([
            {"number":1.0,"title":"Tập 1","previousLocalEpisode":null},
            {"number":1.5,"title":"Tập 1.5","previousLocalEpisode":"101"},
            {"number":2.0,"title":"Tập 2","previousLocalEpisode":"102"},
            {"number":null,"title":"Tập SP 1","previousLocalEpisode":"104"},
        ])
    );
    let history = storage.history();
    assert_eq!(history.as_array().unwrap().len(), 1);
    assert_eq!(history[0]["episodeId"], "103");
    assert_eq!(history[0]["episodeTitle"], "Tập SP 1");
    let requests = fixture.requests.lock().await;
    let synced: Vec<Value> = requests
        .iter()
        .filter(|request| request.starts_with("POST /api "))
        .map(|request| {
            assert!(
                request
                    .split("\r\n\r\n")
                    .next()
                    .unwrap()
                    .contains("session=fixture-session")
            );
            serde_json::from_str(request.split("\r\n\r\n").nth(1).unwrap()).unwrap()
        })
        .filter(|body: &Value| body["action"] == "save_history")
        .collect();
    assert_eq!(
        json!(synced),
        json!([
            {"action":"save_history","movie_id":34,"episode_id":101,"no_ep":"1"},
            {"action":"save_history","movie_id":34,"episode_id":102,"no_ep":"1.5"},
            {"action":"save_history","movie_id":34,"episode_id":104,"no_ep":"2"},
            {"action":"save_history","movie_id":34,"episode_id":103,"no_ep":"SP 1"},
        ])
    );
}
