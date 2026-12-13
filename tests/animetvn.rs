//! AnimeTVN network and executable contracts use only a local synthetic session.
use nekostream::animetvn::AnimeTvnClient;
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    process::{Command, Output, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
};

const ANIME: &str = "f7489-gensou-suikoden";
const EPISODE: &str = "f194075-gensou-suikoden-tap-01";

#[derive(Clone)]
struct Request {
    method: String,
    path: String,
    headers: HashMap<String, String>,
    body: String,
}
impl Request {
    fn header(&self, name: &str) -> &str {
        self.headers.get(name).map(String::as_str).unwrap_or("")
    }
    fn form(&self) -> HashMap<String, String> {
        url::form_urlencoded::parse(self.body.as_bytes())
            .into_owned()
            .collect()
    }
}
#[derive(Default)]
struct State {
    requests: Mutex<Vec<Request>>,
    generation: AtomicUsize,
    wrong_page: AtomicBool,
    malformed_servers: AtomicBool,
    redirect_resolution: AtomicBool,
    unsafe_embed: AtomicBool,
    modern_player: AtomicBool,
    modern_detail: AtomicBool,
    redirect_hits: AtomicUsize,
}
struct Fixture {
    base: String,
    state: Arc<State>,
    task: tokio::task::JoinHandle<()>,
    data: tempfile::TempDir,
}
impl Drop for Fixture {
    fn drop(&mut self) {
        self.task.abort();
    }
}
impl Fixture {
    async fn new() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let state = Arc::new(State::default());
        let shared = state.clone();
        let origin = base.clone();
        let task = tokio::spawn(async move {
            while let Ok((mut socket, _)) = listener.accept().await {
                let state = shared.clone();
                let base = origin.clone();
                tokio::spawn(async move {
                    let Some(request) = read_request(&mut socket).await else {
                        return;
                    };
                    state.requests.lock().unwrap().push(request.clone());
                    let (status, headers, body) = response(&base, &request, &state);
                    let reply = format!(
                        "HTTP/1.1 {status}\r\n{headers}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    );
                    let _ = socket.write_all(reply.as_bytes()).await;
                });
            }
        });
        Self {
            base,
            state,
            task,
            data: tempfile::tempdir().unwrap(),
        }
    }
    fn client(&self) -> AnimeTvnClient {
        AnimeTvnClient::new(
            json!({"providerDomains":{"animetvn":self.base}}),
            None,
            self.data.path().to_owned(),
        )
        .unwrap()
    }
    async fn cli(&self, args: &[&str]) -> Output {
        let base = self.base.clone();
        let data = self.data.path().to_owned();
        let args: Vec<String> = args.iter().map(|value| (*value).to_owned()).collect();
        tokio::task::spawn_blocking(move || {
            Command::new(env!("CARGO_BIN_EXE_nekostream"))
                .args([
                    "--json",
                    "--provider",
                    "animetvn",
                    "--base-url",
                    &base,
                    "--data-dir",
                ])
                .arg(data)
                .args(args)
                .stdin(Stdio::null())
                .env_remove("NEKOSTREAM_DATA_DIR")
                .env_remove("NEKOSTREAM_PLAYER_DIR")
                .env_remove("NEKOSTREAM_PLAYER_PATH")
                .env_remove("NEKOSTREAM_CEF_DIR")
                .output()
                .unwrap()
        })
        .await
        .unwrap()
    }
}

