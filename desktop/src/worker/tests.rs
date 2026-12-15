use super::*;
use serde_json::json;
use std::time::{Duration, Instant};

#[test]
fn duplicate_server_labels_keep_distinct_positions() {
    let servers = [json!({"name":"DU"}), json!({"label":"DU"}), json!({})];
    assert_eq!(
        display::server_labels(&servers),
        ["1 · DU", "2 · DU", "Máy chủ 3"]
    );
    assert_eq!(display::server_labels(&servers[..1]), ["DU"]);
}

#[test]
fn listing_shapes() {
    let listing = json!({
        "items":[
            {"id":"a", "cover":"wide", "thumbnail":"poster", "status":"Tập 5", "year":2026.0},
            {"id":"b", "cover":"", "thumbnail":"other", "episodeLabel":"Tập 2"},
            {"id":"c", "cover":"fallback", "thumbnail":"  "},
        ],
        "pagination":{"totalPages":null,"nextPage":2}
    });
    let Reply::Page { cards, next } = display::page(&listing, true).unwrap() else {
        panic!()
    };
    assert_eq!(next, Some(2));
    assert_eq!(cards[0].image, "poster");
    assert_eq!(cards[2].image, "fallback");
    assert_eq!(cards[0].meta, "Tập 5 · 2026");
    assert_eq!(cards[1].image, "other");
    assert_eq!(cards[1].meta, "Tập 2");
    assert_eq!(
        display::card(&json!({"status":"TẬP10"}), "a").meta,
        "Tập 10"
    );
    assert_eq!(
        display::card(&json!({"status":"TẬP ĐẶC BIỆT"}), "b").meta,
        "TẬP ĐẶC BIỆT"
    );
    assert!(
        matches!(display::page(&json!([]),false),Ok(Reply::Page{cards,next:None}) if cards.is_empty())
    );
    assert!(display::page(&json!({"items":null}), true).is_err());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn animevietsub_fixture_flows_through_worker() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let release = CancellationToken::new();
    let stalled = release.clone();
    let fixture = tokio::spawn(async move {
        loop {
            let (mut socket, _) = listener.accept().await.unwrap();
            let stalled = stalled.clone();
            tokio::spawn(async move {
                let mut buf = [0; 8192];
                let n = socket.read(&mut buf).await.unwrap();
                let request = String::from_utf8_lossy(&buf[..n]);
                let path = request.split_whitespace().nth(1).unwrap_or_default();
                if path == "/" {
                    stalled.cancelled().await;
                }
                let body = match path {
                    "/ajax/player" => {
                        r#"{"link":"https://short.ink/embed/fixture?secret=private","success":true,"html":"<a data-href='hash-du' data-play='api' data-id='101'>DU</a><a data-href='abcdU93k' data-play='embed' data-id='101'>HDX(ADS)</a>"}"#
                    }
                    "/phim/fixture-a1/" => {
                        "<html><body><h1 class='Title'>Fixture Anime</h1><div class='TPost'><div class='Description'>Một câu chuyện tổng hợp dành cho kiểm thử.</div></div></body></html>"
                    }
                    p if p.contains("xem-phim.html") => {
                        "<html><body><div class='list-episode'><a class='episode-link' data-id='101' href='/phim/fixture-a1/tap-001-101.html' title='Tập 1'>1</a></div></body></html>"
                    }
                    _ => {
                        "<html><body><article class='TPostMv'><a href='/phim/fixture-a1/'><img src='/poster.jpg' alt='Fixture Anime'></a><h2>Fixture Anime</h2><span class='mli-eps'>TẬP 2</span></article></body></html>"
                    }
                };
                let mime = if body.starts_with('{') {
                    "application/json"
                } else {
                    "text/html"
                };
                let response = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: {mime}; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                socket.write_all(response.as_bytes()).await.unwrap();
            });
        }
    });
    let temp = tempfile::tempdir().unwrap();
    let store = Storage::new(temp.path().into());
    store
        .save_settings(&json!({"providerDomains":{"animevietsub":base}}))
        .unwrap();
    let worker = Worker::start(egui::Context::default(), store);
    let submit = |id, action| worker.submit(request(id, "animevietsub", action)).unwrap();
    submit(1, Action::Catalog(Listing::Trending, 1));
    submit(2, Action::Catalog(Listing::Latest, 1));
    for id in 2..=3 {
        if id == 3 {
            submit(3, Action::Search(" fixture anime ".into()));
        }
        let reply = receive(&worker, id);
        let Reply::Page { cards, .. } = reply else {
            panic!("{reply:?}")
        };
        assert_eq!(cards[0].id, "fixture-a1");
    }
    submit(4, Action::Detail("fixture-a1".into()));
    let Reply::Detail(title) = receive(&worker, 4) else {
        panic!()
    };
    assert_eq!(title.card.title, "Fixture Anime");
    assert_eq!(title.episodes[0].id, "101");
    release.cancel();
    assert!(matches!(receive(&worker,1),Reply::Page{cards,..} if cards[0].id=="fixture-a1"));
    submit(5, Action::Servers("101".into()));
    let Reply::Servers(names) = receive(&worker, 5) else {
        panic!()
    };
    assert_eq!(names.len(), 2);
    assert!(names[0].contains("HDX") && names[1].contains("DU"));
    submit(6, Action::Servers("gone".into()));
    submit(7, Action::Play(0, None));
    for id in 6..=7 {
        assert!(matches!(receive(&worker, id), Reply::Error { .. }));
    }
    for (i, (kind, arg)) in [
        ("search", "fixture"),
        ("detail", "fixture-a1"),
        ("episodes", "fixture-a1"),
        ("servers", "101"),
        ("resolve", "101"),
        ("settings", ""),
        ("history", ""),
    ]
    .into_iter()
    .enumerate()
    {
        let id = 8 + i as u64;
        submit(
            id,
            Action::Tool(utilities::Tool::Query(crate::advanced::Query::fixture(
                kind, arg,
            ))),
        );
        let Reply::Report(report) = receive(&worker, id) else {
            panic!("query failed {kind}")
        };
        if cfg!(feature = "demo") {
            assert!(report.json.is_none());
            assert!(report.lines.iter().any(|line| line.contains("bản đầy đủ")));
            continue;
        }
        let data = report.json.unwrap();
        assert!(!data.contains("private"));
        let value: Value = serde_json::from_str(&data).unwrap();
        assert_eq!(value["query"], kind);
        if kind == "resolve" {
            assert!(value["data"]["type"].is_string());
        }
    }
    fixture.abort();
}

