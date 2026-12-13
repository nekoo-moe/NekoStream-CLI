//! Opt-in public-source checks: no account, credentials, or saved player URLs.
use nekostream::animetvn::AnimeTvnClient;
use serde_json::json;

#[tokio::test]
#[ignore = "live AnimeTVN network: verifies multiword search, catalog, metadata and full episode navigation"]
async fn public_catalog_search_and_episode_navigation() {
    let data = tempfile::tempdir().unwrap();
    let origin = std::env::var("NEKOSTREAM_ANIMETVN_TEST_BASE_URL")
        .unwrap_or_else(|_| "https://animetvn.gay".into());
    let client = AnimeTvnClient::new(
        json!({"providerDomains":{"animetvn":origin}}),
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
        // A form-encoded '+' in this URL's path silently returns zero matches.
        let matches = client.search("Gensou Suikoden").await?;
        let anime = matches
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["id"] == "f7489-gensou-suikoden")
            .expect("multiword search must find the known public anime");
        let id = anime["id"].as_str().unwrap();
        let detail = client.detail(id).await?;
        assert_eq!(detail["source"], "animetvn");
        assert!(!detail["description"].as_str().unwrap().is_empty());
        assert!(!detail["genres"].as_array().unwrap().is_empty());
        let episodes = client.episodes(id).await?;
        let episodes = episodes.as_array().unwrap();
        assert!(
            episodes.len() > 5,
            "detail's latest-five preview is not the episode list"
        );
        assert!(episodes.iter().any(|row| row["number"] == 1.0));
        assert!(episodes.iter().any(|row| row["label"] == "Trailer"));
        let episode = episodes.iter().find(|row| row["number"] == 1.0).unwrap();
        let servers = client.servers(episode["id"].as_str().unwrap()).await?;
        let servers = servers.as_array().unwrap();
        assert!(!servers.is_empty());
        let mut resolved = false;
        for server in servers {
            if let Ok(stream) = client.resolve(server).await {
                assert_eq!(stream["provider"], "animetvn");
                assert_eq!(stream["type"], "iframe");
                assert!(url::Url::parse(stream["url"].as_str().unwrap()).is_ok());
                resolved = true;
                break;
            }
        }
        assert!(resolved, "at least one advertised server must resolve");
        assert!(!client.genres().await?.as_array().unwrap().is_empty());
        // The redesigned weekly schedule explicitly advertises no daily rows
        // while it is being updated. Keep any days it publishes later.
        let schedule = client.schedule().await?;
        let days = schedule.as_array().unwrap();
        assert!(days.len() <= 7);
        for day in days {
            assert!(!day["day"].as_str().unwrap().is_empty());
            assert!(day["animes"].is_array());
        }
        Ok::<(), String>(())
    }
    .await;
    client.shutdown().await;
    operation.unwrap();
}
