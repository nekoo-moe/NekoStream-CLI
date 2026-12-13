#[path = "../src/animetvn_parsers.rs"]
mod parsers;
use serde_json::json;
const BASE: &str = "https://animetvn.gay";
#[test]
fn modern_catalog_reads_poster_cards_without_losing_single_episode_counts() {
    let cards = parsers::cards(
        include_str!("fixtures/animetvn/public-modern-catalog.html"),
        BASE,
    );
    assert_eq!(cards.len(), 2);
    assert_eq!(cards[0]["id"], "f7489-gensou-suikoden");
    assert_eq!(cards[0]["title"], "Gensou Suikoden");
    assert_eq!(cards[0]["currentEpisode"], 9.0);
    assert!(cards[0]["totalEpisodes"].is_null());
    assert_eq!(cards[0]["year"], 2026);
    assert_eq!(cards[0]["season"], 4);
    assert_eq!(cards[1]["status"], "Completed");
    assert_eq!(cards[1]["totalEpisodes"], 37);
}
#[test]
fn modern_pagination_uses_the_advertised_current_and_last_pages() {
    let info = parsers::pagination(
        include_str!("fixtures/animetvn/public-modern-catalog.html"),
        1,
        2,
    );
    assert_eq!(info["currentPage"], 2);
    assert_eq!(info["totalPages"], 170);
    assert_eq!(info["hasNextPage"], true);
    assert_eq!(info["nextPage"], 3);
}
#[test]
fn modern_ranking_reads_compact_vietnamese_view_totals() {
    let cards = parsers::cards(
        include_str!("fixtures/animetvn/public-modern-ranking.html"),
        BASE,
    );
    assert_eq!(cards.len(), 1);
    assert_eq!(cards[0]["title"], "One Piece");
    assert_eq!(cards[0]["rank"], 1);
    assert_eq!(cards[0]["viewCount"], 270800);
    assert_eq!(cards[0]["currentEpisode"], 1180.0);
    assert_eq!(cards[0]["year"], 1999);
}
#[test]
fn modern_detail_reads_definition_metadata_and_limits_genres_to_the_anime() {
    let detail = parsers::detail(
        include_str!("fixtures/animetvn/public-modern-detail.html"),
        "f7489-gensou-suikoden",
        BASE,
    )
    .unwrap();
    assert_eq!(detail["title"], "Gensou Suikoden");
    assert_eq!(
        detail["titleAlt"],
        "Suikoden: The Anime | Thủy Hử 108 vị anh hùng"
    );
    assert_eq!(detail["currentEpisode"], 9.0);
    assert_eq!(detail["totalEpisodes"], 24);
    assert_eq!(detail["rating"], 10.0);
    assert_eq!(detail["ratingCount"], 4);
    assert_eq!(detail["viewCount"], 1151);
    assert_eq!(detail["followerCount"], 18);
    assert_eq!(detail["season"], 4);
    assert_eq!(detail["year"], 2026);
    assert_eq!(detail["type"], "TV Series");
    assert_eq!(detail["duration"], "24 phút");
    assert_eq!(detail["genres"], json!(["Hành Động", "Phiêu Lưu"]));
    assert_eq!(detail["studios"][0]["name"], "Konami animation");
    assert!(detail["descriptionHtml"].as_str().unwrap().contains("<br>"));
    assert_eq!(detail["thumbnail"], "https://cdn.example/suikoden.jpg");
    assert_eq!(detail["cover"], "https://cdn.example/cover.jpg");
    assert_eq!(detail["status"], "Ongoing");
    assert_eq!(
        detail["watchUrl"],
        "https://animetvn.gay/xem-phim/f194075-gensou-suikoden-tap-01.html"
    );
}
#[test]
fn modern_episode_lists_keep_tab_groups_specials_and_front_controller_paths() {
    let episodes = parsers::episodes(
        include_str!("fixtures/animetvn/public-modern-detail.html"),
        "f7489-gensou-suikoden",
        BASE,
    );
    assert_eq!(episodes.len(), 3);
    assert_eq!(episodes[0]["number"], 1.0);
    assert_eq!(episodes[0]["group"], "Vietsub");
    assert_eq!(episodes[1]["number"], 8.5);
    assert_eq!(episodes[2]["label"], "Trailer");
    assert_eq!(episodes[2]["group"], "Trailer");
    assert!(episodes[2]["number"].is_null());
}
#[test]
fn modern_watch_episode_groups_exclude_the_tab_count_and_action_buttons() {
    let episodes = parsers::episodes(
        include_str!("fixtures/animetvn/public-modern-watch-episodes.html"),
        "f7489-gensou-suikoden",
        BASE,
    );
    assert_eq!(episodes.len(), 2);
    assert_eq!(episodes[0]["group"], "Vietsub");
    assert_eq!(episodes[1]["group"], "Trailer");
}
#[test]
fn modern_series_parts_and_music_keep_published_metadata() {
    let html = include_str!("fixtures/animetvn/public-modern-detail.html").replace(
        "</main>",
        &format!(
            "{}</main>",
            include_str!("fixtures/animetvn/public-modern-extras.html")
        ),
    );
    let detail = parsers::detail(&html, "f7489-gensou-suikoden", BASE).unwrap();
    assert_eq!(detail["animeGroups"].as_array().unwrap().len(), 2);
    assert_eq!(detail["animeGroups"][0]["current"], true);
    assert_eq!(detail["animeGroups"][0]["title"], "TV Series");
    assert_eq!(detail["animeGroups"][1]["title"], "Movie 1");
    assert_eq!(
        detail["providerMetadata"]["music"],
        json!([
            "\"Kanashimi sae Otonabite\" by amazarashi",
            "\"closed eye sun\" by Koji Nakamura"
        ])
    );
    assert!(
        detail["related"].as_array().unwrap().is_empty(),
        "series-part labels must not become unrelated catalog titles"
    );
}
#[test]
fn modern_empty_weekly_schedule_does_not_invent_days_from_the_season_tab() {
    assert!(
        parsers::schedule(
            include_str!("fixtures/animetvn/public-modern-schedule.html"),
            BASE
        )
        .is_empty()
    );
}
#[test]
fn real_catalog_preserves_cards_counts_alt_titles_and_actual_pagination() {
    let html = include_str!("fixtures/animetvn/catalog.html");
    let cards = parsers::cards(html, BASE);
    assert_eq!(cards.len(), 3);
    let item = &cards[0];
    assert_eq!(item["id"], "f7489-gensou-suikoden");
    assert_eq!(item["title"], "Gensou Suikoden");
    assert_eq!(item["providerId"], 7489);
    assert_eq!(item["currentEpisode"], 8.0);
    assert_eq!(item["totalEpisodes"], 24);
    assert_eq!(item["year"], 2026);
    assert_eq!(item["season"], 4);
    assert!(
        item["titleAlt"]
            .as_str()
            .unwrap()
            .contains("Suikoden: The Anime")
    );
    assert!(item["description"].as_str().unwrap().contains("Riliu"));
    assert_eq!(
        parsers::pagination(html, 1, 3),
        json!({"currentPage":1,"totalPages":159,"totalItems":null,"hasNextPage":true,"nextPage":2})
    );
    assert_eq!(parsers::pagination(html, 1000, 0)["hasNextPage"], false);
}
#[test]
fn real_metadata_keeps_provider_facts_ratings_music_and_studios() {
    let detail = parsers::detail(
        include_str!("fixtures/animetvn/detail-latest.html"),
        "f7489-gensou-suikoden",
        BASE,
    )
    .unwrap();
    assert_eq!(detail["providerId"], 7489);
    assert_eq!(detail["episodeCount"], 24);
    assert_eq!(detail["status"], "Ongoing");
    assert_eq!(detail["studios"][0]["name"], "Konami animation");
    assert_eq!(detail["genres"].as_array().unwrap().len(), 4);
    assert_eq!(detail["rating"], 10.0);
    assert_eq!(detail["ratingCount"], 3);
    assert_eq!(detail["followerCount"], 17);
    assert_eq!(detail["commentCount"], 2);
    assert_eq!(detail["rank"], 6058);
    assert_eq!(detail["viewCount"], 970);
    assert_eq!(detail["synonyms"].as_array().unwrap().len(), 2);
    assert!(
        detail["watchUrl"]
            .as_str()
            .unwrap()
            .contains("/xem-phim/f194075-")
    );
    assert!(detail["descriptionHtml"].as_str().unwrap().contains("<br"));
    assert_eq!(
        detail["providerMetadata"]["music"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    assert!(detail["following"].is_null());
}
#[test]
fn real_watch_keeps_episode_links_and_group_labels_without_invented_trailer_number() {
    let episodes = parsers::episodes(
        include_str!("fixtures/animetvn/watch.html"),
        "f7489-gensou-suikoden",
        BASE,
    );
    assert_eq!(episodes.len(), 9);
    assert_eq!(episodes[0]["id"], "f194075-gensou-suikoden-tap-01");
    assert_eq!(episodes[0]["number"], 1.0);
    assert_eq!(episodes[0]["group"], "Vietsub");
    assert_eq!(episodes[7]["number"], 8.0);
    assert!(episodes[8]["number"].is_null());
    assert_eq!(episodes[8]["label"], "Trailer");
    assert_eq!(
        episodes[0]["href"],
        "https://animetvn.gay/xem-phim/f194075-gensou-suikoden-tap-01.html"
    );
}
#[test]
fn fractional_special_and_duplicate_episodes_remain_stable() {
    let html = r#"<div class="eplist"><li class="svep"><span class="svname">Vietsub</span><a class="tapphim" href="/xem-phim/f3-show-special.html">OVA</a><a class="tapphim" href="/xem-phim/f2-show-tap-12-5.html">12.5</a><a class="tapphim" href="/xem-phim/f1-show-tap-12.html">12</a><a class="tapphim" href="/xem-phim/f1-show-tap-12.html">12</a><a class="tapphim" href="https://evil.invalid/xem-phim/f9-show.html">99</a></li></div>"#;
    let eps = parsers::episodes(html, "f1-show", BASE);
    assert_eq!(eps.len(), 3);
    assert_eq!(eps[0]["number"], 12.0);
    assert_eq!(eps[1]["number"], 12.5);
    assert!(eps[2]["number"].is_null());
}
#[test]
fn ranking_search_genres_and_current_empty_schedule_use_real_structures() {
    let ranks = parsers::cards(include_str!("fixtures/animetvn/ranking.html"), BASE);
    assert_eq!(ranks.len(), 2);
    assert_eq!(ranks[0]["title"], "One Piece");
    assert_eq!(ranks[0]["rank"], 1);
    assert_eq!(ranks[0]["viewCount"], 38288207);
    assert!(ranks[0]["totalEpisodes"].is_null());
    assert_eq!(
        parsers::cards(include_str!("fixtures/animetvn/search.html"), BASE).len(),
        3
    );
    let genres = parsers::genres(include_str!("fixtures/animetvn/genres.html"), BASE);
    assert!(genres.len() > 40);
    assert_eq!(genres[0]["slug"], "hanh-dong");
    let schedule = parsers::schedule(include_str!("fixtures/animetvn/schedule.html"), BASE);
    assert_eq!(schedule.len(), 7);
    assert_eq!(schedule[0]["day"], "Thứ 2");
    assert!(
        schedule
            .iter()
            .all(|d| d["animes"].as_array().unwrap().is_empty())
    );
}
#[test]
fn resource_url_validation_rejects_external_links_credentials_and_script_schemes() {
    assert_eq!(
        parsers::numeric_id("https://animetvn.gay/thong-tin-phim/f7489-a-2026-show.html?q=x"),
        Some(7489)
    );
    assert_eq!(parsers::numeric_id("f0-show"), None);
    assert_eq!(parsers::numeric_id("7489-show"), None);
    for raw in [
        "",
        "#section",
        "javascript:alert(1)",
        "file:///etc/passwd",
        "https://u:secret@animetvn.gay/",
    ] {
        assert!(parsers::absolute(BASE, raw).is_none(), "{raw}");
    }
    assert!(
        parsers::provider_url(BASE, "https://evil.invalid/thong-tin-phim/f1-show.html").is_none()
    );
    assert_eq!(
        parsers::absolute(BASE, "https://cdn.example/video.m3u8?sig=a%2Fb&x=2").unwrap(),
        "https://cdn.example/video.m3u8?sig=a%2Fb&x=2"
    );
    assert!(parsers::detail("<h1>404 Not Found</h1>", "f1-show", BASE).is_none());
}
#[test]
fn server_api_keeps_all_advertised_opaque_tokens_and_fails_closed() {
    let data = json!({"success":true,"links":[{"id":1,"name":"#FB","link":"opaque&a=b"},{"id":"9","name":"#LOT","link":"second"},{"id":1,"name":"#FB","link":"opaque&a=b"}]});
    let servers = parsers::extra_servers(&data, "https://animetvn.gay/xem-phim/f1-a.html").unwrap();
    assert_eq!(servers.len(), 2);
    assert_eq!(servers[0]["link"], "opaque&a=b");
    assert_eq!(servers[1]["id"], "9");
    assert!(parsers::extra_servers(&json!({"success":false}), BASE).is_err());
    assert!(parsers::extra_servers(&json!({"success":true,"links":{}}), BASE).is_err());
    assert!(
        parsers::extra_servers(&json!({"success":true,"links":[{"id":1,"link":""}]}), BASE)
            .is_err()
    );
}

#[test]
fn grouped_series_keeps_fansubs_runtime_type_and_links_to_movies_and_specials() {
    let detail = parsers::detail(
        include_str!("fixtures/animetvn/detail-grouped.html"),
        "f2105-one-piece",
        BASE,
    )
    .unwrap();
    assert_eq!(detail["type"], "TV Series");
    assert_eq!(detail["duration"], "24 Phút");
    assert_eq!(detail["premiered"], "Q4 1999");
    assert_eq!(detail["fansubs"].as_array().unwrap().len(), 5);
    assert_eq!(detail["fansubs"][0]["name"], "Okami");
    assert_eq!(detail["studios"].as_array().unwrap().len(), 5);
    assert!(detail["animeGroups"].as_array().unwrap().len() > 20);
    assert_eq!(detail["animeGroups"][0]["current"], true);
    assert_eq!(detail["animeGroups"][1]["title"], "Live Action");
    assert!(detail["totalEpisodes"].is_null());
    assert_eq!(detail["currentEpisode"], 1180.0);
    assert_eq!(detail["views"], detail["viewCount"]);
}

#[test]
fn ranking_global_page_does_not_merge_hidden_seasonal_list() {
    let card = |id: &str, title: &str| {
        format!(
            r#"<ul class="rank-film-list page"><li class="item"><a href="/thong-tin-phim/{id}.html"><h3 class="title">{title}</h3></a></li></ul>"#
        )
    };
    let html = format!(
        r#"<div id="list-rank-global">{}</div><div id="list-rank-season">{}</div>"#,
        card("f1-main", "Global"),
        card("f2-season", "Season")
    );
    let cards = parsers::cards(&html, BASE);
    assert_eq!(cards.len(), 1);
    assert_eq!(cards[0]["title"], "Global");
}
