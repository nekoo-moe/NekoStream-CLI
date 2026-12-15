//! One provider per worker. Listings may overlap while selection and playback stay serial.
pub(crate) mod display;
mod playback_flow;
#[cfg(test)]
use playback_flow::finish_playback;
#[cfg(test)]
mod tests;

use crate::{
    explorer,
    library::{self, FollowOp},
    login, movie,
    protocol::*,
    utilities,
};
use eframe::egui;
use nekostream::{playback, provider::ProviderClient, storage::Storage, watch};
use serde_json::Value;
use std::{cell::RefCell, rc::Rc, thread, time::Duration};
use tokio::{
    sync::mpsc,
    task::{JoinSet, LocalSet},
};
use tokio_util::sync::CancellationToken;

pub(crate) type Origins = std::collections::HashMap<String, String>;
const STACK: usize = 8 * 1024 * 1024;
type Job = (Request, CancellationToken);
type Response = (Event, CancellationToken);

pub struct Worker {
    jobs: Option<mpsc::Sender<Job>>,
    events: RefCell<mpsc::Receiver<Response>>,
    batch: RefCell<CancellationToken>,
    thread: Option<thread::JoinHandle<()>>,
}

impl Worker {
    pub fn start(ctx: egui::Context, store: Storage) -> Self {
        Self::with_origins(ctx, store, Origins::new())
    }
    pub fn with_origins(ctx: egui::Context, store: Storage, origins: Origins) -> Self {
        let (jobs, rx) = mpsc::channel(24);
        let (tx, events) = mpsc::channel(24);
        let thread = thread::Builder::new()
            .name("nekostream-provider".into())
            .stack_size(STACK)
            .spawn(move || {
                let runtime = tokio::runtime::Builder::new_multi_thread()
                    .worker_threads(2)
                    .thread_stack_size(STACK)
                    .enable_all()
                    .build()
                    .expect("Tokio runtime");
                runtime.block_on(run(rx, tx, ctx, store, origins));
            })
            .expect("provider thread");
        Self {
            jobs: Some(jobs),
            events: RefCell::new(events),
            batch: RefCell::new(CancellationToken::new()),
            thread: Some(thread),
        }
    }

    pub fn submit(&self, request: Request) -> Result<(), String> {
        self.jobs
            .as_ref()
            .unwrap()
            .try_send((request, self.batch.borrow().clone()))
            .map_err(|e| match e {
                mpsc::error::TrySendError::Full(_) => "Đang bận. Thử lại sau.".into(),
                mpsc::error::TrySendError::Closed(_) => "Dịch vụ đã dừng. Mở lại ứng dụng.".into(),
            })
    }

    pub fn poll(&self) -> Option<Event> {
        let mut events = self.events.borrow_mut();
        while let Ok((event, batch)) = events.try_recv() {
            if !batch.is_cancelled() {
                return Some(event);
            }
        }
        None
    }