async fn read_request(socket: &mut TcpStream) -> Option<Request> {
    let mut bytes = Vec::new();
    let mut buffer = [0; 4096];
    loop {
        let size = socket.read(&mut buffer).await.ok()?;
        if size == 0 || bytes.len() > 1024 * 1024 {
            return None;
        }
        bytes.extend_from_slice(&buffer[..size]);
        let Some(end) = bytes.windows(4).position(|value| value == b"\r\n\r\n") else {
            continue;
        };
        let head = String::from_utf8_lossy(&bytes[..end]);
        let mut first = head.lines().next()?.split_whitespace();
        let method = first.next()?.to_owned();
        let path = first.next()?.to_owned();
        let headers: HashMap<String, String> = head
            .lines()
            .skip(1)
            .filter_map(|line| {
                let (key, value) = line.split_once(':')?;
                Some((key.to_ascii_lowercase(), value.trim().to_owned()))
            })
            .collect();
        let length = headers
            .get("content-length")
            .and_then(|value| value.parse().ok())
            .unwrap_or(0);
        if bytes.len() >= end + 4 + length {
            return Some(Request {
                method,
                path,
                headers,
                body: String::from_utf8_lossy(&bytes[end + 4..end + 4 + length]).into_owned(),
            });
        }
    }
}
fn wrap(base: &str, body: &str) -> String {
    format!(
        "<html><head><meta name='csrf-token' content='fixture-csrf'></head><body>{}</body></html>",
        body.replace("https://animetvn.gay", base)
    )
}
fn card(id: &str, title: &str) -> String {
    format!(
        "<div class='item'><a href='/thong-tin-phim/{id}.html' title='{title}'><img data-src='/poster.jpg'></a><h3 class='title'>{title}</h3><span class='time'>08/24 Tập</span><span class='year'>Q4 2026</span><span class='viewed'>1,250</span></div>"
    )
}
fn catalog(page: u32, wrong: bool, search: bool) -> String {
    let item = if page == 1 {
        card(ANIME, "Gensou Suikoden")
    } else {
        card(
            "f9000-alternate-canonical",
            if search {
                "Different Canonical Name"
            } else {
                "Next Page Anime"
            },
        )
    };
    format!(
        "<div class='film-list'>{item}</div><ul class='pagination'><li class='active'>{}</li><li><a href='?page=1'>1</a></li><li><a href='?page=2'>2</a></li></ul>",
        if wrong { 1 } else { page }
    )
}
fn response(base: &str, request: &Request, state: &State) -> (&'static str, String, String) {
    let url = url::Url::parse(&format!("{base}{}", request.path)).unwrap();
    let path = url.path().strip_prefix("/index.php").unwrap_or(url.path());
    let page = url
        .query_pairs()
        .find(|(key, _)| key == "page")
        .and_then(|(_, value)| value.parse::<u32>().ok())
        .unwrap_or(1);
    let html_headers = "Content-Type: text/html; charset=UTF-8\r\nSet-Cookie: animetvn_session=fixture-session; Path=/; HttpOnly\r\n".to_owned();
    if path == "/xem-phim/nguon" {
        let token = serde_json::from_str::<Value>(&request.body).unwrap_or(Value::Null);
        let expected = format!("fixture-token-{}", state.generation.load(Ordering::SeqCst));
        if request.method != "POST"
            || !request
                .header("cookie")
                .contains("animetvn_session=fixture-session")
            || request.header("x-csrf-token") != "fixture-csrf"
            || !request
                .header("content-type")
                .starts_with("application/json")
            || !request
                .header("referer")
                .starts_with(&format!("{base}/xem-phim/"))
            || token["token"] != expected
        {
            return (
                "419 Authentication Timeout",
                String::new(),
                "invalid modern playback request".into(),
            );
        }
        return (
            "200 OK",
            "Content-Type: application/json\r\n".into(),
            json!({"url":"https://player.example/embed/fresh?signature=a%2Fb"}).to_string(),
        );
    }
    if path.starts_with("/ajax/") {
        if request.method != "POST"
            || !request
                .header("cookie")
                .contains("animetvn_session=fixture-session")
            || request.header("x-csrf-token") != "fixture-csrf"
            || request.header("x-requested-with") != "XMLHttpRequest"
            || request.header("origin") != base
            || !request
                .header("referer")
                .starts_with(&format!("{base}/xem-phim/"))
            || !request
                .header("content-type")
                .starts_with("application/x-www-form-urlencoded")
        {
            return (
                "419 Authentication Timeout",
                String::new(),
                "invalid fixture session or CSRF".into(),
            );
        }
        let form = request.form();
        let data = if path == "/ajax/getExtraLinks" {
            if state.malformed_servers.load(Ordering::SeqCst) {
                return (
                    "200 OK",
                    "Content-Type: application/json\r\n".into(),
                    "not JSON".into(),
                );
            }
            if form.get("epid").map(String::as_str) != Some("194075") {
                return (
                    "422 Unprocessable Entity",
                    String::new(),
                    "incorrect episode identity".into(),
                );
            }
            let generation = state.generation.fetch_add(1, Ordering::SeqCst) + 1;
            json!({"success":true,"links":[{"id":1001,"name":"HDX","link":format!("opaque-1001-{generation}")},{"id":1002,"name":"DU","link":format!("opaque-1002-{generation}")}]})
        } else if path == "/ajax/getExtraLink" {
            if state.redirect_resolution.load(Ordering::SeqCst) {
                return (
                    "307 Temporary Redirect",
                    format!("Location: {base}/redirect-target\r\n"),
                    String::new(),
                );
            }
            let id = form.get("id").map(String::as_str).unwrap_or("");
            let expected = format!("opaque-{id}-{}", state.generation.load(Ordering::SeqCst));
            if !matches!(id, "1001" | "1002") || form.get("link") != Some(&expected) {
                return (
                    "422 Unprocessable Entity",
                    String::new(),
                    "stale server token".into(),
                );
            }
            json!({"success":true,"link":if state.unsafe_embed.load(Ordering::SeqCst) {"javascript:alert(1)"} else {"https://abyss.to/embed/fixture?signature=a%2Fb&expires=9999999999"}})
        } else {
            return ("404 Not Found", String::new(), String::new());
        };
        return (
            "200 OK",
            "Content-Type: application/json\r\n".into(),
            data.to_string(),
        );
    }
    let body = match path {
        "/" => include_str!("fixtures/animetvn/genres.html").to_owned(),
        "/thong-tin-phim/f7489-gensou-suikoden.html" if state.modern_detail.load(Ordering::SeqCst) => include_str!("fixtures/animetvn/public-modern-detail.html").to_owned(),
        "/thong-tin-phim/f7489-gensou-suikoden.html" => include_str!("fixtures/animetvn/detail-latest.html").to_owned(),
        "/thong-tin-phim/f999-malformed.html" => "<p>Changed provider markup</p>".into(),
        "/xem-phim/f194075-gensou-suikoden-tap-01.html" if state.modern_player.load(Ordering::SeqCst) => {
            let generation = state.generation.fetch_add(1, Ordering::SeqCst) + 1;
            include_str!("fixtures/animetvn/modern-player.html")
                .replace("fixture-token-generation", &format!("fixture-token-{generation}"))
                .replace("https://animetvn.gay", base)
        },
        "/xem-phim/f194075-gensou-suikoden-tap-01.html" => format!("{}<div class='eplist'><ul><li class='svep'><span class='svname'>Special</span><a class='tapphim' href='/xem-phim/f200000-special-85.html'>8.5</a><a class='tapphim' href='/xem-phim/f200001-ova.html'>OVA</a></li></ul></div>", include_str!("fixtures/animetvn/watch.html")),
        "/nhom/anime.html" | "/nhom/phim-sap-chieu.html" | "/bang-xep-hang.html" => catalog(page, state.wrong_page.load(Ordering::SeqCst), false),
        "/lich-chieu-phim.html" => "<div class='row-lcp'><h3 class='lcp-day-title'>Thứ 2</h3><div class='lcp-film'><a class='lcp-film-name' href='/thong-tin-phim/f7489-gensou-suikoden.html'>Gensou Suikoden</a><img src='/poster.jpg'><span class='lcp-film-timer'>20:30</span><span class='lcp-film-latest-ep'>Tập 09</span></div></div><div class='row-lcp'><h3 class='lcp-day-title'>Thứ 3</h3></div>".into(),
        "/the-loai/hanh-dong.html" => catalog(page, false, false),
        "/redirect-target" => { state.redirect_hits.fetch_add(1, Ordering::SeqCst); String::new() },
        _ if path.starts_with("/tim-kiem/") => catalog(page, false, true),
        _ => return ("404 Not Found", String::new(), "fixture not found".into()),
    };
    ("200 OK", html_headers, wrap(base, &body))
}

