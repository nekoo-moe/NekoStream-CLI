//! Opt-in public checks and account checks against an existing encrypted session.
//! Never stores credentials or signed player URLs in test output or fixtures.
use nekostream::{provider::ProviderClient, storage::Storage};
use serde_json::json;
use std::path::PathBuf;

#[tokio::test]
#[ignore = "live AnimeHay network: public catalog, detail, episodes, server map and schedule"]
async fn public_catalog_search_detail_episode_servers_and_schedule() {
    let data = tempfile::tempdir().unwrap();
    let origin = std::env::var("NEKOSTREAM_ANIMEHAY_TEST_BASE_URL")
        .unwrap_or_else(|_| "https://animehay17.site".into());
    let client = ProviderClient::new(
        "animehay",
        json!({"providerDomains":{"animehay":origin}}),
        None,
        data.path().to_owned(),
    )
    .unwrap();
    let operation = async {
        let first = client.catalog_listing("latest", 1).await?;
        assert!(!first["items"].as_array().unwrap().is_empty());
        if first["pagination"]["hasNextPage"] == true {
            let second = client.catalog_listing("latest", 2).await?;
            assert_eq!(second["pagination"]["currentPage"], 2);
            assert_ne!(first["items"][0]["id"], second["items"][0]["id"]);
        }
        let matches = client.search("đảo hải tặc").await?;
        let anime = matches
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["providerId"] == 34)
            .expect("provider alias search still finds One Piece");
        assert!(!anime["episodeLabel"].as_str().unwrap().is_empty());
        let latest = anime["latestEpisodeUrl"].as_str().unwrap();
        assert!(latest.contains("/xem-phim/"));
        let detail = client.detail(anime["id"].as_str().unwrap()).await?;
        assert_eq!(detail["source"], "animehay");
        assert_eq!(detail["providerId"], 34);
        assert!(!detail["description"].as_str().unwrap().is_empty());
        assert!(!detail["genres"].as_array().unwrap().is_empty());
        assert!(detail["ratingCount"].as_u64().unwrap() > 0);
        assert!(detail["commentCount"].as_u64().unwrap() > 0);
        let episodes = client.episodes(anime["id"].as_str().unwrap()).await?;
        let episodes = episodes.as_array().unwrap();
        assert!(episodes.iter().any(|row| row["number"] == 1.0));
        assert!(episodes.iter().any(|row| row["number"].is_null()));
        let watch = episodes[0]["href"].as_str().unwrap();
        let servers = client.servers(watch).await?;
        let servers = servers.as_array().unwrap();
        assert!(!servers.is_empty());
        for server in servers {
            let stream = client.resolve(server).await?;
            // Never emit or persist signed embed URLs in the test report.
            assert!(stream["url"].as_str().unwrap().starts_with("https://"));
            assert_eq!(stream["type"], "iframe");
            assert!(stream["headers"]["Referer"] == watch);
        }
        let genres = client.genres().await?;
        let genre = genres
            .as_array()
            .unwrap()
            .iter()
            .find(|genre| genre["slug"] == "2")
            .expect("Hành động is available");
        let slug = genre["slug"].as_str().unwrap();
        let first = client.genre(slug, 1).await?;
        let second = client.genre(slug, 2).await?;
        assert!(!first.as_array().unwrap().is_empty());
        assert!(!second.as_array().unwrap().is_empty());
        assert_ne!(first[0]["id"], second[0]["id"]);
        let schedule = client.schedule().await?;
        let days = schedule.as_array().unwrap();
        assert_eq!(days.len(), 7);
        assert!(
            days.iter()
                .any(|day| !day["animes"].as_array().unwrap().is_empty())
        );
        for anime in days
            .iter()
            .flat_map(|day| day["animes"].as_array().unwrap())
        {
            assert!(!anime["title"].as_str().unwrap().is_empty());
            assert!(!anime["time"].as_str().unwrap().contains("schedule"));
        }
        Ok::<(), String>(())
    }
    .await;
    client.shutdown().await;
    operation.unwrap();
}

fn live_client() -> ProviderClient {
    let path = PathBuf::from(
        std::env::var("NEKOSTREAM_ANIMEHAY_TEST_DATA_DIR")
            .expect("set NEKOSTREAM_ANIMEHAY_TEST_DATA_DIR to an isolated CLI login directory"),
    );
    let session = Storage::new(path.clone())
        .auth_session("animehay")
        .expect("log in to AnimeHay in the isolated directory first");
    let origin = std::env::var("NEKOSTREAM_ANIMEHAY_TEST_BASE_URL")
        .unwrap_or_else(|_| "https://animehay17.site".into());
    ProviderClient::new(
        "animehay",
        json!({"providerDomains":{"animehay":origin}}),
        Some(session),
        path,
    )
    .unwrap()
}

