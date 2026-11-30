use nekostream::animehay::AnimeHayClient;
use serde_json::json;
use std::{collections::HashSet, sync::Arc};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
    sync::Mutex,
};

fn card(id: u32, title: &str) -> String {
    format!(
        r#"<div class="mc"><a class="mc__link" href="/thong-tin-phim/fixture-{id}.html"><span class="mc__name">{title}</span></a></div>"#
    )
}

async fn search_fixture(
    pages: Vec<String>,
) -> (String, Arc<Mutex<Vec<String>>>, tokio::task::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let requests = Arc::new(Mutex::new(Vec::new()));
    let log = requests.clone();
    let task = tokio::spawn(async move {
        loop {
            let Ok((mut socket, _)) = listener.accept().await else {
                break;
            };
            let pages = pages.clone();
            let log = log.clone();
            tokio::spawn(async move {
                let mut request = Vec::new();
                let mut buffer = [0; 4096];
                while !request.windows(4).any(|part| part == b"\r\n\r\n") {
                    let n = socket.read(&mut buffer).await.unwrap();
                    if n == 0 {
                        return;
                    }
                    request.extend_from_slice(&buffer[..n]);
                }
                let request = String::from_utf8(request).unwrap();
                let path = request
                    .lines()
                    .next()
                    .unwrap()
                    .split_whitespace()
                    .nth(1)
                    .unwrap();
                let index = if path.contains("trang-2.html") { 1 } else { 0 };
                log.lock().await.push(path.to_owned());
                let body = format!(
                    r#"<html>{}<span class="ah-pag__summary">{} / {}</span></html>"#,
                    pages[index],
                    index + 1,
                    pages.len()
                );
                let reply = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                socket.write_all(reply.as_bytes()).await.unwrap();
            });
        }
    });
    (base, requests, task)
}

#[tokio::test]
async fn upstream_alias_matches_survive_when_cards_only_publish_canonical_titles() {
    let (base, requests, task) = search_fixture(vec![
        card(34, "One Piece") + &card(1595, "One Piece Film: Gold"),
    ])
    .await;
    let dir = tempfile::tempdir().unwrap();
    let client = AnimeHayClient::new(
        json!({"providerDomains":{"animehay":base}}),
        None,
        dir.path().into(),
    )
    .unwrap();
    let results = client.search("đảo hải tặc").await.unwrap();
    assert_eq!(results[0]["title"], "One Piece");
    assert_eq!(results[1]["title"], "One Piece Film: Gold");
    assert_eq!(results.as_array().unwrap().len(), 2);
    assert_eq!(requests.lock().await.len(), 1);
    client.shutdown().await;
    task.abort();
}

#[tokio::test]
async fn title_ranking_precedes_alias_matches_with_stable_deduplication_and_result_limit() {
    let first = (1..=30)
        .map(|id| card(id, &format!("Canonical title {id}")))
        .collect::<String>();
    let second = (30..=59)
        .map(|id| card(id, &format!("Canonical title {id}")))
        .collect::<String>()
        + &card(60, "Alternate synonym");
    let (base, requests, task) = search_fixture(vec![first, second]).await;
    let dir = tempfile::tempdir().unwrap();
    let client = AnimeHayClient::new(
        json!({"providerDomains":{"animehay":base}}),
        None,
        dir.path().into(),
    )
    .unwrap();
    let results = client.search("alternate synonym").await.unwrap();
    let results = results.as_array().unwrap();
    assert_eq!(results.len(), 48);
    assert_eq!(results[0]["id"], "fixture-60");
    assert_eq!(results[1]["id"], "fixture-1");
    assert_eq!(results[47]["id"], "fixture-47");
    assert_eq!(
        results
            .iter()
            .map(|item| item["id"].as_str().unwrap())
            .collect::<HashSet<_>>()
            .len(),
        48
    );
    assert_eq!(requests.lock().await.len(), 2);
    client.shutdown().await;
    task.abort();
}
