use crate::{model::*, posters::Posters, protocol::*, theme, worker::Worker};
use eframe::egui::{self, *};
use nekostream::storage::Storage;

pub struct App {
    pub(crate) m: Model,
    pub(crate) updater: crate::updater::Updater,
    pub(crate) maintenance: crate::maintenance::Maintenance,
    pub(crate) advanced: crate::advanced::Panel,
    pub(crate) prefs: crate::views::Preferences,
    pub(crate) tools: crate::utilities::Tools,
    pub(crate) login: crate::login::Form,
    pub(crate) posters: Posters,
    pub(crate) atmosphere: theme::Atmosphere,
    pub(crate) logo: TextureHandle,
    worker: Worker,
    pub(crate) account_open: bool,
    pub(crate) settings_open: bool,
    pub(crate) logout_confirm: bool,
    pub(crate) exit_confirm: bool,
    pub(crate) reduced: bool,
    pub(crate) store: Storage,
    pub(crate) settings: serde_json::Value,
    pub(crate) saved: Option<&'static str>,
    pub(crate) show_patterns: bool,
    pub(crate) overlay_time: Option<(Id, f64)>,
    pub(crate) return_focus: Option<Id>,
    pub(crate) previous_page: Option<Page>,
    pub(crate) scroll_reset: bool,
}