#[tokio::test]
async fn modern_player_uses_advertised_embeds_without_legacy_ajax_or_preroll() {
    let fixture = Fixture::new().await;
    fixture.state.modern_player.store(true, Ordering::SeqCst);
    let client = fixture.client();
    let servers = client.servers(EPISODE).await.unwrap();
    assert_eq!(servers.as_array().unwrap().len(), 2);
    assert_eq!(servers[0]["id"], "3");
    assert_eq!(servers[0]["name"], "#4-HYD");
    let stream = client.resolve(&servers[0]).await.unwrap();
    assert_eq!(stream["url"], "https://playhydrax.com/?v=fixture%2Fvideo");
    assert_eq!(stream["type"], "iframe");
    assert!(
        fixture
            .state
            .requests
            .lock()
            .unwrap()
            .iter()
            .all(|request| request.method == "GET")
    );
    assert!(!stream.to_string().contains("advertisement"));
    client.shutdown().await;
}

#[tokio::test]
async fn modern_player_resolves_fresh_encrypted_tokens_with_json_and_matching_csrf() {
    let fixture = Fixture::new().await;
    fixture.state.modern_player.store(true, Ordering::SeqCst);
    let client = fixture.client();
    let servers = client.servers(EPISODE).await.unwrap();
    let mut server = servers[1].clone();
    server["link"] = json!("caller-supplied-stale-token");
    let stream = client.resolve(&server).await.unwrap();
    assert_eq!(
        stream["url"],
        "https://player.example/embed/fresh?signature=a%2Fb"
    );
    assert_eq!(stream["serverName"], "#1-TVN");
    assert!(fixture.state.generation.load(Ordering::SeqCst) >= 2);
    assert_eq!(
        fixture
            .state
            .requests
            .lock()
            .unwrap()
            .iter()
            .filter(|request| request.method == "POST")
            .count(),
        1
    );
    let public = stream.to_string();
    assert!(!public.contains("fixture-token"));
    assert!(!public.contains("fixture-csrf"));
    client.shutdown().await;
}