#[test]
fn clearing_shared_history_keeps_account_and_provider_lists() {
    let temp = tempfile::tempdir().unwrap();
    let store = Storage::new(temp.path().into());
    for provider in ProviderClient::SUPPORTED {
        store.save_history_entry(json!({"provider":provider,"animeId":"same","animeTitle":"Title","episodeId":"OVA","episodeTitle":"Tập đặc biệt"})).unwrap();
    }
    let guest = json!({"provider":"animetvn","authConfirmed":false,"cookies":[{"name":"animetvn_saved_films1","value":"[]"}]});
    store.save_auth_session("animetvn", guest.clone()).unwrap();
    let worker = Worker::start(egui::Context::default(), store.clone());
    let run = |id, action| {
        worker.submit(request(id, "animetvn", action)).unwrap();
        receive(&worker, id)
    };
    let Reply::Ready {
        history,
        all_history,
        ..
    } = run(1, Action::Bootstrap)
    else {
        panic!()
    };
    assert_eq!(history.len(), 1);
    assert_eq!(all_history.len(), 4);
    assert!(all_history.iter().all(|(_, item)| item.episode_id == "OVA"));
    assert!(matches!(
        run(2, Action::ClearHistory),
        Reply::HistoryCleared
    ));
    assert_eq!(store.history(), json!([]));
    assert_eq!(store.auth_session("animetvn"), Some(guest));
}