#[tokio::test]
#[ignore = "requires an isolated live AnimeHay login; reads existing account lists"]
async fn live_account_lists_and_expired_session() {
    let client = live_client();
    assert_eq!(client.auth_status().await["authenticated"], true);
    for kind in [
        "following",
        "favorites",
        "history",
        "watching",
        "continue-watching",
        "notifications",
    ] {
        let first = client.list(kind, 1).await.expect(kind);
        let all = client.list_all(kind).await.expect(kind);
        assert_eq!(first["authenticated"], true, "{kind}");
        let key = if kind == "notifications" {
            "notifications"
        } else {
            "items"
        };
        let rows = first[key].as_array().expect(kind);
        let all_rows = all[key].as_array().expect(kind);
        assert!(all_rows.len() >= rows.len(), "{kind}");
        if first["hasNextPage"] == false {
            assert_eq!(rows, all_rows, "{kind}");
            assert!(
                client.list(kind, 2).await.expect(kind)[key]
                    .as_array()
                    .expect(kind)
                    .is_empty(),
                "{kind} repeated an exhausted page"
            );
        }
    }
    let path = PathBuf::from(std::env::var("NEKOSTREAM_ANIMEHAY_TEST_DATA_DIR").unwrap());
    let mut session = Storage::new(path).auth_session("animehay").unwrap();
    for cookie in session["cookies"].as_array_mut().unwrap() {
        cookie["expirationDate"] = json!(1);
    }
    client.set_session(Some(session)).await;
    assert_eq!(client.auth_status().await["authenticated"], false);
    assert!(
        client
            .list("history", 1)
            .await
            .unwrap_err()
            .starts_with("auth_required:")
    );
    client.set_session(None).await;
    assert_eq!(client.auth_status().await["authenticated"], false);
    client.shutdown().await;
}

#[tokio::test]
#[ignore = "updates only the timestamp of an existing live account history episode"]
async fn live_existing_watch_history_roundtrip() {
    let client = live_client();
    let history = client.list("history", 1).await.unwrap();
    let entry = history["items"]
        .as_array()
        .and_then(|items| items.first())
        .expect("sample account must already have a history entry");
    let id = entry["animeId"].as_str().unwrap();
    let episodes = client.episodes(id).await.unwrap();
    let episode = episodes
        .as_array()
        .and_then(|items| items.iter().find(|item| item["id"] == entry["episodeId"]))
        .expect("existing history episode still exists");
    client.record_watch(id, episode).await.unwrap();
    let updated = client.list("history", 1).await.unwrap();
    let row = updated["items"]
        .as_array()
        .and_then(|items| items.iter().find(|item| item["animeId"] == id))
        .expect("recorded history entry is visible in the provider account");
    assert_eq!(row["episodeId"], entry["episodeId"]);
    assert_eq!(row["episodeLabel"], entry["episodeLabel"]);
    assert!(row["viewedTime"].as_u64().unwrap() >= entry["viewedTime"].as_u64().unwrap());
    client.shutdown().await;
}

#[tokio::test]
#[ignore = "requires a live login; logs out only a temporary copy of the saved session"]
async fn live_cli_logout_removes_persisted_session() {
    let source = PathBuf::from(std::env::var("NEKOSTREAM_ANIMEHAY_TEST_DATA_DIR").unwrap());
    let session = Storage::new(source).auth_session("animehay").unwrap();
    let temp = tempfile::tempdir().unwrap();
    let store = Storage::new(temp.path().to_owned());
    store.save_auth_session("animehay", session).unwrap();
    let origin = std::env::var("NEKOSTREAM_ANIMEHAY_TEST_BASE_URL")
        .unwrap_or_else(|_| "https://animehay17.site".into());
    let invoke = |args: &[&str]| {
        std::process::Command::new(env!("CARGO_BIN_EXE_nekostream"))
            .arg("--data-dir")
            .arg(temp.path())
            .args(["--provider", "animehay", "--base-url", &origin, "--json"])
            .args(args)
            .output()
            .unwrap()
    };
    let status = invoke(&["auth", "status"]);
    assert!(status.status.success());
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&status.stdout).unwrap()["data"]["authenticated"],
        true
    );
    let logout = invoke(&["auth", "logout"]);
    assert!(logout.status.success());
    assert!(store.auth_session("animehay").is_none());
    let status = invoke(&["auth", "status"]);
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&status.stdout).unwrap()["data"]["authenticated"],
        false
    );
    let denied = invoke(&["account", "following"]);
    assert_eq!(denied.status.code(), Some(3));
    assert!(denied.stdout.is_empty());
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&denied.stderr).unwrap()["error"]["code"],
        "auth_required"
    );
}