#[tokio::test]
async fn modern_episode_list_uses_complete_detail_markup_without_a_watch_request() {
    let fixture = Fixture::new().await;
    fixture.state.modern_detail.store(true, Ordering::SeqCst);
    let client = fixture.client();
    let episodes = client.episodes(ANIME).await.unwrap();
    assert_eq!(episodes.as_array().unwrap().len(), 3);
    assert_eq!(episodes[0]["providerId"], 194075);
    assert_eq!(episodes[1]["number"], 8.5);
    assert_eq!(episodes[2]["label"], "Trailer");
    assert_eq!(
        fixture.state.requests.lock().unwrap().len(),
        1,
        "the complete detail list already includes every server group"
    );
    client.shutdown().await;
}

#[tokio::test]
async fn front_controller_watch_urls_from_provider_navigation_are_accepted() {
    let fixture = Fixture::new().await;
    fixture.state.modern_player.store(true, Ordering::SeqCst);
    let client = fixture.client();
    let watch = format!("{}/index.php/xem-phim/{EPISODE}.html", fixture.base);
    let servers = client.servers(&watch).await.unwrap();
    assert_eq!(servers[0]["watchUrl"], watch);
    assert_eq!(
        client.resolve(&servers[0]).await.unwrap()["serverName"],
        "#4-HYD"
    );
    client.shutdown().await;
}
fn ok(output: Output) -> Value {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(!output.stdout.contains(&0x1b));
    let value: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["schemaVersion"], 1);
    assert_eq!(value["status"], "ok");
    value["data"].clone()
}
fn error(output: Output, code: i32) -> Value {
    assert_eq!(
        output.status.code(),
        Some(code),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stdout.is_empty());
    let value: Value = serde_json::from_slice(&output.stderr).unwrap();
    assert_eq!(value["status"], "error");
    value["error"].clone()
}

#[tokio::test]
async fn search_and_catalog_keep_provider_alias_matches_and_real_pagination() {
    let fixture = Fixture::new().await;
    let client = fixture.client();
    let search = client.search("Gensou Suikoden").await.unwrap();
    assert_eq!(search.as_array().unwrap().len(), 2);
    assert_eq!(search[0]["id"], ANIME);
    assert_eq!(search[1]["id"], "f9000-alternate-canonical");
    {
        let requests = fixture.state.requests.lock().unwrap();
        let search_requests: Vec<_> = requests
            .iter()
            .filter(|request| request.path.starts_with("/tim-kiem/"))
            .collect();
        assert!(!search_requests.is_empty());
        assert!(
            search_requests
                .iter()
                .all(|request| !request.path.contains('+'))
        );
        assert!(
            search_requests
                .iter()
                .any(|request| request.path.contains("%20"))
        );
    }
    let catalog = client.catalog_listing("latest", 1).await.unwrap();
    assert_eq!(catalog["pagination"]["currentPage"], 1);
    assert_eq!(catalog["pagination"]["totalPages"], 2);
    assert_eq!(catalog["pagination"]["nextPage"], 2);
    let second = client.catalog_listing("latest", 2).await.unwrap();
    assert_eq!(second["items"][0]["title"], "Next Page Anime");
    assert_eq!(second["pagination"]["hasNextPage"], false);
    for section in ["trending", "upcoming"] {
        assert_eq!(
            client.catalog_page(section, 1).await.unwrap()[0]["source"],
            "animetvn"
        );
    }
    assert!(
        client
            .catalog_listing("latest", 0)
            .await
            .unwrap_err()
            .starts_with("usage:")
    );
    client.shutdown().await;
}

