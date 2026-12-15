//! A single cancellable worker request owns the whole auto-play sequence.
use super::*;
use nekostream::presence::Presence;

pub(super) fn desktop_presence(provider: &str, settings: &Value) -> Presence {
    let enabled = !cfg!(any(test, feature = "demo")) && settings["discordRpcEnabled"] != false;
    let presence = Presence::new(enabled);
    presence.desktop_browsing(provider);
    presence
}

// Dropping a pending player future (Dừng) must also end the Discord activity.
struct Watching<'a>(&'a Presence, &'a str);
impl Drop for Watching<'_> {
    fn drop(&mut self) {
        self.0.desktop_browsing(self.1);
    }
}

pub(super) async fn play(
    state: &mut State,
    store: &Storage,
    out: &Output,
    index: usize,
    quality: Option<&str>,
) -> Result<Reply, String> {
    let dir = crate::player_dir();
    playback::native_runtime(dir.as_deref()).map_err(|_| "missing_player")?;
    let settings = store.settings();
    let preferred = quality.or_else(|| settings["defaultQuality"].as_str());
    let parent = *crate::PARENT.get().ok_or("missing_player")?;
    let back = std::sync::atomic::AtomicBool::new(false);
    play_sequence(
        state,
        store,
        out,
        index,
        preferred,
        &back,
        async |stream, session| {
            use eframe::egui::{Context, ViewportCommand};
            use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
            struct Restore<'a>(&'a Context, AtomicBool);
            impl Drop for Restore<'_> {
                fn drop(&mut self) {
                    if self.1.load(Relaxed) {
                        self.0.send_viewport_cmd(ViewportCommand::Fullscreen(false));
                    }
                }
            }
            let restore = Restore(&out.ctx, AtomicBool::new(false));
            let fullscreen = |on| {
                restore.1.store(on, Relaxed);
                out.ctx.send_viewport_cmd(ViewportCommand::Fullscreen(on));
            };
            let left = playback::launch_in(
                stream,
                session,
                &settings,
                store.data_dir(),
                dir.as_deref(),
                Some((parent, &fullscreen)),
            )
            .await?;
            back.store(left, Relaxed);
            Ok(())
        },
    )
    .await
}

async fn play_sequence(
    state: &mut State,
    store: &Storage,
    out: &Output,
    mut index: usize,
    quality: Option<&str>,
    back: &std::sync::atomic::AtomicBool,
    launch: impl AsyncFn(&Value, Option<Value>) -> Result<(), String>,
) -> Result<Reply, String> {
    let mut warning = None;
    let mut advanced = false;
    loop {
        let result = state.play_one(store, out, index, quality, &launch).await;
        if out.cancel.is_cancelled() {
            return Err("cancelled".into());
        }
        match result {
            Ok(Reply::Finished { warning: None }) => {
                // Finish one sync before starting the next. A delayed response
                // cannot overwrite a more recent episode in account history.
                if let Some(message) = state.sync_history(store).await {
                    warning = Some(message);
                }
            }
            Ok(reply) => return Ok(reply),
            Err(_) if advanced => {
                warning = Some("Không thể phát tập tiếp theo. Thử chọn máy chủ khác.".into());
                break;
            }
            Err(error) => return Err(error),
        }
        if out.cancel.is_cancelled() {
            return Err("cancelled".into());
        }
        if back.load(std::sync::atomic::Ordering::Relaxed)
            || store.settings()["autoPlayNext"] != true
            || state.session_changed(store)
        {
            break;
        }
        match state.advance(index, out).await {
            Ok(Some(selected)) => {
                advanced = true;
                index = selected;
            }
            Ok(None) => break,
            Err(_) => {
                warning = Some("Không tải được máy chủ đã chọn cho tập tiếp theo.".into());
                break;
            }
        }
    }
    Ok(Reply::Finished { warning })
}

impl State {
    async fn play_one(
        &self,
        store: &Storage,
        out: &Output,
        index: usize,
        quality: Option<&str>,
        launch: &impl AsyncFn(&Value, Option<Value>) -> Result<(), String>,
    ) -> Result<Reply, String> {
        let title = self.title.as_ref().ok_or("stale")?;
        let (episode, servers) = title.selected.as_ref().ok_or("stale")?;
        let selection = watch::Selection {
            anime_id: &title.id,
            detail: &title.detail,
            episode: title.episodes.get(*episode).ok_or("stale")?,
            server: servers.get(index).ok_or("stale")?,
        };
        if self.session_changed(store) {
            return Err("session_changed".into());
        }
        let source = self.client.resolve(selection.server).await?;
        let stream = prepare(source, &selection, quality)?;
        let session = store.auth_session(self.client.id());
        if !same_session(self.client.id(), &self.session, &session) {
            return Err("session_changed".into());
        }
        out.send(Reply::Playing).await;
        if out.cancel.is_cancelled() {
            return Err("cancelled".into());
        }
        let _watching = Watching(&self.presence, self.client.id());
        self.presence.watching(
            stream["title"].as_str().unwrap_or_default(),
            stream["episodeTitle"].as_str().unwrap_or_default(),
            self.client.id(),
            title.detail["thumbnail"].as_str(),
        );
        finish_playback(
            &self.client,
            store,
            selection,
            &out.cancel,
            launch(&stream, session),
        )
        .await
    }