#[tokio::test]
async fn browser_history_changes_are_visible_without_replacing_a_login() {
    let temp = tempfile::tempdir().unwrap();
    let store = Storage::new(temp.path().into());
    let mut state = State::new("animetvn", &store, &Origins::new()).unwrap();
    let guest = json!({"provider":"animetvn","authConfirmed":false,"cookies":[{"name":"animetvn_saved_films1","value":"[\"23|12\"]"}]});
    store.save_auth_session("animetvn", guest.clone()).unwrap();
    state.refresh_browser_history(&store).await;
    assert_eq!(state.session.as_ref(), Some(&guest));
    store
        .save_auth_session("animetvn", json!({"authConfirmed":true,"cookies":[]}))
        .unwrap();
    state.refresh_browser_history(&store).await;
    assert_eq!(state.session.as_ref(), Some(&guest));
    assert!(state.session_changed(&store));
}

#[test]
fn changed_credentials_invalidate_selection_but_local_history_does_not() {
    let saved =
        Some(json!({"provider":"animetvn","authConfirmed":true,"userId":"first","cookies":[]}));
    let updated = Some(
        json!({"provider":"animetvn","authConfirmed":true,"userId":"first","cookies":[{"name":"animetvn_saved_films1","value":"new"}]}),
    );
    assert!(same_session("animetvn", &saved, &updated));
    assert!(!same_session("animetvn", &saved, &None));
    assert!(!same_session(
        "animetvn",
        &updated,
        &Some(json!({"provider":"animetvn","authConfirmed":true,"userId":"second","cookies":[]}))
    ));
    assert!(!same_session("animehay", &saved, &updated));
}

#[test]
fn display_keeps_exact_ids_and_hides_secrets() {
    let episode = display::episode(&json!({"id":"ova","number":1.0,"href":"secret"})).unwrap();
    assert_eq!(episode.id, "ova");
    assert_eq!(episode.title, "Tập 1");
    let reply = error(
        &Action::Play(1, None),
        "auth_required: https://example.test/secret",
    );
    assert!(matches!(
        reply,
        Reply::Error {
            login_required: true,
            ..
        }
    ));
    assert!(!format!("{episode:?} {reply:?}").contains("secret"));
}

fn request(id: u64, provider: &str, action: Action) -> Request {
    Request {
        id,
        provider: provider.into(),
        action,
    }
}