#[tokio::test]
async fn full_metadata_and_watch_page_keep_every_episode_including_fractional_and_specials() {
    let fixture = Fixture::new().await;
    let client = fixture.client();
    let detail = client.detail(ANIME).await.unwrap();
    assert_eq!(detail["title"], "Gensou Suikoden");
    assert_eq!(detail["providerId"], 7489);
    assert_eq!(detail["year"], 2026);
    assert_eq!(detail["season"], 4);
    assert_eq!(detail["currentEpisode"], 8.0);
    assert_eq!(detail["episodeCount"], 24);
    assert_eq!(detail["status"], "Ongoing");
    assert_eq!(detail["rating"], 10.0);
    assert_eq!(detail["ratingCount"], 3);
    assert_eq!(detail["viewCount"], 970);
    assert_eq!(detail["followerCount"], 17);
    assert_eq!(detail["commentCount"], 2);
    assert_eq!(detail["rank"], 6058);
    assert_eq!(detail["studios"][0]["name"], "Konami animation");
    assert_eq!(detail["genres"].as_array().unwrap().len(), 4);
    assert_eq!(detail["synonyms"].as_array().unwrap().len(), 2);
    assert!(!detail["description"].as_str().unwrap().is_empty());
    assert!(detail["providerMetadata"]["fields"].is_object());
    assert!(
        detail["watchUrl"]
            .as_str()
            .unwrap()
            .starts_with(&fixture.base)
    );
    let episodes = client.episodes(ANIME).await.unwrap();
    let episodes = episodes.as_array().unwrap();
    assert_eq!(
        episodes.len(),
        11,
        "detail's five latest links must not truncate the watch list"
    );
    assert_eq!(episodes[0]["id"], EPISODE);
    assert_eq!(episodes[7]["number"], 8.0);
    assert_eq!(episodes[8]["number"], 8.5);
    assert!(
        episodes
            .iter()
            .any(|episode| episode["label"] == "Trailer" && episode["number"].is_null())
    );
    assert!(
        episodes
            .iter()
            .any(|episode| episode["label"] == "OVA" && episode["number"].is_null())
    );
    assert!(
        episodes
            .iter()
            .all(|episode| episode["href"].as_str().unwrap().starts_with(&fixture.base))
    );
    client.shutdown().await;
}

#[tokio::test]
async fn schedule_and_genres_preserve_source_navigation_and_empty_days() {
    let fixture = Fixture::new().await;
    let client = fixture.client();
    let genres = client.genres().await.unwrap();
    assert!(
        genres
            .as_array()
            .unwrap()
            .iter()
            .any(|genre| genre["slug"] == "hanh-dong")
    );
    assert_eq!(
        client.genre("hanh-dong", 2).await.unwrap()[0]["title"],
        "Next Page Anime"
    );
    let schedule = client.schedule().await.unwrap();
    assert_eq!(schedule[0]["day"], "Thứ 2");
    assert_eq!(schedule[0]["animes"][0]["time"], "20:30");
    assert_eq!(schedule[0]["animes"][0]["episodeLabel"], "Tập 09");
    assert_eq!(schedule[1]["animes"], json!([]));
    client.shutdown().await;
}