    pub(super) async fn sync_history(&self, store: &Storage) -> Option<String> {
        if !matches!(self.client.id(), "animehay" | "animetvn") {
            return None;
        }
        if self.session_changed(store) {
            return Some(
                "Đã lưu trên máy. Phiên đăng nhập thay đổi nên lịch sử chưa được đồng bộ.".into(),
            );
        }
        let title = self.title.as_ref()?;
        let (index, _) = title.selected.as_ref()?;
        let episode = title.episodes.get(*index)?;
        let sync = self.client.record_watch(&title.id, episode);
        let result = tokio::time::timeout(Duration::from_secs(5), sync).await;
        (!matches!(result, Ok(Ok(()))))
            .then(|| "Đã lưu trên máy nhưng chưa đồng bộ được lịch sử.".into())
    }

    async fn advance(&mut self, index: usize, out: &Output) -> Result<Option<usize>, String> {
        let title = self.title.as_mut().ok_or("stale")?;
        let (current, servers) = title.selected.as_ref().ok_or("stale")?;
        let episodes = title.episodes.as_array().ok_or("invalid_data")?;
        let Some(next) = watch::next_episode(self.client.id(), episodes, *current) else {
            return Ok(None);
        };
        let episode = display::field(&episodes[next], &["id"]).ok_or("invalid_data")?;
        let reference = watch::episode_ref(&episodes[next])?;
        let fresh = self.client.servers(reference).await?;
        let options = fresh.as_array().ok_or("invalid_data")?;
        let selected =
            matching_server(servers.get(index).ok_or("stale")?, options).ok_or("server_missing")?;
        let reply = Reply::NextEpisode {
            episode: episode.to_owned(),
            servers: display::server_labels(options),
            selected,
        };
        title.selected = Some((next, fresh));
        out.send(reply).await;
        Ok(Some(selected))
    }
}

// Server indices and stream IDs may change between episodes. Match by name
// and prefer the same quality/type when one host offers several streams.
fn matching_server(previous: &Value, options: &[Value]) -> Option<usize> {
    let name = display::field(previous, &["name", "label", "id"])?;
    options
        .iter()
        .enumerate()
        .filter(|(_, option)| {
            display::field(option, &["name", "label", "id"])
                .is_some_and(|candidate| candidate.eq_ignore_ascii_case(name))
        })
        .min_by_key(|(_, option)| {
            (
                option["quality"] != previous["quality"],
                option["type"] != previous["type"],
            )
        })
        .map(|(index, _)| index)
}

fn prepare(
    source: Value,
    selection: &watch::Selection<'_>,
    quality: Option<&str>,
) -> Result<Value, String> {
    let preferred = quality.filter(|value| !value.is_empty() && *value != "auto");
    // An iframe owns its own rendition picker. A concrete URL can only be
    // selected when the provider actually advertised it.
    let rendition = preferred.filter(|q| {
        source["qualities"].as_array().is_some_and(|variants| {
            variants
                .iter()
                .any(|v| v["quality"] == *q && v["url"].is_string())
        })
    });
    let mut stream = watch::prepare(source, selection, rendition)?;
    if stream["type"] == "hls"
        && let Some(requested) = preferred
    {
        // HLS qualities are discovered from the manifest in the native player.
        stream["requestedQuality"] = Value::String(requested.to_owned());
    }
    Ok(stream)
}

