use crate::{
    cli::{Cli, SettingsCommand},
    confirm, label, settings_command, watch,
};
use nekostream::{
    presence::Presence,
    provider::ProviderClient,
    storage::Storage,
    terminal::{self, Choice},
};
use serde_json::Value;
use std::{io::IsTerminal, sync::Arc};

pub(crate) fn choose(items: &[Value], prompt: &str) -> Result<Value, String> {
    if items.is_empty() {
        return Err("not_found: danh sách trống".into());
    }
    let choices: Vec<Choice> = items
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let title = v["title"]
                .as_str()
                .or_else(|| v["name"].as_str())
                .or_else(|| v["animeTitle"].as_str())
                .or_else(|| v["day"].as_str())
                .map(str::to_owned)
                .unwrap_or_else(|| label(v));
            let summary = terminal::anime_summary(v);
            let meta = v["episodeTitle"]
                .as_str()
                .map(str::to_owned)
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| {
                    if summary.is_empty() {
                        format!("#{}", i + 1)
                    } else {
                        summary
                    }
                });
            Choice::new(title, meta, "")
        })
        .collect();
    items
        .get(terminal::select(prompt, &choices)?)
        .cloned()
        .ok_or_else(|| "cancelled: không có lựa chọn".into())
}
fn cancelled(error: &str) -> bool {
    error.starts_with("cancelled:")
}

fn cleanup_notice(store: &Storage) -> Result<(), String> {
    const VERSION: &str = env!("CARGO_PKG_VERSION");
    const MAX_RUNS: u32 = 5;
    let Some(run) = store.take_cleanup_notice(VERSION, MAX_RUNS).ok().flatten() else {
        return Ok(());
    };
    let saved = store
        .read_json("cleanup-report.json")
        .filter(|report| report["version"].as_str() == Some(VERSION));
    let mut lines = vec![format!("Thông báo sau cập nhật · lần {run}/{MAX_RUNS}")];
    if let Some(report) = saved {
        let removed = report["versionBytesRemoved"].as_u64().unwrap_or(0);
        let remaining = report["bytesRemaining"].as_u64().unwrap_or(0);
        let mb = |bytes: u64| bytes as f64 / 1_000_000.0;
        lines.push(format!(
            "Từ khi cập nhật đã thu hồi {:.1} MB. Dữ liệu hiện còn {:.1} MB (mục tiêu ≤120 MB).",
            mb(removed),
            mb(remaining)
        ));
        if remaining > nekostream::cleanup::storage::AUTO_CLEAN_LIMIT_BYTES {
            lines.push("Dung lượng vẫn vượt mục tiêu. Đóng các phiên NekoStream cũ để ứng dụng dọn lại khi mở lần sau.".into());
        }
        if report["blocked"] == true {
            lines.push(
                "Player đang mở hoặc chưa thể xác minh tiến trình; dọn cache sẽ thử lại sau khi đóng player."
                    .into(),
            );
        }
        if report["failures"].as_u64().unwrap_or(0) > 0 {
            lines.push(
                "Một số cache tạm chưa xóa được; NekoStream sẽ thử lại ở lần chạy sau.".into(),
            );
        }
    } else {
        lines.push(
            "NekoStream tự dọn profile Chromium tạm và cache có thể tạo lại khi khởi động.".into(),
        );
    }
    lines.extend([
        String::new(),
        "Đăng nhập, cookie, lịch sử và dữ liệu trang web được giữ lại.".into(),
        "Muốn kiểm tra hoặc dọn cache ngay: Cài đặt → Dung lượng & dọn dữ liệu cũ.".into(),
        "Thông báo này tự ẩn sau tối đa 5 lần mở menu phiên bản mới.".into(),
    ]);
    terminal::document("dọn dữ liệu sau cập nhật", &lines.join("\n"))
}