impl App {
    pub fn new(ctx: &Context, store: Storage) -> Self {
        let mut app = Self::init(ctx, store);
        app.reload();
        app
    }
    pub(crate) fn init(ctx: &Context, store: Storage) -> Self {
        theme::configure(ctx);
        let rgba = image::load_from_memory(crate::LOGO)
            .expect("embedded icon")
            .into_rgba8();
        let logo = ctx.load_texture(
            "NekoStream",
            ColorImage::from_rgba_unmultiplied([256, 256], rgba.as_raw()),
            TextureOptions::NEAREST,
        );
        let settings = if cfg!(feature = "demo") {
            nekostream::storage::default_settings()
        } else {
            store.settings()
        };
        let mut m = Model::new(crate::views::startup_provider(&settings).into());
        m.tab = crate::views::startup_tab(&settings);
        theme::set_motion(ctx, settings["desktopReducedMotion"] == true);
        Self {
            m,
            updater: Default::default(),
            maintenance: Default::default(),
            advanced: Default::default(),
            prefs: Default::default(),
            tools: Default::default(),
            login: Default::default(),
            logo,
            posters: Posters::new(ctx.clone()),
            atmosphere: Default::default(),
            worker: Worker::start(ctx.clone(), store.clone()),
            account_open: false,
            settings_open: false,
            logout_confirm: false,
            exit_confirm: false,
            reduced: settings["desktopReducedMotion"] == true,
            show_patterns: settings["desktopPatterns"] != false,
            store,
            settings,
            saved: None,
            overlay_time: None,
            return_focus: None,
            previous_page: None,
            scroll_reset: false,
        }
    }
    pub(crate) fn send(&mut self, action: Action) {
        let req = self.m.request(action);
        self.submit(req)
    }
    pub(crate) fn submit(&mut self, request: Request) {
        let id = request.id;
        if let Err(message) = self.worker.submit(request) {
            self.m.apply(crate::protocol::Event {
                id,
                reply: Reply::Error {
                    message,
                    login_required: false,
                },
            });
        }
    }
    pub(crate) fn reload(&mut self) {
        self.send(Action::Bootstrap);
        self.load_discovery();
        for action in initial_pages() {
            self.send(action);
        }
    }
    fn load_discovery(&mut self) {
        if self.m.tab == Tab::Discover
            && !self.m.busy(Slot::Discover)
            && self.m.discovered.is_none()
        {
            self.send(Action::Discover(self.m.explorer.current()));
        }
    }
    pub(crate) fn override_origin(&mut self, ctx: &Context, origin: Option<String>) {
        let id = self.m.provider.clone();
        if let Some(url) = origin {
            self.advanced.origins.insert(id, url);
        } else {
            self.advanced.origins.remove(&id);
        }
        self.worker = Worker::with_origins(
            ctx.clone(),
            self.store.clone(),
            self.advanced.origins.clone(),
        );
        self.restart_provider();
    }
    pub(crate) fn restart_provider(&mut self) {
        let tab = self.m.tab;
        self.worker.cancel();
        self.posters.clear();
        self.m.switch(self.m.provider.clone());
        self.m.tab = tab;
        self.scroll_reset = true;
        self.previous_page = None;
        self.send(Action::Restart);
        self.load_discovery();
        for action in initial_pages() {
            self.send(action);
        }
    }
    pub(crate) fn cancel(&mut self) {
        let auth = self.m.busy(Slot::Auth);
        let player = self.m.busy(Slot::Player);
        self.worker.cancel();
        self.m.cancel();
        if auth {
            for action in self.m.restore_session() {
                self.send(action);
            }
            return;
        }
        self.send(Action::Bootstrap);
        if player && let Some(id) = self.m.episode.clone() {
            let action = self.m.select_episode(id);
            self.send(action);
        }
        self.load_discovery();
        for (slot, action) in [Slot::Hot, Slot::New].into_iter().zip(initial_pages()) {
            if (slot == Slot::Hot && self.m.trending.cards.is_empty())
                || (slot == Slot::New && self.m.latest.cards.is_empty())
            {
                self.send(action);
            }
        }
    }
    pub(crate) fn change_provider(&mut self, provider: String) {
        self.atmosphere = Default::default();
        let tab = self.m.tab;
        self.login = Default::default();
        self.tools = Default::default();
        self.worker.cancel();
        self.posters.clear();
        self.logout_confirm = false;
        self.m.switch(provider);
        self.m.tab = tab;
        self.previous_page = None;
        self.scroll_reset = true;
        self.reload();
    }
    pub(crate) fn navigate(&mut self, tab: Tab) {
        if self.m.tab != tab || self.m.local_only {
            self.m.forget(Slot::Library);
            self.m.library = None;
            self.m.list_page = 1;
            self.m.list_all = false;
            self.m.local_only = false;
        }
        self.m.confirm_clear = false;
        self.m.tab = tab;
        self.m.page = 1;
        self.m.query.clear();
        self.m.search = None;
        self.m.results = Page::default();
        self.previous_page = None;
        self.m.forget(Slot::Results);
        self.scroll_reset = true;
        self.load_discovery();
        if matches!(tab, Tab::Library | Tab::History | Tab::Explore)
            && !self.m.busy(Slot::Bootstrap)
        {
            self.send(Action::Bootstrap);
        }
    }
    pub(crate) fn select_list(&mut self, kind: &'static str) {
        if kind == "history" {
            self.navigate(Tab::History);
            return;
        }
        self.m.list_kind = kind;
        self.m.list_page = 1;
        self.m.list_all = false;
        self.m.library = None;
        self.m.forget(Slot::Library);
        self.navigate(Tab::Library);
    }
    pub(crate) fn search(&mut self) {
        self.m.confirm_clear = false;
        let q = self.m.query.trim().to_owned();
        if q.is_empty() {
            self.end_search();
            return;
        }
        if self.m.search.is_none() {
            self.previous_page = Some(std::mem::take(&mut self.m.results));
        }
        self.m.search = Some(q.clone());
        self.m.results = Page::default();
        self.scroll_reset = true;
        self.send(Action::Search(q))
    }
    pub(crate) fn end_search(&mut self) {
        self.m.query.clear();
        if self.m.search.take().is_some() {
            self.m.forget(Slot::Results);
            self.m.results = self.previous_page.take().unwrap_or_default();
            if self.m.page > 1 && self.m.results.cards.is_empty() {
                self.send(Action::Catalog(self.m.listing(), self.m.page));
            }
        }
    }
    pub(crate) fn open_title(&mut self, card: Card, resume: Option<String>, focus: Id) {
        self.return_focus = Some(focus);
        let action = self.m.open(card, resume);
        self.send(action);
    }
    pub(crate) fn open_account(&mut self) {
        self.account_open = true;
        if !cfg!(feature = "demo")
            && ![Slot::Bootstrap, Slot::Profile, Slot::Auth]
                .into_iter()
                .any(|slot| self.m.busy(slot))
        {
            // The CLI may have changed the stored login since the last visit.
            self.send(Action::Bootstrap);
        }
    }
    pub(crate) fn dismiss(&mut self, ctx: &Context) {
        if self.settings_open && (self.m.busy(Slot::Tool) || self.updater.installing) {
            return;
        }
        if self.exit_confirm {
            self.exit_confirm = false;
        } else if self.m.busy(Slot::Auth) {
            self.cancel();
            self.logout_confirm = false;
        } else if self.logout_confirm {
            self.logout_confirm = false;
        } else if self.account_open {
            self.account_open = false;
            self.login = Default::default();
            self.logout_confirm = false;
            self.m.forget(Slot::Auth);
        } else if self.settings_open {
            self.settings_open = false;
        } else if self.m.title.is_some() {
            if self.m.busy(Slot::Player) {
                return;
            }
            let refresh = self.m.updating_follow && self.m.tab == Tab::Library;
            if self.m.busy(Slot::Title) || self.m.busy(Slot::Servers) {
                self.cancel();
            }
            self.m.close_title();
            if refresh && let Some(action) = self.m.library_action() {
                self.send(action);
            }
            if let Some(id) = self.return_focus.take() {
                ctx.memory_mut(|mem| mem.request_focus(id));
            }
        } else if self.m.confirm_clear {
            self.m.confirm_clear = false;
        } else {
            self.end_search()
        }
    }
    pub(crate) fn overlay(&self) -> bool {
        self.m.title.is_some() || self.account_open || self.settings_open || self.exit_confirm
    }
}
impl eframe::App for App {
    fn logic(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        let idle = !self.m.busy(Slot::Player)
            && !self.m.busy(Slot::Auth)
            && !self.m.busy(Slot::Tool)
            && !self.updater.installing;
        self.updater
            .poll(ctx, self.settings["desktopAutoCheck"] != false && idle);
        self.maintenance.tick(
            ctx,
            &self.store,
            self.settings["desktopAutoClean"] != false,
            idle,
        );
        if self.updater.installing && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
        }
        while let Some(ev) = self.worker.poll() {
            if matches!(ev.reply, Reply::AuthChanged)
                && let Some(slot) = self.m.pending_slot(ev.id)
            {
                if slot == Slot::Auth && self.m.title.is_some() {
                    self.account_open = false;
                }
                self.logout_confirm = false;
                self.login = Default::default();
                self.posters.clear();
            }
            for action in self.m.apply(ev) {
                self.send(action)
            }
            if !self.m.busy(Slot::Player) {
                self.exit_confirm = false;
            }
        }
        if ctx.input(|i| i.viewport().close_requested()) && self.m.busy(Slot::Player) {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            if self.m.playing {
                self.cancel();
            } else {
                self.exit_confirm = true;
            }
        }
    }
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        if self.m.playing {
            ui.painter().rect_filled(ui.max_rect(), 0, theme::BG);
            ui.centered_and_justified(|ui| {
                if ui.button("Quay lại").clicked()
                    || ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
                {
                    self.cancel();
                }
            });
            return;
        }
        if !Popup::is_any_open(ui.ctx())
            && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
        {
            self.dismiss(ui.ctx())
        }
        let screen = ui.max_rect();
        ui.painter().rect_filled(screen, 0, theme::BG);
        ui.scope(|ui| {
            if self.overlay() {
                ui.disable();
            }
            let content = self.shell(ui, screen);
            self.browse(ui, content);
            self.atmosphere.finish_frame(ui.ctx());
        });
        if self.overlay() {
            self.overlay_ui(ui, screen);
        } else {
            self.overlay_time = None;
            if !Popup::is_any_open(ui.ctx()) && self.updater.notification(ui.ctx()) {
                self.open_update_settings(ui.ctx());
            }
        }
    }
}