#[tokio::test]
async fn iframe_resolution_reloads_rotating_tokens_and_keeps_sessions_private() {
    let fixture = Fixture::new().await;
    let client = fixture.client();
    let servers = client.servers(EPISODE).await.unwrap();
    assert_eq!(servers.as_array().unwrap().len(), 2);
    assert_eq!(servers[0]["name"], "HDX");
    let mut selected = servers[1].clone();
    selected["link"] = json!("caller-supplied-stale-token");
    let stream = client.resolve(&selected).await.unwrap();
    assert_eq!(fixture.state.generation.load(Ordering::SeqCst), 2);
    assert_eq!(stream["provider"], "animetvn");
    assert_eq!(stream["type"], "iframe");
    assert_eq!(stream["serverName"], "DU");
    assert_eq!(stream["headers"]["Origin"], fixture.base);
    assert_eq!(
        stream["headers"]["Referer"],
        format!("{}/xem-phim/{EPISODE}.html", fixture.base)
    );
    assert_eq!(
        stream["url"],
        "https://abyss.to/embed/fixture?signature=a%2Fb&expires=9999999999"
    );
    let public = stream.to_string();
    for secret in [
        "fixture-session",
        "fixture-csrf",
        "opaque-",
        "caller-supplied",
        "cookies",
        "localStorageState",
        "sessionStorageState",
    ] {
        assert!(!public.contains(secret));
    }
    {
        let requests = fixture.state.requests.lock().unwrap();
        let resolution = requests
            .iter()
            .find(|request| request.path == "/ajax/getExtraLink")
            .unwrap();
        assert_eq!(
            resolution.form().get("link").map(String::as_str),
            Some("opaque-1002-2")
        );
    }
    client.shutdown().await;
}

#[tokio::test]
async fn invalid_pages_cross_origin_inputs_and_mutation_redirects_fail_closed() {
    let fixture = Fixture::new().await;
    let external = Fixture::new().await;
    let client = fixture.client();
    assert!(
        client
            .detail(&format!("{}/thong-tin-phim/{ANIME}.html", external.base))
            .await
            .unwrap_err()
            .starts_with("usage:")
    );
    assert!(
        client
            .servers(&format!("{}/xem-phim/{EPISODE}.html", external.base))
            .await
            .unwrap_err()
            .starts_with("usage:")
    );
    assert!(client.resolve(&json!({"id":"1001","watchUrl":format!("{}/xem-phim/{EPISODE}.html", external.base)})).await.unwrap_err().starts_with("usage:"));
    assert!(external.state.requests.lock().unwrap().is_empty());
    assert!(
        client
            .detail("f404-missing")
            .await
            .unwrap_err()
            .starts_with("not_found:")
    );
    assert!(
        client
            .detail("f999-malformed")
            .await
            .unwrap_err()
            .starts_with("not_found:")
    );
    fixture.state.wrong_page.store(true, Ordering::SeqCst);
    assert!(
        client
            .catalog_listing("latest", 2)
            .await
            .unwrap_err()
            .contains("sai trang")
    );
    fixture
        .state
        .malformed_servers
        .store(true, Ordering::SeqCst);
    assert!(client.servers(EPISODE).await.unwrap_err().contains("JSON"));
    fixture
        .state
        .malformed_servers
        .store(false, Ordering::SeqCst);
    let selected = client.servers(EPISODE).await.unwrap()[0].clone();
    fixture
        .state
        .redirect_resolution
        .store(true, Ordering::SeqCst);
    assert!(client.resolve(&selected).await.unwrap_err().contains("307"));
    assert_eq!(fixture.state.redirect_hits.load(Ordering::SeqCst), 0);
    fixture
        .state
        .redirect_resolution
        .store(false, Ordering::SeqCst);
    fixture.state.unsafe_embed.store(true, Ordering::SeqCst);
    assert!(
        client
            .resolve(&selected)
            .await
            .unwrap_err()
            .starts_with("stream_not_found:")
    );
    client.shutdown().await;
}

