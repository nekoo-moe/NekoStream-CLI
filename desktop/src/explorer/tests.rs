use super::*;
use serde_json::json;

#[test]
fn schedules_preserve_provider_time_labels_and_empty_days() {
    let data = schedule(&json!([
        {"day":"Thứ Hai","animes":[
            {"id":"a", "time":"khoảng 10:58", "episodeLabel":"Tập 21", "title":"A"},
            {"id":"b", "airingTime":"19:05", "airingDelay":"Còn 1 giờ", "title":"B"},
            {"id":"c", "airingDelay":"Hoãn chiếu", "title":"C"},
            {"title":"Missing ID"}
        ]},
        {"day":"Thứ Ba", "animes":[]}
    ]))
    .unwrap();
    let monday = &data.schedule[0].1;
    assert_eq!(monday.len(), 3);
    assert_eq!(monday[0].meta, "khoảng 10:58 · Tập 21");
    assert_eq!(monday[1].meta, "19:05");
    assert_eq!(monday[2].meta, "Hoãn chiếu");
    assert_eq!(data.schedule[1], ("Thứ Ba".into(), vec![]));
    assert!(schedule(&json!([{"day":"Thứ Tư"}])).is_err());
}

#[test]
fn genres_keep_clickable_slugs_and_numeric_ids_in_source_order() {
    let data = genres(&json!([
        {"slug":"2", "name":"Hành động"},
        {"slug":"action", "name":"Action"},
        {"id":8, "titles":{"vi":"Phiêu lưu", "en":"Adventure"}},
        {"slug":"2", "name":"Lặp"},
        {"slug":"../bad"},
        {"name":"Missing ID"}
    ]))
    .unwrap();
    assert_eq!(
        data.genres,
        [
            ("2".into(), "Hành động".into()),
            ("action".into(), "Action".into()),
            ("8".into(), "Phiêu lưu".into()),
        ]
    );
    assert!(genres(&Value::Null).is_err());
}

#[test]
fn only_explicit_export_starts_a_new_job() {
    let mut state = Explorer {
        mode: Mode::Export,
        ..Default::default()
    };
    let Query::Export(first) = state.begin_export() else {
        panic!()
    };
    assert!(matches!(state.current(), Query::ExportSetup));
    first.cancel.cancel();
    assert!(state.export.cancel.is_cancelled());
    let Query::Export(second) = state.begin_export() else {
        panic!()
    };
    assert!(!second.cancel.is_cancelled());
    assert!(!Arc::ptr_eq(&first.progress, &second.progress));
    assert!(matches!(state.current(), Query::ExportSetup));
}

#[test]
fn controls_fit_the_smallest_desktop_window_without_writing_exports() {
    use crate::app::App;
    use eframe::egui::{Context, Pos2, RawInput, Rect, vec2};
    let dir = tempfile::tempdir().unwrap();
    let ctx = Context::default();
    let mut app = App::init(&ctx, Storage::new(dir.path().to_owned()));
    for mode in [
        Mode::Genres,
        Mode::Schedule,
        Mode::Catalog,
        Mode::Home,
        Mode::Export,
    ] {
        app.m.explorer.mode = mode;
        app.m.discovered = Some(Results {
            genres: (1..=20)
                .map(|i| (i.to_string(), format!("Thể loại {i}")))
                .collect(),
            schedule: (1..=7)
                .map(|i| (format!("Thứ {i} · hôm nay"), vec![]))
                .collect(),
            total_items: Some(13459),
            total_pages: Some(256),
            next: Some(2),
            ..Default::default()
        });
        // Body width available at 800 px after the left rail, padding and scrollbar.
        let mut output = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(670., 536.))),
                ..Default::default()
            },
            |ui| {
                let width = ui.available_width();
                app.discover_ui(ui, 3);
                assert!(
                    ui.min_rect().width() <= width + 1.,
                    "{mode:?} {:?}",
                    ui.min_rect()
                );
            },
        );
        output.textures_delta.clear();
    }
    assert!(!dir.path().join("exports").exists());
}

#[tokio::test]
async fn anime47_separates_upcoming_home_shelf_from_full_catalog_and_genres() {
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpListener,
    };
    let dir = tempfile::tempdir().unwrap();
    let store = Storage::new(dir.path().to_owned());
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let client = ProviderClient::new(
        "anime47",
        json!({"providerDomains":{"anime47":origin}}),
        None,
        dir.path().to_owned(),
    )
    .unwrap();
    let server = tokio::spawn(async move {
        while let Ok((mut stream, _)) = listener.accept().await {
            let mut bytes = [0; 8192];
            let n = stream.read(&mut bytes).await.unwrap();
            let request = String::from_utf8_lossy(&bytes[..n]);
            let path = request.split_whitespace().nth(1).unwrap_or_default();
            let path = path.strip_suffix("&lang=vi").unwrap_or(path);
            let item = |title| json!({"id":101,"title":title,"slug":"sample","link":"/phim/sample-101", "posterUrl":"/poster.jpg"});
            let body = match path {
                "/api/anime/filter?page=2&sort=latest&status=upcoming" => json!({"data":{
                    "posts":[item("Catalog")],
                    "pagination":{"last_page":3,"current_page":2,"per_page":24,"total":53}
                }}),
                "/api/home-page/upcoming?page=2" => json!({"data":[item("Home")]}),
                "/api/genres/action/anime?page=3" => json!({"data":{"posts":[item("Genre")]}}),
                _ => json!({"data":[]}),
            }
            .to_string();
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            stream.write_all(response.as_bytes()).await.unwrap();
        }
    });
    let page = run(&client, &Query::Catalog("upcoming", 2), &store)
        .await
        .unwrap();
    assert_eq!(page.cards[0].title, "Catalog");
    assert_eq!(page.cards[0].id, "sample-m101");
    assert_eq!(
        (page.total_pages, page.total_items, page.next),
        (Some(3), Some(53), Some(3))
    );
    let home = run(&client, &Query::Home("upcoming", 2), &store)
        .await
        .unwrap();
    assert_eq!(home.cards[0].title, "Home");
    let genre = run(&client, &Query::Genre("action".into(), 3), &store)
        .await
        .unwrap();
    assert_eq!(genre.cards[0].title, "Genre");
    assert_eq!(genre.next, Some(4));
    let empty = run(&client, &Query::Genre("action".into(), 4), &store)
        .await
        .unwrap();
    assert_eq!(empty.next, None);
    run(&client, &Query::ExportSetup, &store).await.unwrap();
    assert!(!store.data_dir().join("exports").exists());
    client.shutdown().await;
    server.abort();
}