pub async fn run(
    options: &Cli,
    store: &Storage,
    initial: &Value,
    client: Arc<ProviderClient>,
    presence: &Presence,
) -> Result<(), String> {
    let mut settings = initial.clone();
    let mut client = client;
    // Finish a fresh check before entering the blocking terminal menu. A
    // background task cannot redraw that menu when the request completes.
    let update = terminal::loading("đang kiểm tra bản cập nhật…", async {
        Ok(crate::update::check(store, true).await)
    })
    .await?;
    let mut update_failed = update["checkFailed"] == true;
    let mut update_available = update["latestVersion"]
        .as_str()
        .filter(|_| update["available"] == true)
        .map(str::to_owned);
    let mut install_requested = if let Some(version) = &update_available {
        match terminal::select(
            &format!("Có bản cập nhật {version}"),
            &[
                Choice::new("Cập nhật ngay", "tải, xác minh và tự mở lại CLI", ""),
                Choice::new("Để sau", "tiếp tục dùng phiên bản hiện tại", ""),
            ],
        ) {
            Ok(index) => index == 0,
            Err(error) if cancelled(&error) => false,
            Err(error) => return Err(error),
        }
    } else {
        false
    };
    if std::io::stdin().is_terminal() && std::io::stdout().is_terminal() {
        cleanup_notice(store)?;
    }
    let mut restarted = false;
    loop {
        presence.browsing("Menu chính", client.id());
        let status = client.auth_status().await;
        let identity = if status["authenticated"] == true {
            status["userDisplayName"]
                .as_str()
                .or_else(|| status["username"].as_str())
                .unwrap_or("member")
        } else {
            "chưa đăng nhập"
        };
        let identity = update_available.as_ref().map_or_else(
            || {
                if update_failed {
                    format!("{identity} · Chưa kiểm tra được cập nhật")
                } else {
                    identity.to_owned()
                }
            },
            |version| format!("{identity} · Có bản cập nhật {version}"),
        );
        terminal::home(client.id(), &identity);
        let actions: Vec<_> = [
            ("Tìm anime", "tìm theo tên phim", "khám phá"),
            ("Đang thịnh hành", "nổi bật từ provider", "khám phá"),
            ("Mới cập nhật", "các tập vừa cập nhật", "khám phá"),
            ("Lịch chiếu", "lịch phát hành anime", "khám phá"),
            ("Theo thể loại", "khám phá theo sở thích", "khám phá"),
            ("Tài khoản", "đăng nhập và danh sách phim", "tài khoản"),
            ("Tiếp tục xem", "lịch sử xem trên máy", "hệ thống"),
            ("Cài đặt", "chất lượng, domain, Discord", "hệ thống"),
            (
                "Đổi provider",
                "AnimeVietsub · Anime47 · AnimeHay · AnimeTVN",
                "hệ thống",
            ),
            (
                "Toàn bộ anime",
                "danh mục đầy đủ, có phân trang",
                "danh mục",
            ),
            ("Sắp ra mắt", "các phim sắp chiếu", "danh mục"),
            ("Cập nhật", "kiểm tra, cài đặt và tự mở lại CLI", "ứng dụng"),
            ("Thoát", "đóng NekoStream", "ứng dụng"),
        ]
        .into_iter()
        .filter(|(title, _, _)| client.id() != "anime47" || *title != "Lịch chiếu")
        .filter(|(title, _, _)| client.id() != "animehay" || *title != "Sắp ra mắt")
        .map(|(title, description, section)| {
            if client.id() == "animehay" && title == "Đang thịnh hành" {
                (
                    "Điểm cao nhất",
                    "xếp theo điểm đánh giá của provider",
                    section,
                )
            } else {
                (title, description, section)
            }
        })
        .collect();
        let choices: Vec<_> = actions
            .iter()
            .map(|(title, description, section)| {
                let update_description = if *title == "Cập nhật" {
                    update_available
                        .as_ref()
                        .map(|version| format!("Có {version} · cài đặt và tự mở lại"))
                        .or_else(|| {
                            update_failed.then(|| "Không kiểm tra được · chọn để thử lại".into())
                        })
                } else {
                    None
                };
                Choice::new(
                    *title,
                    update_description.as_deref().unwrap_or(description),
                    *section,
                )
            })
            .collect();
        let action = if std::mem::take(&mut install_requested) {
            "Cập nhật"
        } else {
            match terminal::select("Trang chủ", &choices) {
                Ok(index) => actions[index].0,
                Err(error) => {
                    client.shutdown().await;
                    return if cancelled(&error) {
                        Ok(())
                    } else {
                        Err(error)
                    };
                }
            }
        };
        let result: Result<(), String> = async {
            match action {
                "Cập nhật" => {
                    match crate::update::apply(store, true).await? {
                        Some(installed) => {
                            client.shutdown().await;
                            presence.clear();
                            crate::update::restart(&installed, store, client.id())?;
                            restarted = true;
                        }
                        None => {
                            update_available = None;
                            update_failed = false;
                            terminal::document("Cập nhật", "Đang dùng phiên bản mới nhất")?;
                        }
                    }
                    Ok(())
                }
                "Tìm anime" => {
                    let query = terminal::text("nhập tên anime cần tìm")?;
                    if query.is_empty() {
                        return Ok(());
                    }
                    browse(
                        options,
                        store,
                        &settings,
                        &client,
                        presence,
                        terminal::loading("đang tìm anime…", client.search(&query)).await?,
                    )
                    .await
                }
                "Đang thịnh hành" if client.id() == "anime47" => {
                    browse_catalog(options, store, &settings, &client, presence, "trending").await
                }
                "Điểm cao nhất" => {
                    browse_catalog(options, store, &settings, &client, presence, "trending").await
                }
                "Mới cập nhật" if client.id() == "anime47" => {
                    browse_catalog(options, store, &settings, &client, presence, "latest").await
                }
                "Toàn bộ anime" => {
                    browse_catalog(options, store, &settings, &client, presence, "latest").await
                }
                "Sắp ra mắt" => {
                    browse_catalog(options, store, &settings, &client, presence, "upcoming").await
                }
                "Đang thịnh hành" => {
                    browse(
                        options,
                        store,
                        &settings,
                        &client,
                        presence,
                        terminal::loading("đang tải phim thịnh hành…", client.home("trending"))
                            .await?,
                    )
                    .await
                }
                "Mới cập nhật" => {
                    browse(
                        options,
                        store,
                        &settings,
                        &client,
                        presence,
                        terminal::loading("đang tải phim mới cập nhật…", client.home("latest"))
                            .await?,
                    )
                    .await
                }
                "Lịch chiếu" => {
                    let schedule =
                        terminal::loading("đang tải lịch chiếu…", client.schedule()).await?;
                    let day = choose(schedule.as_array().unwrap_or(&Vec::new()), "Chọn ngày")?;
                    browse(
                        options,
                        store,
                        &settings,
                        &client,
                        presence,
                        day["animes"].clone(),
                    )
                    .await
                }
                "Theo thể loại" => {
                    let genres = terminal::loading("đang tải thể loại…", client.genres()).await?;
                    let genre = choose(genres.as_array().unwrap_or(&Vec::new()), "Chọn thể loại")?;
                    browse(
                        options,
                        store,
                        &settings,
                        &client,
                        presence,
                        terminal::loading(
                            "đang tải danh sách phim…",
                            client.genre(genre["slug"].as_str().unwrap_or(""), 1),
                        )
                        .await?,
                    )
                    .await
                }
                "Tiếp tục xem" => {
                    let history = store.history();
                    let entries: Vec<_> = history
                        .as_array()
                        .cloned()
                        .unwrap_or_default()
                        .into_iter()
                        .filter(|v| v["provider"] == client.id())
                        .collect();
                    let item = choose(&entries, "Lịch sử xem")?;
                    let id = item["animeId"].as_str().unwrap_or("");
                    let episodes = client.episodes(id).await?;
                    let resume_number = episodes
                        .as_array()
                        .and_then(|items| items.iter().find(|e| e["id"] == item["episodeId"]))
                        .and_then(|e| crate::episode_number(&e["number"]));
                    let resume_id = item["episodeId"]
                        .as_str()
                        .filter(|_| matches!(client.id(), "animehay" | "animetvn"));
                    watch(
                        options,
                        store,
                        &settings,
                        &client,
                        presence,
                        id,
                        resume_number.filter(|_| resume_id.is_none()),
                        resume_id,
                        None,
                        None,
                    )
                    .await
                }
                "Tài khoản" => account(options, store, &settings, &client, presence).await,
                "Cài đặt" => {
                    if let Some(provider) = configure(store, &mut settings, client.id())? {
                        let next = ProviderClient::new(
                            &provider,
                            settings.clone(),
                            store.auth_session(&provider),
                            store.data_dir().to_owned(),
                        )?;
                        client.shutdown().await;
                        client = Arc::new(next);
                    }
                    Ok(())
                }
                "Đổi provider" => {
                    let providers = ProviderClient::SUPPORTED;
                    let choices = [
                        Choice::new("AnimeVietsub", "HDX · DU iframe", ""),
                        Choice::new("Anime47", "anime47.best", ""),
                        Choice::new("AnimeHay", "AHS · HY iframe", ""),
                        Choice::new("AnimeTVN", "metadata · kho phim · iframe", ""),
                    ];
                    let provider = providers[terminal::select("chọn provider", &choices)?];
                    if provider != client.id() {
                        let next = ProviderClient::new(
                            provider,
                            settings.clone(),
                            store.auth_session(provider),
                            store.data_dir().to_owned(),
                        )?;
                        client.shutdown().await;
                        client = Arc::new(next);
                    }
                    Ok(())
                }
                "Thoát" => Ok(()),
                _ => Ok(()),
            }
        }
        .await;
        if action == "Thoát" || restarted {
            client.shutdown().await;
            return Ok(());
        }
        if let Err(error) = result
            && !cancelled(&error)
        {
            let _ = terminal::document("Không hoàn tất thao tác", &error);
        }
    }
}
async fn browse(
    options: &Cli,
    store: &Storage,
    settings: &Value,
    client: &ProviderClient,
    presence: &Presence,
    items: Value,
) -> Result<(), String> {
    let items = items.as_array().ok_or("not_found: không có danh sách")?;
    loop {
        let item = match choose(items, "Chọn anime") {
            Ok(item) => item,
            Err(error) if cancelled(&error) => return Ok(()),
            Err(error) => return Err(error),
        };
        show_anime(options, store, settings, client, presence, &item).await?;
    }
}
async fn show_anime(
    options: &Cli,
    store: &Storage,
    settings: &Value,
    client: &ProviderClient,
    presence: &Presence,
    item: &Value,
) -> Result<(), String> {
    let id = item["id"]
        .as_str()
        .or_else(|| item["animeId"].as_str())
        .ok_or("not_found: anime thiếu id")?;
    let mut detail = terminal::loading("đang tải thông tin anime…", client.detail(id)).await?;
    let mut authenticated = client.auth_status().await["authenticated"] == true;
    let mut follow_state = None;
    if authenticated {
        match terminal::loading("đang đồng bộ danh sách provider…", client.follow_state(id)).await
        {
            Ok(state) => follow_state = Some(state),
            Err(error) if error.starts_with("auth_required:") => authenticated = false,
            Err(_) => {}
        }
    }
    loop {
        terminal::detail(&detail);
        let upcoming = detail["status"].as_str().is_some_and(|s| {
            matches!(
                s.to_ascii_lowercase().as_str(),
                "upcoming" | "not yet aired"
            )
        });
        let (choices, actions) =
            detail_actions(client.id(), upcoming, authenticated, follow_state.as_ref());
        let index = match terminal::select(
            if upcoming {
                "Phim sắp chiếu"
            } else {
                "Thông tin anime"
            },
            &choices,
        ) {
            Ok(index) => index,
            Err(error) if cancelled(&error) => return Ok(()),
            Err(error) => return Err(error),
        };
        match actions[index] {
            DetailAction::Watch => {
                watch(
                    options, store, settings, client, presence, id, None, None, None, None,
                )
                .await?
            }
            DetailAction::Info => terminal::document(
                detail["title"].as_str().unwrap_or("Thông tin anime"),
                &terminal::detail_text(&detail),
            )?,
            action @ (DetailAction::Follow(_) | DetailAction::Lists | DetailAction::Refresh) => {
                let result = async {
                    if !authenticated {
                        let session = client.login().await?;
                        store.save_auth_session(client.id(), session)?;
                        authenticated = true;
                    }
                    match action {
                        DetailAction::Follow(following) => {
                            terminal::loading(
                                "đang đồng bộ theo dõi lên provider…",
                                client.set_follow(id, following, false),
                            )
                            .await
                        }
                        DetailAction::Lists => provider_lists(client, id).await,
                        _ => {
                            terminal::loading(
                                "đang lấy trạng thái từ provider…",
                                client.follow_state(id),
                            )
                            .await
                        }
                    }
                }
                .await;
                match result {
                    Ok(state) => {
                        detail["following"] = state["following"].clone();
                        follow_state = Some(state);
                    }
                    Err(error) if cancelled(&error) => {}
                    Err(error) => {
                        // An unreadable remote state must never become a local
                        // success or prevent the user from continuing playback.
                        follow_state = None;
                        authenticated = !error.starts_with("auth_required:")
                            && client.auth_status().await["authenticated"] == true;
                        let _ = terminal::document("Không cập nhật được danh sách", &error);
                    }
                }
            }
            DetailAction::Back => return Ok(()),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DetailAction {
    Watch,
    Info,
    Lists,
    Follow(bool),
    Refresh,
    Back,
}

const ANIME47_LISTS: [(&str, &str); 6] = [
    ("favorite", "Yêu thích"),
    ("watching", "Đang xem"),
    ("completed", "Hoàn thành"),
    ("on_hold", "Tạm ngưng"),
    ("dropped", "Bỏ dở"),
    ("plan_to_watch", "Dự định xem"),
];

fn detail_actions(
    provider: &str,
    upcoming: bool,
    authenticated: bool,
    state: Option<&Value>,
) -> (Vec<Choice>, Vec<DetailAction>) {
    let mut rows = Vec::new();
    if !upcoming {
        rows.push((
            Choice::new("Xem phim", "chọn tập và server", ""),
            DetailAction::Watch,
        ));
    }
    rows.push((
        Choice::new(
            "Thông tin đầy đủ",
            "nội dung, studio, lịch phát, ngôn ngữ",
            "",
        ),
        DetailAction::Info,
    ));
    let account = if authenticated {
        format!("đồng bộ với tài khoản {provider}")
    } else {
        format!("đăng nhập {provider} để đồng bộ")
    };
    if matches!(provider, "anime47" | "animetvn") {
        let saved: Vec<_> = list_categories(provider)
            .iter()
            .filter(|(status, _)| {
                state.is_some_and(|s| {
                    s["listStatuses"]
                        .as_array()
                        .is_some_and(|items| items.iter().any(|item| item == status))
                })
            })
            .map(|(_, title)| *title)
            .collect();
        let description = if saved.is_empty() {
            account.clone()
        } else {
            saved.join(" · ")
        };
        rows.push((
            Choice::new("Thêm vào danh sách", description, ""),
            DetailAction::Lists,
        ));
        if state.is_some_and(|s| s["following"] == true) {
            rows.push((
                Choice::new(
                    "Bỏ theo dõi",
                    format!("xóa khỏi các danh sách trên {provider}"),
                    "",
                ),
                DetailAction::Follow(false),
            ));
        }
    } else if state.is_some() || !authenticated {
        let following = state.is_some_and(|s| s["following"] == true);
        rows.push((
            Choice::new(
                if following {
                    "Bỏ theo dõi"
                } else {
                    "Theo dõi"
                },
                &account,
                "",
            ),
            DetailAction::Follow(!following),
        ));
    }
    if authenticated {
        rows.push((
            Choice::new(
                "Đồng bộ lại từ provider",
                if state.is_some() {
                    "đọc thay đổi mới nhất trên website"
                } else {
                    "chưa đọc được trạng thái; chọn để thử lại"
                },
                "",
            ),
            DetailAction::Refresh,
        ));
    }
    rows.push((
        Choice::new("Quay lại danh sách", "", ""),
        DetailAction::Back,
    ));
    rows.into_iter().unzip()
}

fn list_categories(provider: &str) -> &'static [(&'static str, &'static str)] {
    if provider == "animetvn" {
        &[
            ("plan_to_watch", "Chưa xem"),
            ("watching", "Đang xem"),
            ("completed", "Đã xem"),
        ]
    } else {
        &ANIME47_LISTS
    }
}

async fn provider_lists(client: &ProviderClient, id: &str) -> Result<Value, String> {
    let name = if client.id() == "animetvn" {
        "AnimeTVN"
    } else {
        "Anime47"
    };
    let state = terminal::loading(
        &format!("đang lấy danh sách từ {name}…"),
        client.follow_state(id),
    )
    .await?;
    let saved = state["listStatuses"].as_array();
    let categories = list_categories(client.id());
    let mut choices: Vec<_> = categories
        .iter()
        .map(|(status, title)| {
            let exists = saved.is_some_and(|items| items.iter().any(|item| item == status));
            Choice::new(
                *title,
                if exists {
                    format!("đã có trên tài khoản {name}")
                } else {
                    format!("lưu vào nhóm này trên {name}")
                },
                "",
            )
        })
        .collect();
    if state["following"] == true {
        choices.push(Choice::new(
            "Bỏ theo dõi",
            format!("xóa khỏi mọi danh sách trên {name}"),
            "",
        ));
    }
    choices.push(Choice::new("Quay lại", "thông tin anime", ""));
    let selected = match terminal::select(&format!("Thêm vào danh sách · {name}"), &choices) {
        Ok(selected) => selected,
        Err(error) if cancelled(&error) => return Ok(state),
        Err(error) => return Err(error),
    };
    if let Some((status, _)) = categories.get(selected) {
        terminal::loading(
            &format!("đang thêm vào danh sách trên {name}…"),
            client.set_list_status(id, Some(status), false),
        )
        .await
    } else if choices[selected].title == "Bỏ theo dõi" {
        terminal::loading(
            &format!("đang bỏ theo dõi trên {name}…"),
            client.set_follow(id, false, false),
        )
        .await
    } else {
        Ok(state)
    }
}

async fn browse_catalog(
    options: &Cli,
    store: &Storage,
    settings: &Value,
    client: &ProviderClient,
    presence: &Presence,
    section: &str,
) -> Result<(), String> {
    let mut page = 1;
    loop {
        terminal::home(client.id(), "danh mục anime");
        let listing =
            terminal::loading("đang tải danh mục…", client.catalog_listing(section, page)).await?;
        let items = listing["items"]
            .as_array()
            .ok_or("scrape: danh mục không hợp lệ")?;
        let pagination = &listing["pagination"];
        let total_pages = pagination["totalPages"].as_u64();
        let total = pagination["totalItems"].as_u64();
        let title = if section == "upcoming" {
            "Sắp ra mắt"
        } else {
            "Danh mục"
        };
        let prompt = format!(
            "{title} · trang {page}{}{}",
            total_pages.map(|n| format!("/{n}")).unwrap_or_default(),
            total.map(|n| format!(" · {n} phim")).unwrap_or_default()
        );
        let mut choices: Vec<_> = items
            .iter()
            .map(|v| {
                Choice::new(
                    v["title"].as_str().unwrap_or("Anime"),
                    terminal::anime_summary(v),
                    "phim",
                )
            })
            .collect();
        if pagination["hasNextPage"] == true {
            choices.push(Choice::new(
                "Trang tiếp",
                format!("trang {}", page + 1),
                "điều hướng",
            ));
        }
        if page > 1 {
            choices.push(Choice::new(
                "Trang trước",
                format!("trang {}", page - 1),
                "điều hướng",
            ));
        }
        if total_pages.is_some_and(|n| n > 1) {
            choices.push(Choice::new("Đến trang", "nhập số trang", "điều hướng"));
        }
        choices.push(Choice::new("Quay lại", "menu chính", "điều hướng"));
        let selected = match terminal::select(&prompt, &choices) {
            Ok(index) => index,
            Err(error) if cancelled(&error) => return Ok(()),
            Err(error) => return Err(error),
        };
        if selected < items.len() {
            show_anime(options, store, settings, client, presence, &items[selected]).await?;
            continue;
        }
        match choices[selected].title.as_str() {
            "Trang tiếp" => page += 1,
            "Trang trước" => page -= 1,
            "Đến trang" => {
                let value = terminal::text("Số trang muốn mở")?;
                let requested = value
                    .parse::<u32>()
                    .ok()
                    .filter(|n| *n >= 1 && total_pages.is_none_or(|max| u64::from(*n) <= max));
                if let Some(requested) = requested {
                    page = requested;
                }
            }
            _ => return Ok(()),
        }
    }
}
async fn account(
    options: &Cli,
    store: &Storage,
    settings: &Value,
    client: &ProviderClient,
    presence: &Presence,
) -> Result<(), String> {
    let status = client.auth_status().await;
    if status["authenticated"] != true {
        confirm(false, &format!("Mở cửa sổ đăng nhập {}?", client.id()))?;
        let session = client.login().await?;
        store.save_auth_session(client.id(), session)?;
        return Ok(());
    }
    let actions = if client.id() == "animetvn" {
        vec![
            "Hộp phim",
            "Lịch sử trình duyệt",
            "Đang xem",
            "Đã xem",
            "Chưa xem",
            "Thông báo",
            "Đăng xuất",
            "Quay lại",
        ]
    } else if client.id() == "animehay" {
        vec![
            "Đang theo dõi",
            "Lịch sử provider",
            "Đang xem",
            "Thông báo",
            "Đăng xuất",
            "Quay lại",
        ]
    } else if client.id() == "anime47" {
        vec![
            "Hộp phim",
            "Lịch sử provider",
            "Đang xem",
            "Hoàn thành",
            "Tạm ngưng",
            "Bỏ dở",
            "Dự định xem",
            "Thông báo",
            "Đăng xuất",
            "Quay lại",
        ]
    } else {
        vec![
            "Hộp phim",
            "Lịch sử provider",
            "Đang theo dõi",
            "Thông báo",
            "Đăng xuất",
            "Quay lại",
        ]
    };
    let choices: Vec<_> = actions
        .iter()
        .map(|title| Choice::new(*title, "", ""))
        .collect();
    let action = actions[terminal::select(&format!("tài khoản {}", client.id()), &choices)?];
    if action == "Đăng xuất" {
        store.clear_auth_session(client.id())?;
        client.set_session(None).await;
        return Ok(());
    }
    if action == "Quay lại" {
        return Ok(());
    }
    let kind = match action {
        "Hộp phim" => "favorites",
        "Lịch sử provider" | "Lịch sử trình duyệt" => "history",
        "Đang theo dõi" => "following",
        "Đang xem" => "watching",
        "Hoàn thành" | "Đã xem" => "completed",
        "Tạm ngưng" => "on_hold",
        "Bỏ dở" => "dropped",
        "Dự định xem" | "Chưa xem" => "plan_to_watch",
        _ => "notifications",
    };
    if matches!(client.id(), "animehay" | "animetvn") {
        return browse_account(options, store, settings, client, presence, kind, action).await;
    }
    let value = terminal::loading("đang tải tài khoản…", client.list(kind, 1)).await?;
    if action == "Thông báo" {
        let text = serde_json::to_string_pretty(&value).map_err(|e| e.to_string())?;
        return terminal::document("Thông báo", &text);
    }
    browse(
        options,
        store,
        settings,
        client,
        presence,
        value["items"].clone(),
    )
    .await
}
async fn browse_account(
    options: &Cli,
    store: &Storage,
    settings: &Value,
    client: &ProviderClient,
    presence: &Presence,
    kind: &str,
    title: &str,
) -> Result<(), String> {
    let mut page = 1;
    loop {
        let listing = terminal::loading("đang tải tài khoản…", client.list(kind, page)).await?;
        let total_pages = listing["totalPages"].as_u64();
        let items: &[Value] = if kind == "notifications" {
            &[]
        } else {
            listing["items"]
                .as_array()
                .ok_or("scrape: danh sách tài khoản không hợp lệ")?
        };
        let prompt = format!(
            "{title} · trang {page}{}",
            total_pages.map(|n| format!("/{n}")).unwrap_or_default()
        );
        let mut choices: Vec<_> = items
            .iter()
            .map(|item| {
                let summary = item["episodeTitle"]
                    .as_str()
                    .filter(|s| !s.trim().is_empty())
                    .map(str::to_owned)
                    .unwrap_or_else(|| terminal::anime_summary(item));
                Choice::new(item["title"].as_str().unwrap_or("Anime"), summary, "phim")
            })
            .collect();
        if kind == "notifications" {
            choices.push(Choice::new("Đọc thông báo", "", "tài khoản"));
        }
        if listing["hasNextPage"] == true && (kind != "notifications" || page < 100) {
            choices.push(Choice::new(
                "Trang tiếp",
                format!("trang {}", page + 1),
                "điều hướng",
            ));
        }
        if page > 1 {
            choices.push(Choice::new(
                "Trang trước",
                format!("trang {}", page - 1),
                "điều hướng",
            ));
        }
        if total_pages.is_some_and(|n| n > 1) {
            choices.push(Choice::new("Đến trang", "nhập số trang", "điều hướng"));
        }
        choices.push(Choice::new("Quay lại", "menu chính", "điều hướng"));
        let selected = match terminal::select(&prompt, &choices) {
            Ok(index) => index,
            Err(error) if cancelled(&error) => return Ok(()),
            Err(error) => return Err(error),
        };
        if selected < items.len() {
            show_anime(options, store, settings, client, presence, &items[selected]).await?;
            continue;
        }
        match choices[selected].title.as_str() {
            "Đọc thông báo" => {
                let text = serde_json::to_string_pretty(&listing).map_err(|e| e.to_string())?;
                terminal::document(&prompt, &text)?;
            }
            "Trang tiếp" => page += 1,
            "Trang trước" => page -= 1,
            "Đến trang" => {
                let value = terminal::text("Số trang muốn mở")?;
                if let Some(requested) = value
                    .parse::<u32>()
                    .ok()
                    .filter(|n| *n >= 1 && total_pages.is_none_or(|max| u64::from(*n) <= max))
                {
                    page = requested;
                }
            }
            _ => return Ok(()),
        }
    }
}
fn configure(
    store: &Storage,
    settings: &mut Value,
    provider: &str,
) -> Result<Option<String>, String> {
    let actions = [
        "Chất lượng",
        "Tự phát tập tiếp",
        "Discord",
        "Debug player",
        "Domain provider",
        "Provider mặc định",
        "Dung lượng & dọn dữ liệu cũ",
        "Quay lại",
    ];
    let choices: Vec<_> = actions
        .iter()
        .map(|title| Choice::new(*title, "", ""))
        .collect();
    let action = actions[terminal::select("cài đặt hệ thống", &choices)?];
    let mut reload = None;
    let (key, value) = match action {
        "Dung lượng & dọn dữ liệu cũ" => {
            storage_cleanup(store)?;
            return Ok(None);
        }
        "Chất lượng" => {
            let qualities = ["1080p", "720p", "480p", "auto"];
            let choices: Vec<_> = qualities.iter().map(|q| Choice::new(*q, "", "")).collect();
            (
                "defaultQuality".to_owned(),
                qualities[terminal::select("chất lượng", &choices)?].to_owned(),
            )
        }
        "Tự phát tập tiếp" => (
            "autoPlayNext".into(),
            (!settings["autoPlayNext"].as_bool().unwrap_or(false)).to_string(),
        ),
        "Discord" => (
            "discordRpcEnabled".into(),
            (!settings["discordRpcEnabled"].as_bool().unwrap_or(true)).to_string(),
        ),
        "Debug player" => (
            "debugMode".into(),
            (!settings["debugMode"].as_bool().unwrap_or(false)).to_string(),
        ),
        "Domain provider" => {
            let domain = terminal::text("Domain HTTPS (để trống để xóa override)")?;
            reload = Some(provider.to_owned());
            (format!("providerDomains.{provider}"), domain)
        }
        "Provider mặc định" => {
            let providers = ProviderClient::SUPPORTED;
            let choices: Vec<_> = providers.iter().map(|p| Choice::new(*p, "", "")).collect();
            let provider = providers[terminal::select("provider mặc định", &choices)?].to_owned();
            reload = Some(provider.clone());
            ("defaultProvider".into(), provider)
        }
        _ => return Ok(None),
    };
    settings_command(store, &SettingsCommand::Set { key, value }, false)?;
    *settings = store.settings();
    Ok(reload)
}

fn storage_cleanup(store: &Storage) -> Result<(), String> {
    use nekostream::cleanup::storage;
    let report = storage::inspect(store.data_dir());
    let mut text = format!(
        "Dữ liệu: {}\nDung lượng dữ liệu: {:.1} MiB\nCó thể dọn: {:.1} MiB\n\nGiữ lại lịch sử, đăng nhập, cài đặt và dữ liệu trang web. Cache sẽ được tải lại khi cần.\nBản cài đặt hiện tại và bản dự phòng không nằm trong thao tác này.\n",
        store.data_dir().display(),
        report.total_bytes as f64 / 1048576.0,
        report.reclaimable_bytes as f64 / 1048576.0,
    );
    if report.blocked {
        text.push_str("\nĐang dùng player hoặc chưa kiểm tra được tiến trình. Hãy đóng player rồi kiểm tra lại.");
    } else {
        for path in &report.candidates {
            text.push_str(&format!(
                "\n• {}",
                path.strip_prefix(store.data_dir())
                    .unwrap_or(path)
                    .display()
            ));
        }
    }
    terminal::document("dung lượng & dữ liệu cũ", &text)?;
    if !report.blocked
        && !report.candidates.is_empty()
        && terminal::confirm("Dọn cache và profile tạm đã liệt kê?")?
    {
        match storage::clean(store.data_dir()) {
            Ok(bytes) => terminal::document(
                "dọn dữ liệu",
                &format!("Đã thu hồi {:.1} MiB.", bytes as f64 / 1048576.0),
            )?,
            Err(error) => terminal::document("dọn dữ liệu", &error)?,
        }
    }
    Ok(())
}

#[cfg(test)]
mod follow_menu_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn list_action_is_available_before_login_and_for_upcoming_anime() {
        let (choices, actions) = detail_actions("anime47", true, false, None);
        assert!(!actions.contains(&DetailAction::Watch));
        assert!(actions.contains(&DetailAction::Lists));
        assert!(!actions.contains(&DetailAction::Follow(false)));
        assert!(
            choices
                .iter()
                .any(|choice| choice.title == "Thêm vào danh sách"
                    && choice.description.contains("đăng nhập"))
        );
        assert_eq!(ANIME47_LISTS.len(), 6);
        assert_eq!(ANIME47_LISTS[0], ("favorite", "Yêu thích"));
        assert_eq!(ANIME47_LISTS[5], ("plan_to_watch", "Dự định xem"));
    }

    #[test]
    fn provider_state_controls_follow_and_remove_actions() {
        for provider in ["animevietsub", "animehay"] {
            let (_, actions) = detail_actions(provider, false, false, None);
            assert!(actions.contains(&DetailAction::Follow(true)));
            for following in [false, true] {
                let (choices, actions) =
                    detail_actions(provider, false, true, Some(&json!({"following":following})));
                assert!(actions.contains(&DetailAction::Follow(!following)));
                assert!(!actions.contains(&DetailAction::Follow(following)));
                assert!(choices.iter().any(|choice| choice.title
                    == if following {
                        "Bỏ theo dõi"
                    } else {
                        "Theo dõi"
                    }));
                assert!(actions.contains(&DetailAction::Refresh));
            }
            // A failed remote read is unknown, never implicitly unfollowed.
            let (_, actions) = detail_actions(provider, false, true, None);
            assert!(actions.contains(&DetailAction::Refresh));
            assert!(!actions.contains(&DetailAction::Follow(true)));
            assert!(!actions.contains(&DetailAction::Follow(false)));
        }
    }

    #[test]
    fn anime47_menu_exposes_server_categories_and_unfollow() {
        let state = json!({"following":true,"listStatuses":["favorite","plan_to_watch"]});
        let (choices, actions) = detail_actions("anime47", false, true, Some(&state));
        let lists = choices
            .iter()
            .find(|choice| choice.title == "Thêm vào danh sách")
            .unwrap();
        assert_eq!(lists.description, "Yêu thích · Dự định xem");
        assert!(actions.contains(&DetailAction::Follow(false)));
        assert!(actions.contains(&DetailAction::Lists));
        let (_, actions) = detail_actions(
            "anime47",
            false,
            true,
            Some(&json!({"following":false,"listStatuses":[]})),
        );
        assert!(!actions.contains(&DetailAction::Follow(false)));
    }
}