    pub fn cancel(&self) {
        self.batch.replace(CancellationToken::new()).cancel();
        while self.poll().is_some() {}
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.cancel();
        self.jobs.take();
        self.events.get_mut().close();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[derive(Clone)]
struct Output {
    id: u64,
    tx: mpsc::Sender<Response>,
    ctx: egui::Context,
    cancel: CancellationToken,
}

impl Output {
    async fn send(&self, reply: Reply) {
        let event = Event { id: self.id, reply };
        if self.tx.send((event, self.cancel.clone())).await.is_ok() {
            self.ctx.request_repaint();
        }
    }
}

async fn shutdown(active: &mut Option<State>) {
    if let Some(mut state) = active.take() {
        state.tasks.shutdown().await;
        state.client.shutdown().await;
    }
}

async fn run(
    rx: mpsc::Receiver<Job>,
    tx: mpsc::Sender<Response>,
    ctx: egui::Context,
    store: Storage,
    origins: Origins,
) {
    LocalSet::new()
        .run_until(process(rx, tx, ctx, store, origins))
        .await;
}

async fn process(
    mut rx: mpsc::Receiver<Job>,
    tx: mpsc::Sender<Response>,
    ctx: egui::Context,
    store: Storage,
    origins: Origins,
) {
    let mut active: Option<State> = None;
    while let Some((mut request, cancel)) = rx.recv().await {
        if cancel.is_cancelled() {
            continue;
        }
        if matches!(request.action, Action::Restart) {
            shutdown(&mut active).await;
            request.action = Action::Bootstrap;
        }
        let session_changed = matches!(
            request.action,
            Action::Detail(_)
                | Action::Bootstrap
                | Action::Profile
                | Action::Logout
                | Action::Follow(..)
                | Action::Library { .. }
                | Action::Tool(utilities::Tool::Query(_))
                | Action::Resolve(_)
        ) && active
            .as_ref()
            .is_some_and(|s| s.client.id() == request.provider && s.session_changed(&store));
        if session_changed
            || active
                .as_ref()
                .is_some_and(|s| s.client.id() != request.provider)
        {
            shutdown(&mut active).await;
        }
        let out = Output {
            id: request.id,
            tx: tx.clone(),
            ctx: ctx.clone(),
            cancel: cancel.clone(),
        };
        if session_changed {
            // The CLI replaced our credentials. Reissue the title and any
            // listings we just cancelled through the same path as login.
            out.send(Reply::AuthChanged).await;
            continue;
        }
        #[cfg(feature = "demo")]
        if !cfg!(test) {
            out.send(crate::demo::reply(&request.provider, request.action))
                .await;
            continue;
        }
        let auth = matches!(
            request.action,
            Action::Login | Action::LoginFile(_) | Action::Logout
        );
        if auth && let Some(state) = &mut active {
            state.tasks.shutdown().await;
        }
        // CLI watch starts with a fresh client. AnimeVietsub remembers
        // failed HTTP origins and reuses a single Chromium tab queue. Don't
        // carry those failures from browsing into watch or a manual retry.
        // Leave the client alone while a listing is still using it.
        if matches!(request.action, Action::Detail(_))
            && request.provider == "animevietsub"
            && let Some(state) = &mut active
        {
            while state.tasks.try_join_next().is_some() {}
            if state.tasks.is_empty() {
                shutdown(&mut active).await;
            }
        }
        let operation = async {
            if active.is_none() {
                match State::new(&request.provider, &store, &origins) {
                    Ok(state) => active = Some(state),
                    Err(e) => {
                        out.send(error(&request.action, &e)).await;
                        return;
                    }
                }
            }
            let state = active.as_mut().unwrap();
            while state.tasks.try_join_next().is_some() {}
            if matches!(&request.action,Action::Library{kind,..} if kind=="history")
                || matches!(request.action, Action::Detail(_))
            {
                state.refresh_browser_history(&store).await;
            }
            if matches!(
                request.action,
                Action::Catalog(..)
                    | Action::Search(_)
                    | Action::Profile
                    | Action::Library { .. }
                    | Action::Follow(_, FollowOp::Check)
                    | Action::Discover(_)
                    | Action::Enrich
            ) {
                state.read(request.action, out, &store);
                return;
            }
            let reply = state
                .dispatch(&request.action, &store, &out)
                .await
                .unwrap_or_else(|e| error(&request.action, &e));
            if matches!(
                request.action,
                Action::Follow(..) | Action::Tool(utilities::Tool::Query(_))
            ) && state.session_changed(&store)
            {
                out.send(Reply::AuthChanged).await;
            } else {
                out.send(reply).await;
            }
        };
        tokio::select! {
            biased;
            _ = cancel.cancelled() => {},
            () = Box::pin(operation) => {}
        }
        // Login may have mutated the browser even when cancelled or saving failed.
        if auth {
            shutdown(&mut active).await;
        }
    }
    shutdown(&mut active).await;
}

fn error(action: &Action, raw: &str) -> Reply {
    let login_required = raw.starts_with("auth_required:");
    let message = if login_required && matches!(action, Action::Profile) {
        "Phiên đăng nhập đã hết hạn. Vui lòng đăng nhập lại."
    } else if login_required {
        "Đăng nhập để tiếp tục."
    } else if raw == "profile_unavailable" {
        "Chưa thể xác minh hồ sơ. Đang dùng thông tin đã lưu."
    } else if raw == "missing_player" {
        "Thiếu trình phát. Cài gói NekoStream Desktop đầy đủ kèm CEF."
    } else if raw == "export_io" {
        "Không thể ghi tệp danh mục. Kiểm tra dung lượng và quyền ghi thư mục dữ liệu."
    } else if raw == "invalid_login_file" {
        "Không đọc được tệp mật khẩu. Chọn tệp UTF-8 có nội dung và tối đa 16 KiB."
    } else if raw == "session_write" {
        "Không thể lưu thay đổi tài khoản trên máy."
    } else if raw == "session_changed" {
        "Phiên đăng nhập đã thay đổi. Đóng và mở lại thông tin phim."
    } else if raw.contains("quá thời gian") || raw.contains("timed out") {
        "Nguồn phim phản hồi quá chậm. Thử lại hoặc đổi nguồn."
    } else {
        match action {
            Action::Login => "Không thể đăng nhập. Kiểm tra Chromium hoặc đặt NEKOSTREAM_CHROMIUM.",
            Action::LoginFile(_) => "Đăng nhập thất bại. Kiểm tra tài khoản và tệp mật khẩu.",
            Action::Play(..) => "Không thể phát. Thử lại hoặc chọn máy chủ khác.",
            Action::Resolve(_) => "Không thể kiểm tra luồng phát. Hãy thử máy chủ khác.",
            Action::Follow(_, FollowOp::Check) => "Chưa kiểm tra được trạng thái theo dõi.",
            Action::Follow(..) => {
                "Chưa xác nhận được thay đổi. Kiểm tra lại trạng thái trên nguồn phim."
            }
            Action::Tool(utilities::Tool::Query(_)) => {
                "Không truy vấn được. Kiểm tra ID, máy chủ, đăng nhập và kết nối."
            }
            Action::ClearHistory => "Không thể xóa lịch sử trên máy.",
            Action::Servers(_) => "Không tải được máy chủ. Hãy chọn lại tập.",
            _ => "Không tải được dữ liệu. Kiểm tra kết nối rồi thử lại.",
        }
    };
    Reply::Error {
        message: message.into(),
        login_required,
    }
}

struct State {
    client: Rc<ProviderClient>,
    session: Option<Value>,
    tasks: JoinSet<()>,
    reads: [Option<CancellationToken>; 8],
    presence: nekostream::presence::Presence,
    title: Option<Title>,
}

struct Title {
    id: String,
    detail: Value,
    episodes: Value,
    selected: Option<(usize, Value)>,
}

impl State {
    fn new(provider: &str, store: &Storage, origins: &Origins) -> Result<Self, String> {
        let session = store.auth_session(provider);
        let mut settings = store.settings();
        if let Some(url) = origins.get(provider) {
            settings["providerDomains"][provider] = Value::String(url.clone());
        }
        let client = ProviderClient::new(
            provider,
            settings.clone(),
            session.clone(),
            store.data_dir().to_owned(),
        )?;
        Ok(Self {
            presence: playback_flow::desktop_presence(provider, &settings),
            client: Rc::new(client),
            session,
            tasks: JoinSet::new(),
            reads: Default::default(),
            title: None,
        })
    }

    fn session_changed(&self, store: &Storage) -> bool {
        !same_session(
            self.client.id(),
            &self.session,
            &store.auth_session(self.client.id()),
        )
    }

    // The CLI can update AnimeTVN's browser history without replacing the login.
    // Reload that data before listing it or starting another selection.
    async fn refresh_browser_history(&mut self, store: &Storage) {
        if self.client.id() != "animetvn" {
            return;
        }
        let saved = store.auth_session("animetvn");
        if self.session != saved && same_session("animetvn", &self.session, &saved) {
            self.client.set_session(saved.clone()).await;
            self.session = saved;
        }
    }

    fn read(&mut self, action: Action, mut out: Output, store: &Storage) {
        // Page one of each feed has an independent destination. Search and
        // later catalog pages replace the same results panel.
        let slot = match action {
            Action::Catalog(Listing::Trending, 1) => 0,
            Action::Catalog(Listing::Latest, 1) => 1,
            Action::Profile => 3,
            Action::Library { .. } => 4,
            Action::Follow(..) => 5,
            Action::Discover(_) => 6,
            Action::Enrich => 7,
            _ => 2,
        };
        out.cancel = out.cancel.child_token();
        if let Some(old) = self.reads[slot].replace(out.cancel.clone()) {
            old.cancel();
        }
        let client = self.client.clone();
        let check_session = matches!(
            action,
            Action::Profile | Action::Library { .. } | Action::Follow(..)
        );
        let session = check_session.then(|| self.session.clone());
        let store = store.clone();
        let detail = matches!(action, Action::Enrich)
            .then(|| self.title.as_ref().map(|t| t.detail.clone()))
            .flatten();
        self.tasks.spawn_local(async move {
            let operation = async {
                let result = match &action {
                    Action::Discover(q) => explorer::run(&client, q, &store)
                        .await
                        .map(Reply::Discovered),
                    Action::Enrich => match detail {
                        Some(d) => Ok(Reply::Enriched(movie::enrich(d).await)),
                        None => Err("stale".into()),
                    },
                    Action::Library { kind, page, all } => {
                        library::load(&client, kind, *page, *all)
                            .await
                            .map(Reply::Library)
                    }
                    Action::Follow(id, op) => {
                        library::follow(&client, id, op).await.map(Reply::Follow)
                    }
                    Action::Catalog(listing, page) => {
                        let kind = match listing {
                            Listing::Trending => "trending",
                            Listing::Latest => "latest",
                        };
                        client
                            .catalog_listing(kind, *page)
                            .await
                            .and_then(|data| display::page(&data, true))
                    }
                    Action::Profile => match tokio::time::timeout(
                        Duration::from_secs(22),
                        client.account_profile(),
                    )
                    .await
                    {
                        Ok(Ok(user)) => Ok(Reply::Profile(display::profile(
                            &user,
                            &client.base_url().await,
                        ))),
                        Ok(Err(e)) => Err(e),
                        Err(_) => Err("profile_unavailable".into()),
                    },
                    Action::Search(query) => client
                        .search(query.trim())
                        .await
                        .and_then(|data| display::page(&data, false)),
                    _ => unreachable!(),
                };
                // The CLI can sign out or switch accounts during a slow request.
                if let Some(session) = session
                    && !same_session(client.id(), &session, &store.auth_session(client.id()))
                {
                    out.send(Reply::AuthChanged).await;
                } else {
                    out.send(result.unwrap_or_else(|e| error(&action, &e)))
                        .await;
                }
            };
            tokio::select! {
                biased;
                _ = out.cancel.cancelled()=>{},
                () = Box::pin(operation)=>{},
            }
        });
    }

    async fn dispatch(
        &mut self,
        action: &Action,
        store: &Storage,
        out: &Output,
    ) -> Result<Reply, String> {
        let client = &self.client;
        let provider = client.id();
        match action {
            Action::Bootstrap => {
                // Only AnimeVietsub and Anime47 check saved logins locally.
                // AnimeTVN also saves history for guests without a login.
                let saved = self.session.as_ref().filter(|s| s["authConfirmed"] == true);
                let expired = saved.is_some()
                    && matches!(provider, "animevietsub" | "anime47")
                    && client.auth_status().await["authenticated"] != true;
                let account = saved.filter(|_| !expired).map(|s| {
                    display::field(s, &["userDisplayName", "username"])
                        .unwrap_or("Đã đăng nhập")
                        .chars()
                        .take(80)
                        .collect()
                });
                let all_history = display::all_history(&store.history());
                Ok(Reply::Ready {
                    account,
                    expired,
                    history: all_history
                        .iter()
                        .filter(|(p, _)| p == provider)
                        .map(|(_, h)| h.clone())
                        .collect(),
                    all_history,
                    player_available: playback::native_runtime(crate::player_dir().as_deref())
                        .is_ok(),
                })
            }
            Action::Catalog(..)
            | Action::Search(_)
            | Action::Profile
            | Action::Restart
            | Action::Discover(_)
            | Action::Library { .. }
            | Action::Enrich => {
                unreachable!("handled by concurrent reads")
            }
            Action::Detail(id) => {
                self.title = None;
                let (detail, episodes) = tokio::join!(client.detail(id), client.episodes(id));
                let detail = detail?;
                let episodes = episodes.unwrap_or_default();
                if !detail.is_object() {
                    return Err("invalid_data".into());
                }
                let view = Detail {
                    episodes_unavailable: !episodes.is_array(),
                    metadata: movie::info(&detail),
                    card: display::card(&detail, id),
                    description: display::field(&detail, &["description", "descriptionEn"])
                        .unwrap_or_default()
                        .into(),
                    episodes: episodes
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(display::episode)
                        .collect(),
                };
                self.title = Some(Title {
                    id: id.clone(),
                    detail,
                    episodes,
                    selected: None,
                });
                Ok(Reply::Detail(view))
            }
            Action::Servers(id) => {
                let title = self.title.as_mut().ok_or("stale")?;
                title.selected = None;
                let index = title
                    .episodes
                    .as_array()
                    .ok_or("invalid_data")?
                    .iter()
                    .position(|e| display::field(e, &["id"]) == Some(id.as_str()))
                    .ok_or("stale")?;
                let servers = client
                    .servers(watch::episode_ref(&title.episodes[index])?)
                    .await?;
                let labels = display::server_labels(servers.as_array().ok_or("invalid_data")?);
                title.selected = Some((index, servers));
                Ok(Reply::Servers(labels))
            }
            Action::ClearHistory => {
                store.clear_history()?;
                Ok(Reply::HistoryCleared)
            }
            Action::Follow(id, op) => library::follow(client, id, op).await.map(Reply::Follow),
            Action::Tool(tool) => utilities::run(client, store, tool).await.map(Reply::Report),
            Action::Resolve(index) => {
                let server = self
                    .title
                    .as_ref()
                    .and_then(|t| t.selected.as_ref())
                    .and_then(|(_, servers)| servers.get(*index))
                    .ok_or("stale")?;
                let source = client.resolve(server).await?;
                playback::validate_stream(&source)?;
                Ok(Reply::Resolved(movie::inspect(&source)))
            }
            Action::Play(index, quality) => {
                playback_flow::play(self, store, out, *index, quality.as_deref()).await
            }
            Action::Login | Action::LoginFile(_) => {
                let session = if let Action::LoginFile(req) = action {
                    login::authenticate(client, req).await?
                } else {
                    client.login().await?
                };
                if out.cancel.is_cancelled() {
                    return Err("cancelled".into());
                }
                store
                    .save_auth_session(provider, session)
                    .map_err(|_| "session_write")?;
                Ok(Reply::AuthChanged)
            }
            Action::Logout => {
                store
                    .clear_auth_session(provider)
                    .map_err(|_| "session_write")?;
                client.set_session(None).await;
                Ok(Reply::AuthChanged)
            }
        }
    }
}

// AnimeTVN stores history as a local cookie, including for anonymous viewers.
// A successful sync changes that cookie without changing the login.
fn same_session(provider: &str, a: &Option<Value>, b: &Option<Value>) -> bool {
    if a == b {
        return true;
    }
    if provider != "animetvn" {
        return false;
    }
    let identity = |session: &Option<Value>| {
        let mut session = session.clone()?;
        if let Some(cookies) = session.get_mut("cookies").and_then(Value::as_array_mut) {
            cookies.retain(|cookie| cookie["name"] != "animetvn_saved_films1");
        }
        if session == serde_json::json!({"provider":"animetvn","authConfirmed":false,"cookies":[]})
        {
            None
        } else {
            Some(session)
        }
    };
    identity(a) == identity(b)
}
