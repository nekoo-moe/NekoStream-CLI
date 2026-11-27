use nekostream::transport::{ErrorKind, Transport};
use reqwest::header::HeaderMap;
use std::{
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};
use tokio_util::sync::CancellationToken;
async fn origin() -> (String, Arc<AtomicUsize>, tokio::task::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let calls = Arc::new(AtomicUsize::new(0));
    let count = calls.clone();
    let task = tokio::spawn(async move {
        while let Ok((mut stream, _)) = listener.accept().await {
            let count = count.clone();
            tokio::spawn(async move {
                let mut buf = [0; 4096];
                let size = stream.read(&mut buf).await.unwrap_or(0);
                let input = String::from_utf8_lossy(&buf[..size]);
                count.fetch_add(1, Ordering::SeqCst);
                let delay = if input.contains("/slow") {
                    Duration::from_secs(2)
                } else {
                    Duration::from_millis(40)
                };
                tokio::time::sleep(delay).await;
                let (status, body) = if input.contains("/blocked") {
                    ("403 Forbidden", "blocked")
                } else if input.contains("/challenge") {
                    ("200 OK", "<html>_cf_chl_opt</html>")
                } else {
                    ("200 OK", "fixture document")
                };
                let response = format!(
                    "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(response.as_bytes()).await;
            });
        }
    });
    (url, calls, task)
}
#[tokio::test]
async fn concurrent_same_document_is_fetched_once_and_cache_expires() {
    let (url, calls, server) = origin().await;
    let client =
        Transport::with_spacing(CancellationToken::new(), Duration::from_millis(1)).unwrap();
    let a = client.get(
        &url,
        HeaderMap::new(),
        Duration::from_millis(100),
        Duration::from_secs(1),
        0,
    );
    let b = client.get(
        &url,
        HeaderMap::new(),
        Duration::from_millis(100),
        Duration::from_secs(1),
        0,
    );
    let (a, b) = tokio::join!(a, b);
    assert_eq!(a.unwrap().body, "fixture document");
    assert_eq!(b.unwrap().body, "fixture document");
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    tokio::time::sleep(Duration::from_millis(110)).await;
    client
        .get(
            &url,
            HeaderMap::new(),
            Duration::from_millis(100),
            Duration::from_secs(1),
            0,
        )
        .await
        .unwrap();
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    server.abort();
}
#[tokio::test]
async fn scheduler_reserves_distinct_slots_for_concurrent_callers() {
    let (url, _, server) = origin().await;
    let client = Transport::new(CancellationToken::new()).unwrap();
    let start = tokio::time::Instant::now();
    let (a, b, c) = tokio::join!(
        client.wait_host(&url),
        client.wait_host(&url),
        client.wait_host(&url)
    );
    a.unwrap();
    b.unwrap();
    c.unwrap();
    assert!(start.elapsed() >= Duration::from_millis(690));
    server.abort();
}
#[tokio::test]
async fn deadlines_cover_body_and_cancellation_interrupts_inflight_work() {
    let (url, _, server) = origin().await;
    let token = CancellationToken::new();
    let client = Transport::with_spacing(token.clone(), Duration::ZERO).unwrap();
    let error = client
        .get(
            &format!("{url}/slow"),
            HeaderMap::new(),
            Duration::ZERO,
            Duration::from_millis(30),
            0,
        )
        .await
        .unwrap_err();
    assert_eq!(error.kind, ErrorKind::Timeout);
    let cancel = async {
        tokio::time::sleep(Duration::from_millis(20)).await;
        token.cancel();
    };
    let slow = format!("{url}/slow");
    let work = client.get(
        &slow,
        HeaderMap::new(),
        Duration::ZERO,
        Duration::from_secs(10),
        0,
    );
    let (_, result) = tokio::join!(cancel, work);
    assert_eq!(result.unwrap_err().kind, ErrorKind::Cancelled);
    server.abort();
}
#[tokio::test]
async fn challenge_and_block_responses_never_enter_document_cache() {
    let (url, calls, server) = origin().await;
    let client = Transport::with_spacing(CancellationToken::new(), Duration::ZERO).unwrap();
    for path in ["blocked", "challenge"] {
        for _ in 0..2 {
            let error = client
                .get(
                    &format!("{url}/{path}"),
                    HeaderMap::new(),
                    Duration::from_secs(10),
                    Duration::from_secs(1),
                    0,
                )
                .await
                .unwrap_err();
            assert_eq!(error.kind, ErrorKind::Blocked);
        }
    }
    assert_eq!(calls.load(Ordering::SeqCst), 4);
    server.abort();
}
#[tokio::test]
async fn browser_reuses_process_and_closes_targets() {
    if std::env::var_os("NEKOSTREAM_TEST_BROWSER").is_none() {
        return;
    }
    let (url, _, server) = origin().await;
    let temp = tempfile::tempdir().unwrap();
    let browser =
        nekostream::browser::BrowserPool::new(temp.path().into(), CancellationToken::new());
    for _ in 0..3 {
        let doc = browser
            .fetch(&url, None, Duration::from_secs(10))
            .await
            .unwrap();
        assert!(doc.body.contains("fixture document"));
    }
    assert_eq!(browser.launch_count(), 1);
    browser.shutdown().await;
    server.abort();
}
#[tokio::test]
async fn iframe_handoff_and_media_proxy_contract() {
    let temp = tempfile::tempdir().unwrap();
    let client = nekostream::avs::AvsClient::new(
        serde_json::json!({"providerDomains":{"animevietsub":"https://animevietsub.news"}}),
        Some(serde_json::json!({"localStorageState":{"token":"synthetic"}})),
        temp.path().into(),
    )
    .unwrap();
    for (server, url) in [
        (
            serde_json::json!({"name":"HDX","embedUrl":"https://abyss.to/abc","type":"iframe","quality":"FHD"}),
            "https://abyss.to/abc",
        ),
        (
            serde_json::json!({"name":"DU","embedUrl":"https://stream.googleapiscdn.com/player/abc","type":"iframe","quality":"FHD"}),
            "https://stream.googleapiscdn.com/player/abc",
        ),
    ] {
        let stream = client.resolve(&server).await.unwrap();
        assert_eq!(stream["type"], "iframe");
        assert_eq!(stream["url"], url);
        assert_eq!(stream["headers"]["Origin"], "https://animevietsub.news");
        assert_eq!(stream["localStorageState"]["token"], "synthetic");
    }
    let stream = client
        .resolve(
            &serde_json::json!({"embedUrl":"https://storage.googleapis.com/playlist/master.m3u8"}),
        )
        .await
        .unwrap();
    assert_eq!(stream["type"], "hls");
    assert!(
        stream["url"]
            .as_str()
            .unwrap()
            .starts_with("nekostream-media://proxy?")
    );
    client.shutdown().await;
}
#[tokio::test]
async fn live_animevietsub_smoke() {
    if std::env::var_os("NEKOSTREAM_TEST_LIVE").is_none() {
        return;
    }
    let temp = tempfile::tempdir().unwrap();
    let base = std::env::var("NEKOSTREAM_TEST_LIVE_BASE")
        .unwrap_or_else(|_| "https://animevietsub.zone".into());
    let settings = if std::env::var_os("NEKOSTREAM_TEST_DEFAULT_DOMAIN").is_some() {
        serde_json::json!({})
    } else {
        serde_json::json!({"providerDomains":{"animevietsub":base}})
    };
    let client = nekostream::avs::AvsClient::new(settings, None, temp.path().into()).unwrap();
    let start = std::time::Instant::now();
    let home = client.home("trending").await;
    println!("live_base={}", client.base_url().await);
    println!(
        "live_home elapsed_ms={} result={}",
        start.elapsed().as_millis(),
        home.as_ref()
            .map(|v| format!("cards={}", v.as_array().map(Vec::len).unwrap_or(0)))
            .unwrap_or_else(|e| e.clone())
    );
    assert!(
        home.as_ref()
            .is_ok_and(|cards| cards.as_array().is_some_and(|cards| !cards.is_empty())),
        "live homepage must contain parsed cards"
    );
    if let Ok(cards) = home
        && let Some(first) = cards
            .as_array()
            .and_then(|v| v.first())
            .and_then(|v| v["id"].as_str())
    {
        let episodes = client.episodes(first).await;
        println!(
            "live_episodes={}",
            episodes
                .as_ref()
                .map(|v| format!("count={}", v.as_array().map(Vec::len).unwrap_or(0)))
                .unwrap_or_else(|e| e.clone())
        );
    }
    let start = std::time::Instant::now();
    let search = client.search("one piece").await;
    println!(
        "live_search elapsed_ms={} result={}",
        start.elapsed().as_millis(),
        search
            .as_ref()
            .map(|v| format!("cards={}", v.as_array().map(Vec::len).unwrap_or(0)))
            .unwrap_or_else(|e| e.clone())
    );
    assert!(
        search
            .as_ref()
            .is_ok_and(|cards| cards.as_array().is_some_and(|cards| !cards.is_empty())),
        "live search must contain parsed cards"
    );
    if let Ok(cards) = &search
        && let Some(id) = cards
            .as_array()
            .and_then(|v| v.first())
            .and_then(|v| v["id"].as_str())
    {
        let start = std::time::Instant::now();
        let (detail, episodes) = tokio::join!(client.detail(id), client.episodes(id));
        println!(
            "live_detail_episodes elapsed_ms={} detail={} episodes={}",
            start.elapsed().as_millis(),
            detail.as_ref().map(|v| !v.is_null()).unwrap_or(false),
            episodes
                .as_ref()
                .map(|v| v.as_array().map(Vec::len).unwrap_or(0))
                .unwrap_or(0)
        );
        if let Ok(episodes) = episodes
            && let Some(ep) = episodes.as_array().and_then(|v| v.first())
            && let Some(reference) = ep["href"].as_str().or_else(|| ep["id"].as_str())
        {
            let servers = client.servers(reference).await;
            println!(
                "live_servers={}",
                servers
                    .as_ref()
                    .map(|v| v.as_array().map(Vec::len).unwrap_or(0))
                    .unwrap_or(0)
            );
            if let Ok(servers) = servers
                && let Some(servers) = servers.as_array()
            {
                for server in servers.iter().take(2) {
                    let stream = client.resolve(server).await;
                    println!(
                        "live_resolve server={} result={}",
                        server["name"].as_str().unwrap_or(""),
                        stream
                            .as_ref()
                            .map(|v| v["type"].as_str().unwrap_or("unknown").to_owned())
                            .unwrap_or_else(|e| e.clone())
                    );
                }
            }
        }
    }
    let home_retry = client.home("trending").await;
    println!(
        "live_home_retry={}",
        home_retry
            .as_ref()
            .map(|v| format!("cards={}", v.as_array().map(Vec::len).unwrap_or(0)))
            .unwrap_or_else(|e| e.clone())
    );
    client.shutdown().await;
}
/// Explicit opt-in benchmark: real Chromium, synthetic localhost page, original
/// per-request Playwright lifecycle versus reused Rust CDP process. This does not
/// measure provider network latency or decoder throughput.
#[tokio::test]
async fn browser_reference_benchmark() {
    if std::env::var_os("NEKOSTREAM_BENCH_BROWSER").is_none() {
        return;
    }
    // The old TypeScript provider implementation now lives only on the
    // `npm-version` branch. Keep this historical comparison opt-in without
    // making it a dependency of the Rust-only main branch.
    if !std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../scrapers/providers/animevietsub.ts")
        .exists()
    {
        eprintln!("Skipping legacy TypeScript browser benchmark: source is on npm-version.");
        return;
    }
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/", listener.local_addr().unwrap());
    let body="<html><head><title>AVS fixture</title><link rel='icon' href='data:,'></head><body><article class='TPost'><a href='/phim/fixture/'><h2>Fixture Anime</h2></a></article>".to_owned()+&"<p>Static deterministic page.</p>".repeat(100)+"</body></html>";
    let calls = Arc::new(AtomicUsize::new(0));
    let ancillary = Arc::new(AtomicUsize::new(0));
    let other = ancillary.clone();
    let count = calls.clone();
    let server = tokio::spawn(async move {
        while let Ok((mut stream, _)) = listener.accept().await {
            let body = body.clone();
            let count = count.clone();
            let other = other.clone();
            tokio::spawn(async move {
                let mut buf = [0; 4096];
                let size = stream.read(&mut buf).await.unwrap_or(0);
                if String::from_utf8_lossy(&buf[..size]).starts_with("GET / HTTP/") {
                    count.fetch_add(1, Ordering::SeqCst);
                } else {
                    other.fetch_add(1, Ordering::SeqCst);
                }
                let response = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(response.as_bytes()).await;
            });
        }
    });
    let temp = tempfile::tempdir().unwrap();
    let script = r#"const{chromium}=require('playwright');const executable=process.env.NEKOSTREAM_CHROMIUM||chromium.executablePath();const launch=chromium.launch.bind(chromium);chromium.launch=opts=>launch({...opts,executablePath:executable});require('node:os').homedir=()=>process.env.NEKOSTREAM_BENCH_HOME;const{createHash}=require('node:crypto');const{AnimeVietsubProvider}=require('./scrapers/providers/animevietsub.ts');(async()=>{const p=new AnimeVietsubProvider();const timings=[],hashes=[];for(let i=0;i<Number(process.env.NEKOSTREAM_BENCH_SAMPLES||31);i++){const start=performance.now();const html=await p.fetchHtmlWithPlaywright(process.env.NEKOSTREAM_BENCH_URL,20000);timings.push(performance.now()-start);hashes.push(createHash('sha256').update(html).digest('hex'))}console.log(JSON.stringify({implementation:'typescript_playwright',timings_ms:timings,html_sha256:hashes,launches:timings.length}))})().catch(e=>{console.error(e.message);process.exitCode=1})"#;
    let original = tokio::process::Command::new("node")
        .args(["--import", "tsx", "-e", script])
        .current_dir(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
        .env("NEKOSTREAM_BENCH_URL", &url)
        .env("NEKOSTREAM_BENCH_HOME", temp.path())
        .output()
        .await
        .unwrap();
    assert!(
        original.status.success(),
        "{}",
        String::from_utf8_lossy(&original.stderr)
    );
    println!("{}", String::from_utf8_lossy(&original.stdout));
    let baseline_requests = calls.swap(0, Ordering::SeqCst);
    let baseline_ancillary = ancillary.swap(0, Ordering::SeqCst);
    let baseline: serde_json::Value = serde_json::from_slice(&original.stdout).unwrap();
    let browser =
        nekostream::browser::BrowserPool::new(temp.path().into(), CancellationToken::new());
    let mut times = Vec::new();
    let samples = std::env::var("NEKOSTREAM_BENCH_SAMPLES")
        .ok()
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or(31)
        .clamp(2, 100);
    for _ in 0..samples {
        let start = std::time::Instant::now();
        let doc = browser
            .fetch(&url, None, Duration::from_secs(20))
            .await
            .unwrap();
        assert!(doc.body.contains("Fixture Anime"));
        times.push(start.elapsed().as_secs_f64() * 1000.0);
        use sha2::Digest;
        let digest = hex::encode(sha2::Sha256::digest(doc.body.as_bytes()));
        assert_eq!(baseline["html_sha256"][times.len() - 1], digest);
    }
    println!(
        "{}",
        serde_json::json!({"implementation":"rust_cdp","timings_ms":times,"launches":browser.launch_count(),"document_requests":calls.load(Ordering::SeqCst),"baseline_document_requests":baseline_requests,"ancillary_requests":ancillary.load(Ordering::SeqCst),"baseline_ancillary_requests":baseline_ancillary})
    );
    assert_eq!(browser.launch_count(), 1);
    assert_eq!(baseline_requests, samples);
    assert_eq!(calls.load(Ordering::SeqCst), samples);
    assert_eq!(baseline_ancillary, ancillary.load(Ordering::SeqCst));
    browser.shutdown().await;
    server.abort();
}

#[tokio::test]
async fn account_pagination_keeps_order_deduplicates_and_reports_actual_page() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let server = tokio::spawn(async move {
        while let Ok((mut stream, _)) = listener.accept().await {
            tokio::spawn(async move {
                let mut buffer = [0; 4096];
                let size = stream.read(&mut buffer).await.unwrap_or(0);
                let request = String::from_utf8_lossy(&buffer[..size]);
                let page = if request.contains("trang-2") {
                    2
                } else if request.contains("trang-3") {
                    3
                } else {
                    1
                };
                let cards = match page {
                    1 => {
                        "<article class='TPost'><a href='/phim/first/'><h2>First</h2></a></article>"
                    }
                    2 => {
                        "<article class='TPost'><a href='/phim/first/'><h2>Duplicate</h2></a></article><article class='TPost'><a href='/phim/second/'><h2>Second</h2></a></article>"
                    }
                    _ => "",
                };
                let body = format!(
                    "{cards}<span class=\"current\">{page}</span><a href='/tu-phim/trang-3.html'>3</a>"
                );
                let response = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(response.as_bytes()).await;
            });
        }
    });
    let temp = tempfile::tempdir().unwrap();
    let client = nekostream::avs::AvsClient::new(
        serde_json::json!({"providerDomains":{"animevietsub":base}}),
        Some(serde_json::json!({"cookies":[]})),
        temp.path().into(),
    )
    .unwrap();
    let result = client.list_all("favorites").await.unwrap();
    assert_eq!(result["items"].as_array().unwrap().len(), 2);
    assert_eq!(result["items"][0]["animeId"], "first");
    assert_eq!(result["items"][1]["animeId"], "second");
    assert_eq!(result["currentPage"], 2);
    assert_eq!(result["totalPages"].as_f64(), Some(3.0));
    assert_eq!(result["limitReached"], false);
    client.shutdown().await;
    server.abort();
}
#[tokio::test]
async fn avs_local_origin_preserves_ajax_cookie_parser_and_iframe_contract() {
    use serde_json::json;
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let requests = Arc::new(tokio::sync::Mutex::new(Vec::<String>::new()));
    let saved = requests.clone();
    let server = tokio::spawn(async move {
        while let Ok((mut stream, _)) = listener.accept().await {
            let saved = saved.clone();
            tokio::spawn(async move {
                let mut request = Vec::new();
                let mut chunk = [0; 4096];
                loop {
                    let size = stream.read(&mut chunk).await.unwrap_or(0);
                    if size == 0 {
                        break;
                    }
                    request.extend_from_slice(&chunk[..size]);
                    let text = String::from_utf8_lossy(&request);
                    if let Some((head, body)) = text.split_once("\r\n\r\n") {
                        let length = head
                            .lines()
                            .find_map(|line| {
                                line.to_lowercase()
                                    .strip_prefix("content-length: ")
                                    .and_then(|n| n.parse::<usize>().ok())
                            })
                            .unwrap_or(0);
                        if body.len() >= length {
                            break;
                        }
                    }
                }
                let request = String::from_utf8_lossy(&request).to_string();
                let path = request.split_whitespace().nth(1).unwrap_or("/");
                let body = if path == "/ajax/player" {
                    if request.contains("backup=1") {
                        json!({"success":true,"html":"<a data-href='fixture-hash' data-play='iframe'>HDX</a><a data-href='du-hash' data-play='iframe'>DU</a>"}).to_string()
                    } else {
                        json!({"link":"https://abyss.to/fixture"}).to_string()
                    }
                } else if path.contains("xem-phim") {
                    include_str!("fixtures/episodes.html").into()
                } else if path.starts_with("/phim/") {
                    include_str!("fixtures/detail.html").into()
                } else {
                    include_str!("fixtures/home-latest.html").into()
                };
                saved.lock().await.push(request);
                let response = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(response.as_bytes()).await;
            });
        }
    });
    let temp = tempfile::tempdir().unwrap();
    let client=nekostream::avs::AvsClient::new(json!({"providerDomains":{"animevietsub":base}}),Some(json!({"cookies":[{"name":"session","value":"fixture","domain":"127.0.0.1","path":"/","secure":false,"httpOnly":true}]})),temp.path().into()).unwrap();
    let home = client.home("latest").await.unwrap();
    assert!(!home.as_array().unwrap().is_empty());
    let (a, b) = tokio::join!(client.detail("fixture"), client.detail("fixture"));
    assert_eq!(a.unwrap(), b.unwrap());
    let episodes = client.episodes("fixture").await.unwrap();
    assert!(!episodes.as_array().unwrap().is_empty());
    let servers = client.servers("123").await.unwrap();
    assert_eq!(servers.as_array().unwrap().len(), 2);
    let stream = client.resolve(&servers[0]).await.unwrap();
    assert_eq!(stream["type"], "iframe");
    assert_eq!(stream["url"], "https://abyss.to/fixture");
    let requests = requests.lock().await;
    assert_eq!(
        requests
            .iter()
            .filter(|r| r.starts_with("GET /phim/fixture/ HTTP"))
            .count(),
        1
    );
    assert!(
        requests
            .iter()
            .all(|r| r.to_lowercase().contains("cookie: session=fixture"))
    );
    assert!(
        requests
            .iter()
            .filter(|r| r.starts_with("POST /ajax/player"))
            .all(|r| r
                .to_lowercase()
                .contains("x-requested-with: xmlhttprequest"))
    );
    drop(requests);
    client.shutdown().await;
    server.abort();
}