pub(super) async fn finish_playback(
    client: &ProviderClient,
    store: &Storage,
    selection: watch::Selection<'_>,
    cancel: &CancellationToken,
    launch: impl Future<Output = Result<(), String>>,
) -> Result<Reply, String> {
    launch.await?;
    if cancel.is_cancelled() {
        return Err("cancelled".into());
    }
    let warning = watch::record(store, client.id(), &selection)
        .err()
        .map(|_| "Không thể lưu lịch sử trên máy.".into());
    Ok(Reply::Finished { warning })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::cell::Cell;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    #[test]
    fn server_order_can_change_and_distinct_hosts_are_never_interchanged() {
        let selected = json!({"name":"DU","quality":"720p","type":"hls"});
        let fresh = [
            json!({"name":"HDX","quality":"720p"}),
            json!({"name":"DU","quality":"1080p"}),
            json!({"name":"du","quality":"720p","type":"hls"}),
        ];
        assert_eq!(matching_server(&selected, &fresh), Some(2));
        assert_eq!(matching_server(&selected, &fresh[..1]), None);
    }

    #[test]
    fn prefer_matching_urls_and_leave_iframe_renditions_under_provider_control() {
        let selection = watch::Selection {
            anime_id: "example",
            detail: &json!({}),
            episode: &json!({"id":"ep1","number":1}),
            server: &json!({"name":"HDX"}),
        };
        let source = json!({"url":"https://example.org/auto", "type":"hls", "quality":"HD", "qualities":[{"quality":"720p","url":"https://example.org/720"}]});
        let stream = prepare(source.clone(), &selection, Some("720p")).unwrap();
        assert_eq!(stream["url"], "https://example.org/720");
        let stream = prepare(source.clone(), &selection, Some("480p")).unwrap();
        assert_eq!(stream["requestedQuality"], "480p");
        assert_eq!(stream["url"], source["url"]);
        let stream = prepare(source.clone(), &selection, Some("auto")).unwrap();
        assert!(stream["requestedQuality"].is_null());
        assert_eq!(stream["url"], source["url"]);
        let iframe = json!({"url":"https://example.org/iframe", "type":"iframe", "quality":"HD"});
        let stream = prepare(iframe.clone(), &selection, Some("720p")).unwrap();
        assert_eq!(stream["quality"], "HD");
        assert_eq!(stream["url"], iframe["url"]);
        assert!(stream["requestedQuality"].is_null());
    }

    #[tokio::test]
    async fn playback_resolves_each_special_and_syncs_before_advancing_or_stopping() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let body = include_str!("../../../tests/fixtures/animetvn/modern-player.html")
            .replace("https://animetvn.gay", &base);
        let fixture = tokio::spawn(async move {
            while let Ok((mut socket, _)) = listener.accept().await {
                let mut buf = [0; 8192];
                assert!(socket.read(&mut buf).await.unwrap() > 0);
                let reply = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                socket.write_all(reply.as_bytes()).await.unwrap();
            }
        });
        for (auto, leave, fail_second, count) in [
            (false, false, false, 1),
            (true, true, false, 1),
            (true, false, false, 3),
            (true, false, true, 2),
        ] {
            let temp = tempfile::tempdir().unwrap();
            let store = Storage::new(temp.path().into());
            store.save_settings(&json!({
                "providerDomains":{"animetvn":base},"autoPlayNext":auto,"discordRpcEnabled":false
            })).unwrap();
            let mut state = State::new("animetvn", &store, &Default::default()).unwrap();
            let episodes = json!([
                {"id":"f101-title","providerId":101,"number":1.0,"title":"Tập 1"},
                {"id":"f102-title","providerId":102,"number":1.5,"title":"Tập 1.5"},
                {"id":"f103-title","providerId":103,"title":"OVA"}
            ]);
            let servers = state.client.servers("f101-title").await.unwrap();
            state.title = Some(Title {
                id: "123".into(),
                detail: json!({"title":"Example"}),
                episodes: episodes.clone(),
                selected: Some((0, servers)),
            });
            let (tx, mut rx) = mpsc::channel(8);
            let out = Output {
                id: 1,
                tx,
                ctx: egui::Context::default(),
                cancel: CancellationToken::new(),
            };
            let calls = Cell::new(0_usize);
            let back = std::sync::atomic::AtomicBool::new(false);
            let execute = play_sequence(
                &mut state,
                &store,
                &out,
                0,
                None,
                &back,
                async |stream, session| {
                    let index = calls.get();
                    assert_eq!(stream["episodeTitle"], episodes[index]["title"]);
                    assert_eq!(stream["serverName"], "#4-HYD");
                    if index > 0 {
                        assert_eq!(store.history()[0]["episodeId"], episodes[index - 1]["id"]);
                        let saved = session.as_ref().unwrap()["cookies"][0]["value"]
                            .as_str()
                            .unwrap();
                        assert_eq!(saved, format!(r#"["123|{}"]"#, 100 + index));
                    }
                    calls.set(index + 1);
                    back.store(leave, std::sync::atomic::Ordering::Relaxed);
                    if fail_second && index == 1 {
                        return Err("player_exit".to_owned());
                    }
                    Ok(())
                },
            );
            let reply = tokio::time::timeout(Duration::from_secs(10), execute)
                .await
                .unwrap()
                .unwrap();
            assert!(
                matches!(reply, Reply::Finished { warning } if warning.is_some() == fail_second)
            );
            assert_eq!(calls.get(), count);
            let completed = if fail_second { 1 } else { count };
            assert_eq!(
                store.history()[0]["episodeId"],
                episodes[completed - 1]["id"]
            );
            for index in 0..count {
                if index > 0 {
                    assert!(
                        matches!(rx.try_recv().unwrap().0.reply, Reply::NextEpisode {episode, selected: 0, ..} if episode == episodes[index]["id"])
                    );
                }
                assert!(matches!(rx.try_recv().unwrap().0.reply, Reply::Playing));
            }
            assert!(rx.try_recv().is_err());
            state.client.shutdown().await;
        }
        fixture.abort();
    }
}
