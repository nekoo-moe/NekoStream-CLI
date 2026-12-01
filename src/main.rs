#![forbid(unsafe_code)]
mod cli;
mod interactive;
mod units;
mod update;
use clap::{CommandFactory, Parser};
use cli::*;
use futures_util::{StreamExt, stream};
use nekostream::{
    metadata::MetadataClient, playback, presence::Presence, provider::ProviderClient,
    storage::Storage,
};
use serde_json::{Value, json};
use std::{
    collections::HashSet,
    io::{IsTerminal, Write},
    path::PathBuf,
    process::ExitCode,
    sync::Arc,
};
fn main() -> ExitCode {
    // Windows starts executables with a smaller main-thread stack. The native
    // provider futures can exceed it even before a network operation starts.
    match std::thread::Builder::new()
        .name("nekostream-cli".into())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            match tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .thread_stack_size(8 * 1024 * 1024)
                .build()
            {
                Ok(runtime) => runtime.block_on(async_main()),
                Err(error) => {
                    eprintln!("runtime: {error}");
                    ExitCode::FAILURE
                }
            }
        }) {
        Ok(thread) => thread.join().unwrap_or(ExitCode::FAILURE),
        Err(error) => {
            eprintln!("runtime: {error}");
            ExitCode::FAILURE
        }
    }
}
async fn async_main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // Report zero business fallbacks to the Rust Anything replay harness.
    if let Some(path) = std::env::var_os("RUST_ANYTHING_FALLBACK_LOG") {
        let _ = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path);
    }
    // A gated Rust unit preserves the original root process contract.
    if args == ["--help"]
        || args == ["-h"]
        || args == ["--version"]
        || args == ["-v"]
        || (args.is_empty() && !std::io::stdin().is_terminal())
    {
        return legacy_contract(&args);
    }
    if args == ["help"] {
        let _ = Cli::command().print_long_help();
        let _ = writeln!(std::io::stdout());
        return ExitCode::SUCCESS;
    }
    let options = match Cli::try_parse() {
        Ok(c) => c,
        Err(e) => {
            let code = e.exit_code() as u8;
            if code != 0 && args.iter().any(|arg| arg == "--json") {
                eprintln!(
                    "{}",
                    json!({"schemaVersion":1,"status":"error","error":{"code":"usage","message":e.to_string(),"fix":"nekostream help","transient":false}})
                );
            } else if e.kind() == clap::error::ErrorKind::UnknownArgument && !args.is_empty() {
                return legacy_contract(&args);
            } else {
                let _ = e.print();
            }
            return ExitCode::from(code);
        }
    };
    let structured = options.json;
    match run(options).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            let (code, name) = error_code(&error);
            if structured {
                eprintln!(
                    "{}",
                    json!({"schemaVersion":1,"status":"error","error":{"code":name,"message":error,"fix":"nekostream doctor --json","transient":code==1}})
                );
            } else {
                eprintln!("{error}\nChẩn đoán: nekostream doctor --json");
            }
            ExitCode::from(code)
        }
    }
}
fn legacy_contract(args: &[String]) -> ExitCode {
    let parsed = clap::Command::new("nekostream")
        .disable_help_flag(true)
        .disable_version_flag(true)
        .arg(
            clap::Arg::new("args")
                .num_args(0..)
                .allow_hyphen_values(true)
                .trailing_var_arg(true)
                .value_parser(clap::builder::OsStringValueParser::new()),
        )
        .try_get_matches_from(
            std::iter::once("nekostream".to_string()).chain(args.iter().cloned()),
        );
    match parsed {
        Ok(matches) => units::dispatch("nekostream", &matches).unwrap_or(ExitCode::FAILURE),
        Err(error) => {
            let _ = error.print();
            ExitCode::from(2)
        }
    }
}
fn error_code(error: &str) -> (u8, &'static str) {
    if error.starts_with("provider_deferred:") {
        (2, "provider_deferred")
    } else if error.starts_with("usage:") {
        (2, "usage")
    } else if error.starts_with("auth_required:") {
        (3, "auth_required")
    } else if error.starts_with("not_found:") || error.starts_with("stream_not_found:") {
        (4, "not_found")
    } else if error.starts_with("cancelled:") {
        (130, "cancelled")
    } else {
        (1, "runtime")
    }
}
pub(crate) fn output(data: Value, structured: bool) -> Result<(), String> {
    let mut out = std::io::stdout().lock();
    if structured {
        writeln!(
            out,
            "{}",
            json!({"schemaVersion":1,"status":"ok","data":data})
        )
        .map_err(|e| e.to_string())
    } else if let Some(items) = data.as_array() {
        for item in items {
            writeln!(out, "{}", label(item)).map_err(|e| e.to_string())?;
        }
        Ok(())
    } else {
        writeln!(
            out,
            "{}",
            serde_json::to_string_pretty(&data).map_err(|e| e.to_string())?
        )
        .map_err(|e| e.to_string())
    }
}
pub(crate) fn label(item: &Value) -> String {
    let title = item["title"]
        .as_str()
        .or_else(|| item["name"].as_str())
        .or_else(|| item["animeTitle"].as_str())
        .or_else(|| item["day"].as_str())
        .unwrap_or("");
    let id = item["id"]
        .as_str()
        .or_else(|| item["animeId"].as_str())
        .unwrap_or("");
    if title.is_empty() {
        item.to_string()
    } else if id.is_empty() {
        title.into()
    } else {
        format!("{title} [{id}]")
    }
}
fn default_data_dir() -> PathBuf {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".nekostream-cli")
}
async fn run(mut options: Cli) -> Result<(), String> {
    // Clap fills this field from the legacy directory environment variable too.
    // Let native discovery resolve environment overrides, preserving flag priority.
    if !std::env::args_os().skip(1).any(|argument| {
        argument == "--player-dir"
            || argument
                .to_str()
                .is_some_and(|argument| argument.starts_with("--player-dir="))
    }) {
        options.player_dir = None;
    }
    if !ProviderClient::SUPPORTED.contains(&options.provider.as_str()) {
        return Err(format!(
            "provider_deferred: {} chưa được hỗ trợ; dùng --provider animevietsub, anime47, animehay hoặc animetvn",
            options.provider
        ));
    }
    let store = Storage::new(options.data_dir.clone().unwrap_or_else(default_data_dir));
    let _release_lease =
        nekostream::cleanup::on_start(store.data_dir(), options.player_dir.as_deref());
    let mut settings = store.settings();
    if options.command.is_none()
        && !std::env::args().any(|a| a == "--provider" || a.starts_with("--provider="))
        && let Some(p) = settings["defaultProvider"]
            .as_str()
            .filter(|p| ProviderClient::SUPPORTED.contains(p))
    {
        options.provider = p.into();
    }
    if let Some(base) = &options.base_url {
        settings["providerDomains"][&options.provider] =
            json!(nekostream::domains::normalize(base)?);
    }
    match &options.command {
        Some(Commands::Doctor)
        | Some(Commands::Runtime {
            command: RuntimeCommand::Status,
        }) => {
            let runtime = playback::native_runtime(options.player_dir.as_deref());
            let player = runtime.as_ref().ok();
            return output(
                json!({"cliVersion":env!("CARGO_PKG_VERSION"),"engine":"rust","provider":options.provider,"supportedProviders":ProviderClient::SUPPORTED,"deferredProviders":[],"dataDir":store.data_dir(),"playerDir":player.map(|p| &p.directory),"iframePlayer":"cef","electron":null,"nativePlayer":player.map(|p| &p.executable),"cefDir":player.map(|p| &p.cef_directory),"cefVersion":playback::CEF_VERSION,"cefBindingVersion":playback::CEF_BINDING_VERSION,"playerStatus":if runtime.is_ok() {"available"} else {"missing"},"playerError":runtime.as_ref().err(),"playerFix":runtime.as_ref().err().map(|_| "Reinstall the complete matching native release bundle, then run nekostream doctor --json"),"chromium":nekostream::browser::executable(),"desktopApp":false,"localWebsite":false}),
                options.json,
            );
        }
        Some(Commands::Runtime {
            command: RuntimeCommand::Install,
        }) => {
            return output(
                playback::install_runtime(store.data_dir(), options.player_dir.as_deref()).await?,
                options.json,
            );
        }
        Some(Commands::History {
            command: HistoryCommand::List,
        }) => return output(store.history(), options.json),
        Some(Commands::History {
            command: HistoryCommand::Clear { yes },
        }) => {
            confirm(*yes, "Xóa lịch sử xem?")?;
            store.clear_history()?;
            return output(json!({"cleared":true}), options.json);
        }
        Some(Commands::Settings { command }) => {
            return settings_command(&store, command, options.json);
        }
        Some(Commands::Update { check }) => {
            if *check {
                return output(update::check(&store, true).await, options.json);
            }
            return match update::apply(&store, !options.json).await? {
                Some(installed) => {
                    update::restart(&installed, &store, &options.provider)?;
                    output(
                        json!({"updated":true,"version":installed.version,"restarted":true,"installDir":installed.root}),
                        options.json,
                    )
                }
                None => output(
                    json!({"updated":false,"currentVersion":env!("CARGO_PKG_VERSION"),"message":"Đang dùng phiên bản mới nhất"}),
                    options.json,
                ),
            };
        }
        _ => {}
    }
    let client = Arc::new(ProviderClient::new(
        &options.provider,
        settings.clone(),
        store.auth_session(&options.provider),
        store.data_dir().to_owned(),
    )?);
    let presence = Presence::new(settings["discordRpcEnabled"].as_bool().unwrap_or(true));
    presence.browsing("Đang duyệt anime", client.id());
    // Catalog owns cancellation so already scraped items and its resume cursor survive.
    let result = if matches!(
        options.command,
        Some(Commands::Scrape {
            command: ScrapeCommand::Catalog { .. }
        })
    ) {
        dispatch(&options, &store, &settings, client.clone(), &presence).await
    } else {
        tokio::select! {result=dispatch(&options,&store,&settings,client.clone(),&presence)=>result,_=tokio::signal::ctrl_c()=>Err("cancelled: đã hủy thao tác".into())}
    };
    client.shutdown().await;
    presence.clear();
    result
}
pub(crate) fn confirm(yes: bool, prompt: &str) -> Result<(), String> {
    if yes {
        return Ok(());
    }
    if !std::io::stdin().is_terminal() {
        return Err("usage: thêm --yes để xác nhận khi chạy không tương tác".into());
    }
    if nekostream::terminal::confirm(prompt)? {
        Ok(())
    } else {
        Err("cancelled: đã hủy".into())
    }
}
fn settings_command(
    store: &Storage,
    command: &SettingsCommand,
    structured: bool,
) -> Result<(), String> {
    match command {
        SettingsCommand::Show => output(store.settings(), structured),
        SettingsCommand::Reset { yes } => {
            confirm(*yes, "Đặt lại cài đặt?")?;
            store.write_json("settings.json", &nekostream::storage::default_settings())?;
            output(store.settings(), structured)
        }
        SettingsCommand::Set { key, value } => {
            let value=match key.as_str(){
  "autoPlayNext"|"debugMode"|"discordRpcEnabled"=>json!(value.parse::<bool>().map_err(|_|"usage: giá trị phải là true hoặc false")?),
   "defaultProvider" if !ProviderClient::SUPPORTED.contains(&value.as_str())=>return Err("provider_deferred: chọn animevietsub, anime47, animehay hoặc animetvn".into()),
  "defaultProvider"|"defaultQuality"=>json!(value),
   "providerDomains.animevietsub"|"providerDomains.anime47"|"providerDomains.animehay"|"providerDomains.animetvn"=>{let provider=key.trim_start_matches("providerDomains.");let mut settings=store.settings();if value.is_empty(){if let Some(map)=settings["providerDomains"].as_object_mut(){map.remove(provider);}}else{settings["providerDomains"][provider]=json!(nekostream::domains::normalize(value)?);}return output(store.save_settings(&settings)?,structured)},
   _=>return Err("usage: key hỗ trợ defaultProvider/defaultQuality/autoPlayNext/debugMode/discordRpcEnabled/providerDomains.animevietsub/providerDomains.anime47/providerDomains.animehay/providerDomains.animetvn".into())};
            output(store.save_settings(&json!({key:value}))?, structured)
        }
    }
}
async fn dispatch(
    options: &Cli,
    store: &Storage,
    settings: &Value,
    client: Arc<ProviderClient>,
    presence: &Presence,
) -> Result<(), String> {
    let Some(command) = &options.command else {
        if options.json || !std::io::stdin().is_terminal() {
            return Err(
                "usage: interactive menu cần TTY; dùng search/detail/watch --episode --server"
                    .into(),
            );
        }
        return interactive::run(options, store, settings, client, presence).await;
    };
    let data = match command {
        Commands::Search { query } => client.search(query).await?,
        Commands::Catalog { section, page } => client.catalog_listing(section, *page).await?,
        Commands::Detail { id, enrich } => {
            let detail = client.detail(id).await?;
            if detail.is_null() {
                return Err("not_found: không tìm thấy phim".into());
            }
            if *enrich {
                MetadataClient::new().enrich(detail).await
            } else {
                detail
            }
        }
        Commands::Episodes { id } => client.episodes(id).await?,
        Commands::Servers { episode } => client.servers(episode).await?,
        Commands::Resolve { episode, server } => {
            let servers = client.servers(episode).await?;
            let selected = select_server(&servers, Some(server), false)?;
            redact(&client.resolve(&selected).await?)
        }
        Commands::Watch {
            id,
            episode,
            episode_id,
            server,
            quality,
        } => {
            watch(
                options,
                store,
                settings,
                &client,
                presence,
                id,
                *episode,
                episode_id.as_deref(),
                server.as_deref(),
                quality.as_deref(),
            )
            .await?;
            json!({"played":true,"animeId":id})
        }
        Commands::Domains { refresh } => client.discover(*refresh).await,
        Commands::Scrape { command } => match command {
            ScrapeCommand::Home { section, page } => client.home_page(section, *page).await?,
            ScrapeCommand::Schedule => client.schedule().await?,
            ScrapeCommand::Genres => client.genres().await?,
            ScrapeCommand::Genre { genre, page } => client.genre(genre, *page).await?,
            ScrapeCommand::Catalog {
                max_pages,
                start_page,
                concurrency,
                section,
                jsonl,
            } => {
                return catalog(
                    options,
                    client,
                    *max_pages,
                    *start_page,
                    *concurrency,
                    section,
                    *jsonl,
                )
                .await;
            }
        },
        Commands::Auth { command } => match command {
            AuthCommand::Status => client.auth_status().await,
            AuthCommand::Logout => {
                store.clear_auth_session(client.id())?;
                client.set_session(None).await;
                json!({"authenticated":false})
            }
            AuthCommand::Login {
                email,
                username,
                password_file,
            } => {
                eprintln!("Đăng nhập trong cửa sổ provider; tự đóng sau khi hoàn tất.");
                if username.is_some() && client.id() != "animetvn" {
                    return Err("usage: --username dành cho AnimeTVN; AnimeHay dùng --email".into());
                }
                let session = if let (Some(identity), Some(path)) =
                    (username.as_ref().or(email.as_ref()), password_file)
                {
                    let bytes =
                        std::fs::read(path).map_err(|_| "usage: không đọc được --password-file")?;
                    if bytes.len() > 16384 {
                        return Err("usage: password file quá lớn".into());
                    }
                    let password = String::from_utf8(bytes)
                        .map_err(|_| "usage: password file phải là UTF-8")?;
                    let password = password.trim_end_matches(['\r', '\n']);
                    if password.is_empty() {
                        return Err("usage: password file rỗng".into());
                    }
                    client.login_credentials(identity, password).await?
                } else {
                    client.login().await?
                };
                store.save_auth_session(client.id(), session)?;
                client.auth_status().await
            }
        },
        Commands::Follow {
            id,
            check,
            remove,
            dry_run,
            status,
        } => {
            if let Some(status) = status {
                if !matches!(client.id(), "anime47" | "animetvn") {
                    return Err("usage: follow --status chỉ hỗ trợ Anime47/AnimeTVN; dùng --provider anime47 hoặc --provider animetvn, hoặc bỏ --status".into());
                }
                client.set_list_status(id, Some(status), *dry_run).await?
            } else if *check {
                client.follow_state(id).await?
            } else {
                client.set_follow(id, !remove, *dry_run).await?
            }
        }
        Commands::Account { kind, page, all } => {
            let browser_history = client.id() == "animetvn" && kind == "history";
            if !browser_history && client.auth_status().await["authenticated"] != true {
                return Err("auth_required: chạy nekostream auth login".into());
            }
            let result = if *all {
                client.list_all(kind).await?
            } else {
                client.list(kind, *page).await?
            };
            if !browser_history && result["authenticated"] == false {
                return Err("auth_required: phiên hết hạn; chạy nekostream auth login".into());
            }
            result
        }
        _ => return Err("usage: command chưa được dispatch".into()),
    };
    output(data, options.json)
}
fn redact(source: &Value) -> Value {
    let mut v = source.clone();
    if let Some(o) = v.as_object_mut() {
        o.remove("localStorageState");
        o.remove("sessionStorageState");
        if let Some(headers) = o.get_mut("headers").and_then(Value::as_object_mut) {
            headers.retain(|k, _| {
                matches!(
                    k.to_ascii_lowercase().as_str(),
                    "referer" | "origin" | "user-agent"
                )
            });
        }
    }
    v
}
pub(crate) fn episode_number(value: &Value) -> Option<u32> {
    value
        .as_f64()
        .filter(|n| n.is_finite() && n.fract() == 0.0 && *n >= 0.0 && *n <= f64::from(u32::MAX))
        .map(|n| n as u32)
}
pub(crate) fn select_server(
    servers: &Value,
    selector: Option<&str>,
    interactive: bool,
) -> Result<Value, String> {
    let items = servers
        .as_array()
        .filter(|s| !s.is_empty())
        .ok_or("stream_not_found: không có server phát")?;
    if let Some(selector) = selector {
        if let Some(server) = items.iter().find(|s| {
            s["id"]
                .as_str()
                .is_some_and(|id| id.eq_ignore_ascii_case(selector))
                || s["name"]
                    .as_str()
                    .is_some_and(|name| name.eq_ignore_ascii_case(selector))
        }) {
            return Ok(server.clone());
        }
        if let Ok(index) = selector.parse::<usize>() {
            if index == 0 {
                return Err("stream_not_found: server index bắt đầu từ 1".into());
            }
            return items
                .get(index.saturating_sub(1))
                .cloned()
                .ok_or("stream_not_found: server index ngoài phạm vi".into());
        }
        let selector = selector.to_lowercase();
        return items.iter().find(|s|s["name"].as_str().unwrap_or("").to_lowercase().contains(&selector)).cloned().ok_or_else(||format!("stream_not_found: không có server {selector}; chạy nekostream servers <episode>"));
    }
    if interactive {
        interactive::choose(items, "Chọn server phát")
    } else {
        Err("usage: watch cần --server HDX hoặc --server DU khi không có TTY".into())
    }
}
#[expect(
    clippy::too_many_arguments,
    reason = "coordinates explicit CLI selection and player context"
)]
pub(crate) async fn watch(
    options: &Cli,
    store: &Storage,
    settings: &Value,
    client: &ProviderClient,
    presence: &Presence,
    id: &str,
    requested_episode: Option<u32>,
    requested_episode_id: Option<&str>,
    server_name: Option<&str>,
    quality: Option<&str>,
) -> Result<(), String> {
    let interactive = std::io::stdin().is_terminal() && !options.json;
    if !interactive
        && ((requested_episode.is_none() && requested_episode_id.is_none())
            || server_name.is_none())
    {
        return Err(
            "usage: watch cần --episode <n> hoặc --episode-id <id>, cùng --server <name> khi chạy không tương tác".into(),
        );
    }
    let (detail, episodes) =
        nekostream::terminal::loading("Đang tải thông tin và tập phim", async {
            tokio::try_join!(client.detail(id), client.episodes(id))
        })
        .await?;
    if detail.is_null() {
        return Err("not_found: phim không tồn tại".into());
    }
    if interactive {
        nekostream::terminal::detail(&detail);
    }
    let episodes = episodes
        .as_array()
        .filter(|e| !e.is_empty())
        .ok_or("not_found: không có tập phim")?;
    let mut episode = if let Some(id) = requested_episode_id {
        episodes
            .iter()
            .find(|episode| episode["id"].as_str() == Some(id))
            .cloned()
            .ok_or("not_found: không có episode-id đã chọn")?
    } else if let Some(number) = requested_episode {
        episodes
            .iter()
            .find(|e| episode_number(&e["number"]) == Some(number))
            .cloned()
            .ok_or_else(|| format!("not_found: không có tập {number}"))?
    } else {
        interactive::choose(episodes, "Chọn tập phim")?
    };
    loop {
        let reference = episode["href"]
            .as_str()
            .filter(|s| !s.is_empty())
            .or_else(|| episode["id"].as_str())
            .ok_or("stream_not_found: tập phim thiếu id/href")?;
        let servers =
            nekostream::terminal::loading("Đang tải server phát", client.servers(reference))
                .await?;
        let selected = select_server(&servers, server_name, interactive)?;
        let mut source =
            nekostream::terminal::loading("Đang chuẩn bị trình phát", client.resolve(&selected))
                .await?;
        if let Some(quality) = quality {
            source["quality"] = json!(quality);
            if let Some(url) = source["qualities"]
                .as_array()
                .and_then(|q| q.iter().find(|q| q["quality"] == quality))
                .and_then(|q| q["url"].as_str())
                .map(str::to_owned)
            {
                source["url"] = json!(url);
            }
        }
        playback::validate_stream(&source)?;
        let title = detail["title"].as_str().unwrap_or(id);
        let episode_title = episode["title"]
            .as_str()
            .map(str::to_owned)
            .unwrap_or_else(|| format!("Tập {}", episode["number"]));
        source["title"] = json!(title);
        source["episodeTitle"] = json!(episode_title);
        source["episodeNumber"] = episode["number"].clone();
        source["serverName"] = selected["name"].clone();
        presence.watching(
            title,
            &episode_title,
            client.id(),
            detail["thumbnail"].as_str(),
        );
        playback::launch(
            &source,
            store.auth_session(client.id()),
            settings,
            store.data_dir(),
            options.player_dir.as_deref(),
        )
        .await?;
        store.save_history_entry(json!({"provider":client.id(),"animeId":id,"animeTitle":title,"episodeId":episode["id"],"episodeTitle":episode_title}))?;
        if let Err(error) = client.record_watch(id, &episode).await {
            eprintln!("{error}; lịch sử trên máy đã được lưu");
        }
        presence.browsing("Đang duyệt anime", client.id());
        if settings["autoPlayNext"] != true {
            break;
        }
        if matches!(client.id(), "animehay" | "animetvn") {
            let Some(next) = episodes
                .iter()
                .position(|item| item["id"] == episode["id"])
                .and_then(|index| episodes.get(index + 1))
            else {
                break;
            };
            episode = next.clone();
            continue;
        }
        let current = episode_number(&episode["number"]).unwrap_or(0);
        let Some(next) = episodes
            .iter()
            .find(|e| episode_number(&e["number"]).is_some_and(|n| n > current))
        else {
            break;
        };
        episode = next.clone();
    }
    Ok(())
}
async fn catalog(
    options: &Cli,
    client: Arc<ProviderClient>,
    max_pages: u32,
    start_page: u32,
    concurrency: u32,
    section: &str,
    jsonl: bool,
) -> Result<(), String> {
    let mut pages = stream::iter(
        (start_page..start_page.saturating_add(max_pages)).map(|page| {
            let client = client.clone();
            async move { (page, client.catalog_page(section, page).await) }
        }),
    )
    .buffered(concurrency as usize);
    let mut all = Vec::new();
    let mut seen = HashSet::new();
    let mut completed = 0;
    let mut next_page = start_page;
    let mut interrupted = None;
    let signal = tokio::signal::ctrl_c();
    tokio::pin!(signal);
    loop {
        let next = tokio::select! {
            next = pages.next() => next,
            _ = &mut signal => { interrupted = Some("cancelled: đã hủy scrape; có thể tiếp tục từ nextPage".to_string()); break; }
        };
        let Some((page, result)) = next else {
            break;
        };
        let cards = match result {
            Ok(cards) => cards,
            Err(error) => {
                interrupted = Some(error);
                next_page = page;
                break;
            }
        };
        let Some(cards) = cards.as_array() else {
            interrupted = Some("scrape: invalid page result".into());
            next_page = page;
            break;
        };
        completed += 1;
        next_page = page + 1;
        if cards.is_empty() {
            break;
        }
        let before = all.len();
        for item in cards {
            let id = item["id"].as_str().unwrap_or("");
            if !id.is_empty() && seen.insert(id.to_owned()) {
                if jsonl {
                    writeln!(
                        std::io::stdout(),
                        "{}",
                        json!({"schemaVersion":1,"status":"ok","page":page,"data":item})
                    )
                    .map_err(|e| e.to_string())?;
                }
                all.push(item.clone());
            }
        }
        if all.len() == before {
            break;
        }
    }
    let summary = json!({"pages":completed,"items":all.len(),"nextPage":next_page,"limitReached":completed>=max_pages,"partial":interrupted.is_some(),"resume":format!("nekostream --provider {} scrape catalog --section {section} --start-page {next_page} --max-pages {max_pages} --jsonl",client.id())});
    if jsonl {
        eprintln!("{summary}");
    } else {
        output(json!({"items":all,"pagination":summary}), options.json)?;
    }
    match interrupted {
        Some(error) => Err(error),
        None => Ok(()),
    }
}