#[tokio::test]
async fn executable_supports_animetvn_settings_browsing_and_structured_failures() {
    let fixture = Fixture::new().await;
    let doctor = ok(fixture.cli(&["doctor"]).await);
    assert_eq!(doctor["provider"], "animetvn");
    assert!(
        doctor["supportedProviders"]
            .as_array()
            .unwrap()
            .iter()
            .any(|provider| provider == "animetvn")
    );
    ok(fixture
        .cli(&["settings", "set", "defaultProvider", "animetvn"])
        .await);
    ok(fixture
        .cli(&["settings", "set", "providerDomains.animetvn", &fixture.base])
        .await);
    let settings = ok(fixture.cli(&["settings", "show"]).await);
    assert_eq!(settings["defaultProvider"], "animetvn");
    assert_eq!(settings["providerDomains"]["animetvn"], fixture.base);
    let listing = ok(fixture.cli(&["catalog", "--page", "2"]).await);
    assert_eq!(listing["items"][0]["title"], "Next Page Anime");
    assert_eq!(
        ok(fixture.cli(&["detail", ANIME]).await)["title"],
        "Gensou Suikoden"
    );
    assert_eq!(
        ok(fixture.cli(&["episodes", ANIME]).await)
            .as_array()
            .unwrap()
            .len(),
        11
    );
    let stream = ok(fixture.cli(&["resolve", EPISODE, "--server", "DU"]).await);
    assert_eq!(stream["provider"], "animetvn");
    assert_eq!(stream["serverName"], "DU");
    assert_eq!(
        error(fixture.cli(&["detail", "f404-missing"]).await, 4)["code"],
        "not_found"
    );
    assert_eq!(
        error(fixture.cli(&["watch", ANIME]).await, 2)["code"],
        "usage"
    );
    assert_eq!(
        error(fixture.cli(&["follow", ANIME, "--check"]).await, 3)["code"],
        "auth_required"
    );
    let help = fixture.cli(&["auth", "login", "--help"]).await;
    assert!(help.status.success());
    let help = String::from_utf8(help.stdout).unwrap();
    assert!(help.contains("--username"));
    assert!(help.contains("--password-file"));
}

#[cfg(unix)]
#[tokio::test]
async fn watch_handoff_keeps_selected_iframe_and_records_browser_history_only_on_success() {
    use std::os::unix::fs::PermissionsExt;
    let fixture = Fixture::new().await;
    let bundle = fixture.data.path().join("player");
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
    std::fs::write(
        bundle.join("player-bundle.json"),
        json!({
            "schemaVersion":1,"cliVersion":env!("CARGO_PKG_VERSION"),
            "cefVersion":nekostream::playback::CEF_VERSION
        })
        .to_string(),
    )
    .unwrap();
    let helper = bundle.join("nekostream-player");
    std::fs::write(
        &helper,
        r#"#!/usr/bin/env python3
import json,sys,os
with open(sys.argv[2]) as f: context=json.load(f)
stream=context['stream']
assert os.stat(sys.argv[2]).st_mode & 0o077 == 0
assert stream['provider']=='animetvn'
assert stream['type']=='iframe'
assert stream['serverName']=='DU'
assert stream['episodeNumber']==1
assert stream['title']=='Gensou Suikoden'
assert stream['url']=='https://abyss.to/embed/fixture?signature=a%2Fb&expires=9999999999'
assert stream['headers']['Referer'].endswith('/xem-phim/f194075-gensou-suikoden-tap-01.html')
assert 'cookies' not in stream
"#,
    )
    .unwrap();
    std::fs::set_permissions(&helper, std::fs::Permissions::from_mode(0o700)).unwrap();
    let store = nekostream::storage::Storage::new(fixture.data.path().to_owned());
    store
        .save_settings(&json!({"discordRpcEnabled":false,"autoPlayNext":false}))
        .unwrap();
    let args = [
        "--player-dir",
        bundle.to_str().unwrap(),
        "watch",
        ANIME,
        "--episode-id",
        EPISODE,
        "--server",
        "DU",
    ];
    let invoke = || fixture.cli(&args);
    assert_eq!(ok(invoke().await)["played"], true);
    assert_eq!(store.history()[0]["provider"], "animetvn");
    assert_eq!(store.history()[0]["episodeId"], EPISODE);
    let session = store
        .auth_session("animetvn")
        .expect("anonymous history persisted");
    let cookie = session["cookies"]
        .as_array()
        .unwrap()
        .iter()
        .find(|cookie| cookie["name"] == "animetvn_saved_films1")
        .unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(cookie["value"].as_str().unwrap()).unwrap(),
        json!(["7489|194075"])
    );
    let before = store.history();
    std::fs::write(&helper, "#!/bin/sh\nexit 1\n").unwrap();
    assert!(!invoke().await.status.success());
    assert_eq!(store.history(), before);
    assert_eq!(store.auth_session("animetvn").unwrap(), session);
}
