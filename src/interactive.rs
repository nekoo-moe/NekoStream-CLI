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
use std::sync::Arc;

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
                "AnimeVietsub · Anime47 · AnimeHay",
                "hệ thống",
            ),
            (
                "Toàn bộ anime",
                "danh mục đầy đủ, có phân trang",
                "khám phá",
            ),
            ("Sắp ra mắt", "các phim sắp chiếu", "khám phá"),
            ("Cập nhật", "kiểm tra, cài đặt và tự mở lại CLI", "hệ thống"),
            ("Thoát", "hẹn gặp lại ~ meow", "hệ thống"),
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
            match terminal::select("trang chủ", &choices) {
                Ok(index) => actions[index].0,
                Err(_) => {
                    client.shutdown().await;
                    return Ok(());
                }
            }
        };
        let result: Result<(), String> = async {
            match action {
                "Cập nhật" => {
                    match terminal::loading(
                        "đang tải và xác minh bản cập nhật…",
                        crate::update::apply(store),
                    )
                    .await?
                    {
                        Some(installed) => {
                            client.shutdown().await;
                            presence.clear();
                            crate::update::restart(&installed, store, client.id())?;
                            restarted = true;
                        }
                        None => {
                            update_available = None;
                            update_failed = false;
                            terminal::notice("Đang dùng phiên bản mới nhất");
                            let _ = terminal::text("Enter để trở lại menu");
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
                        .filter(|_| client.id() == "animehay");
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
            terminal::notice(&error);
            let _ = terminal::text("Enter để trở lại menu");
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
    loop {
        terminal::detail(&detail);
        let upcoming = detail["status"].as_str().is_some_and(|s| {
            matches!(
                s.to_ascii_lowercase().as_str(),
                "upcoming" | "not yet aired"
            )
        });
        let mut choices = Vec::new();
        if !upcoming {
            choices.push(Choice::new("Xem phim", "chọn tập và server", ""));
        }
        choices.push(Choice::new(
            "Thông tin đầy đủ",
            "nội dung, studio, lịch phát, ngôn ngữ",
            "",
        ));
        if client.id() == "animehay" && client.auth_status().await["authenticated"] == true {
            choices.push(Choice::new(
                if detail["following"] == true {
                    "Bỏ theo dõi"
                } else {
                    "Theo dõi"
                },
                "đồng bộ với tài khoản AnimeHay",
                "",
            ));
        }
        choices.push(Choice::new("Quay lại danh sách", "", ""));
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
        match choices[index].title.as_str() {
            "Xem phim" => {
                watch(
                    options, store, settings, client, presence, id, None, None, None, None,
                )
                .await?
            }
            "Thông tin đầy đủ" => terminal::document(
                detail["title"].as_str().unwrap_or("Thông tin anime"),
                &terminal::detail_text(&detail),
            )?,
            "Theo dõi" | "Bỏ theo dõi" => {
                let state = terminal::loading(
                    "đang đồng bộ theo dõi…",
                    client.set_follow(id, detail["following"] != true, false),
                )
                .await?;
                detail["following"] = state["following"].clone();
            }
            _ => return Ok(()),
        }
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
    let actions = if client.id() == "animehay" {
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
        "Lịch sử provider" => "history",
        "Đang theo dõi" => "following",
        "Đang xem" => "watching",
        "Hoàn thành" => "completed",
        "Dự định xem" => "plan_to_watch",
        _ => "notifications",
    };
    if client.id() == "animehay" {
        return browse_account(options, store, settings, client, presence, kind, action).await;
    }
    let value = terminal::loading("đang tải tài khoản…", client.list(kind, 1)).await?;
    if action == "Thông báo" {
        terminal::notice(&serde_json::to_string_pretty(&value).map_err(|e| e.to_string())?);
        terminal::text("Enter để trở lại menu")?;
        return Ok(());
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
            terminal::notice(&serde_json::to_string_pretty(&listing).map_err(|e| e.to_string())?);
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
        "Quay lại",
    ];
    let choices: Vec<_> = actions
        .iter()
        .map(|title| Choice::new(*title, "", ""))
        .collect();
    let action = actions[terminal::select("cài đặt hệ thống", &choices)?];
    let mut reload = None;
    let (key, value) = match action {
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