fn receive(worker: &Worker, id: u64) -> Reply {
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        if let Some(event) = worker.poll() {
            assert_eq!(event.id, id);
            return event.reply;
        }
        assert!(Instant::now() < deadline, "worker timed out");
        thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn bootstrap_distinguishes_expired_logins_from_guest_history() {
    let temp = tempfile::tempdir().unwrap();
    let store = Storage::new(temp.path().into());
    let worker = Worker::start(egui::Context::default(), store.clone());
    for (id, provider, confirmed) in [
        (1, "animevietsub", true),
        (2, "anime47", true),
        (3, "animetvn", false),
    ] {
        let cookies = match provider {
            "anime47" => json!([]),
            "animetvn" => json!([{"name":"animetvn_saved_films1", "value":"[]"}]),
            _ => json!([{"name":"fixture", "value":"synthetic", "expirationDate":1}]),
        };
        store
            .save_auth_session(
                provider,
                json!({
                    "authConfirmed":confirmed, "userDisplayName":"Old name", "cookies":cookies
                }),
            )
            .unwrap();
        worker
            .submit(request(id, provider, Action::Bootstrap))
            .unwrap();
        let reply = receive(&worker, id);
        assert!(!format!("{reply:?}").contains("Old name"));
        let mut model = crate::model::Model::new(provider.into());
        let request = model.request(Action::Bootstrap);
        let actions = model.apply(Event {
            id: request.id,
            reply,
        });
        if provider == "animetvn" {
            assert!(
                matches!(actions.as_slice(), [Action::Library { kind, page: 1, all: false }] if kind == "history")
            );
        } else {
            assert!(actions.is_empty());
        }
        assert!(model.account.is_none());
        assert_eq!(model.profile_expired, confirmed);
    }
}

#[test]
fn account_logout_is_scoped_and_switches_history() {
    let temp = tempfile::tempdir().unwrap();
    let store = Storage::with_identity(temp.path().into(), "host".into(), "user".into());
    for provider in ["anime47", "animehay"] {
        store
            .save_auth_session(
                provider,
                json!({"authConfirmed":true,"userDisplayName":provider,"accessToken":"secret"}),
            )
            .unwrap();
        store.save_history_entry(json!({"provider":provider,"animeId":"shared","animeTitle":provider,"episodeId":"ova","episodeTitle":"Tập đặc biệt"})).unwrap();
    }
    let worker = Worker::start(egui::Context::default(), store.clone());
    worker
        .submit(request(1, "anime47", Action::Bootstrap))
        .unwrap();
    worker
        .submit(request(2, "anime47", Action::Logout))
        .unwrap();
    worker
        .submit(request(3, "animehay", Action::Bootstrap))
        .unwrap();
    for (id, provider) in [(1, "anime47"), (3, "animehay")] {
        let reply = receive(&worker, id);
        assert!(!format!("{reply:?}").contains("secret"));
        let Reply::Ready {
            account, history, ..
        } = reply
        else {
            panic!("{reply:?}")
        };
        assert_eq!(account.as_deref(), Some(provider));
        assert_eq!(history.len(), 1);
        assert_eq!(history[0].card.title, provider);
        assert_eq!(history[0].card.meta, "Tập đặc biệt");
        assert_eq!(history[0].episode_id, "ova");
        if id == 1 {
            assert!(matches!(receive(&worker, 2), Reply::AuthChanged));
        }
    }
    assert!(store.auth_session("anime47").is_none());
    assert!(store.auth_session("animehay").is_some());
}

#[test]
fn refresh_detects_external_sign_out_and_sign_in_on_each_provider() {
    let temp = tempfile::tempdir().unwrap();
    let store = Storage::with_identity(temp.path().into(), "host".into(), "user".into());
    let worker = Worker::start(egui::Context::default(), store.clone());
    for provider in ProviderClient::SUPPORTED {
        let session = |name: &str| {
            json!({
                "authConfirmed": true, "userDisplayName": name,
                "cookies": [{"name":"fixture", "value":"synthetic"}],
                "accessToken": "synthetic"
            })
        };
        let run = |id, action| {
            worker.submit(request(id, provider, action)).unwrap();
            receive(&worker, id)
        };
        let account = |id| {
            let Reply::Ready { account, .. } = run(id, Action::Bootstrap) else {
                panic!("expected a saved account for {provider}")
            };
            account
        };
        store.save_auth_session(provider, session("Mai")).unwrap();
        assert_eq!(account(1).as_deref(), Some("Mai"));
        store.clear_auth_session(provider).unwrap();
        assert!(matches!(run(2, Action::Profile), Reply::AuthChanged));
        assert!(account(3).is_none());
        store.save_auth_session(provider, session("An")).unwrap();
        assert!(matches!(run(4, Action::Bootstrap), Reply::AuthChanged));
        assert_eq!(account(5).as_deref(), Some("An"));
    }
}

#[tokio::test]
async fn in_flight_profile_is_discarded_if_the_cli_signs_out() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let temp = tempfile::tempdir().unwrap();
    let store = Storage::with_identity(temp.path().into(), "host".into(), "user".into());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    store
        .save_settings(&json!({"providerDomains":{"animehay":base}}))
        .unwrap();
    store
        .save_auth_session(
            "animehay",
            json!({"authConfirmed":true, "cookies":[
                {"name":"fixture", "value":"synthetic", "domain":"127.0.0.1", "path":"/"}
            ]}),
        )
        .unwrap();
    let worker = Worker::start(egui::Context::default(), store.clone());
    worker
        .submit(request(1, "animehay", Action::Profile))
        .unwrap();
    let (mut socket, _) = tokio::time::timeout(Duration::from_secs(5), listener.accept())
        .await
        .unwrap()
        .unwrap();
    let mut request = [0; 8192];
    assert!(socket.read(&mut request).await.unwrap() > 0);
    store.clear_auth_session("animehay").unwrap();
    let body = r#"<script>const $user = {"id":42,"nickname":"Mai"};</script>"#;
    let response = format!(
        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    socket.write_all(response.as_bytes()).await.unwrap();
    drop(socket);
    assert!(matches!(receive(&worker, 1), Reply::AuthChanged));
    assert!(store.auth_session("animehay").is_none());
}

#[test]
fn account_cancel_preserves_session() {
    let temp = tempfile::tempdir().unwrap();
    let store = Storage::with_identity(temp.path().into(), "host".into(), "user".into());
    store
        .save_auth_session("anime47", json!({"authConfirmed":true}))
        .unwrap();
    let before = store.auth_session("anime47");
    let (jobs, rx) = mpsc::channel(2);
    let (tx, mut events) = mpsc::channel(2);
    let token = CancellationToken::new();
    jobs.try_send((request(1, "anime47", Action::Login), token.clone()))
        .unwrap();
    token.cancel();
    jobs.try_send((
        request(2, "anime47", Action::Bootstrap),
        CancellationToken::new(),
    ))
    .unwrap();
    drop(jobs);
    let worker_store = store.clone();
    thread::Builder::new()
        .stack_size(STACK)
        .spawn(move || {
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap()
                .block_on(run(
                    rx,
                    tx,
                    egui::Context::default(),
                    worker_store,
                    Origins::new(),
                ));
        })
        .unwrap()
        .join()
        .unwrap();
    assert_eq!(store.auth_session("anime47"), before);
    assert_eq!(events.try_recv().unwrap().0.id, 2);
    assert!(events.try_recv().is_err());
}

#[tokio::test]
async fn history_sync_does_not_restore_a_cleared_session() {
    let temp = tempfile::tempdir().unwrap();
    let store = Storage::new(temp.path().into());
    store
        .save_auth_session(
            "animetvn",
            json!({"authConfirmed":true,"cookies":[],"userId":"first"}),
        )
        .unwrap();
    let mut state = State::new("animetvn", &store, &Origins::new()).unwrap();
    state.title = Some(Title {
        id: "123".into(),
        detail: json!({}),
        episodes: json!([{"id":"101","providerId":101}]),
        selected: Some((0, json!([]))),
    });
    store.clear_auth_session("animetvn").unwrap();
    assert!(state.session_changed(&store));
    assert!(state.sync_history(&store).await.is_some());
    assert!(store.auth_session("animetvn").is_none());
    state.client.shutdown().await;
}

#[tokio::test]
async fn only_successful_playback_updates_history() {
    let temp = tempfile::tempdir().unwrap();
    let store = Storage::new(temp.path().into());
    let client =
        ProviderClient::new("animevietsub", store.settings(), None, temp.path().into()).unwrap();
    let before = store.history();
    let detail = json!({"title":"Fixture"});
    let episode = json!({"id":"101","title":"Tập 1"});
    let server = json!({"name":"HDX"});
    let selection = || watch::Selection {
        anime_id: "fixture-a1",
        detail: &detail,
        episode: &episode,
        server: &server,
    };
    for (result, cancelled) in [
        (Err("missing_player".to_owned()), false),
        (Err("player_exit".to_owned()), false),
        (Ok(()), true),
    ] {
        let cancel = CancellationToken::new();
        if cancelled {
            cancel.cancel();
        }
        assert!(
            finish_playback(
                &client,
                &store,
                selection(),
                &cancel,
                std::future::ready(result)
            )
            .await
            .is_err()
        );
        assert_eq!(store.history(), before);
    }
    let reply = finish_playback(
        &client,
        &store,
        selection(),
        &CancellationToken::new(),
        std::future::ready(Ok(())),
    )
    .await
    .unwrap();
    assert!(matches!(reply, Reply::Finished { warning: None }));
    assert_eq!(store.history()[0]["episodeId"], "101");
    client.shutdown().await;
}

#[test]
fn profiles_use_only_display_fields() {
    for provider in ProviderClient::SUPPORTED {
        let user = json!({"provider":provider,"userDisplayName":"Mai","userId":42,"userAvatarUrl":"/a.jpg","level":5,"isVip":true,"accessToken":"secret","cookies":"secret"});
        let p = display::profile(&user, "https://example.org");
        assert_eq!(p.name, "Mai");
        assert_eq!(p.avatar, "https://example.org/a.jpg");
        assert_eq!(p.rows.len(), 3);
        assert!(!format!("{:?}", p.rows).contains("secret"));
    }
    for url in [
        "file:///img",
        "http://example.org/img",
        "https://name:pass@example.org/img",
    ] {
        let bad = display::profile(&json!({"userAvatarUrl":url}), "https://example.org");
        assert!(bad.avatar.is_empty());
    }
    for vip in [json!(true), json!(1), json!("1")] {
        let p = display::profile(
            &json!({"isVip":vip, "userAvatarUrl":"//cdn.example.org/img"}),
            "https://example.org",
        );
        assert_eq!(p.avatar, "https://cdn.example.org/img");
        assert_eq!(p.rows[0].1, "VIP");
    }
}

#[tokio::test]
async fn temporary_origin_is_scoped_and_never_persisted() {
    let dir = tempfile::tempdir().unwrap();
    let store = Storage::new(dir.path().into());
    let origins = Origins::from([("animehay".into(), "https://example.invalid".into())]);
    let settings = store.settings();
    let client = State::new("animehay", &store, &origins).unwrap().client;
    assert_eq!(client.base_url().await, "https://example.invalid");
    assert_eq!(store.settings(), settings);
    let other = State::new("anime47", &store, &origins).unwrap().client;
    assert_ne!(other.base_url().await, "https://example.invalid");
    let restored = State::new("animehay", &store, &Origins::new())
        .unwrap()
        .client;
    assert_ne!(restored.base_url().await, "https://example.invalid");
}
#[test]
#[ignore = "reads profiles and lists from the four signed-in providers"]
fn live_desktop_accounts() {
    let store = Storage::new(
        std::env::var_os("NEKOSTREAM_DATA_DIR")
            .map(Into::into)
            .unwrap_or_else(nekostream::storage::default_data_dir),
    );
    let mut failures = Vec::new();
    for provider in ProviderClient::SUPPORTED {
        let worker = Worker::start(egui::Context::default(), store.clone());
        let run = |id, action| {
            worker.submit(request(id, provider, action)).unwrap();
            let deadline = Instant::now() + Duration::from_secs(60);
            loop {
                if let Some(event) = worker.poll() {
                    assert_eq!(event.id, id);
                    break event.reply;
                }
                assert!(Instant::now() < deadline, "{provider} timed out");
                thread::sleep(Duration::from_millis(30));
            }
        };
        let account = matches!(
            run(1, Action::Bootstrap),
            Reply::Ready {
                account: Some(_),
                expired: false,
                ..
            }
        );
        let profile = matches!(run(2,Action::Profile),Reply::Profile(p) if !p.name.is_empty());
        eprintln!("{provider} login={account} profile={profile}");
        if !account || !profile {
            failures.push((provider, "profile"));
        }
        for (i, kind) in ["history", library::lists(provider)[0].0, "notifications"]
            .into_iter()
            .enumerate()
        {
            let reply = run(
                i as u64 + 3,
                Action::Library {
                    kind: kind.into(),
                    page: 1,
                    all: false,
                },
            );
            match reply {
                Reply::Library(page) => eprintln!("{provider} {kind} ok ({})", page.items.len()),
                other => {
                    if let Reply::Error { message, .. } = other {
                        eprintln!("{provider} {kind} {message}");
                    }
                    failures.push((provider, kind));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{failures:?}");
}
