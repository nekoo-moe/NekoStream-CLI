use crate::protocol::*;
use crate::{
    explorer,
    library::{self, FollowOp, FollowState, LibraryPage},
    movie, utilities,
};
use std::collections::HashMap;
#[derive(Default, Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Tab {
    #[default]
    Explore,
    Latest,
    Trending,
    Discover,
    Library,
    History,
}
#[derive(Default, Debug)]
pub struct Page {
    pub cards: Vec<Card>,
    pub next: Option<u32>,
}
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Slot {
    Bootstrap,
    Profile,
    New,
    Hot,
    Results,
    Title,
    Servers,
    Auth,
    Player,
    Enrich,
    Resolve,
    Discover,
    Library,
    Follow,
    ClearHistory,
    Tool,
}
impl Action {
    pub fn slot(&self) -> Slot {
        match self {
            Self::Bootstrap | Self::Restart => Slot::Bootstrap,
            Self::Profile => Slot::Profile,
            Self::Catalog(Listing::Latest, 1) => Slot::New,
            Self::Catalog(Listing::Trending, 1) => Slot::Hot,
            Self::Search(_) | Self::Catalog(..) => Slot::Results,
            Self::Detail(_) => Slot::Title,
            Self::Servers(_) => Slot::Servers,
            Self::Login | Self::LoginFile(_) | Self::Logout => Slot::Auth,
            Self::Play(..) => Slot::Player,
            Self::Enrich => Slot::Enrich,
            Self::Resolve(_) => Slot::Resolve,
            Self::Discover(_) => Slot::Discover,
            Self::Library { .. } => Slot::Library,
            Self::Follow(..) => Slot::Follow,
            Self::ClearHistory => Slot::ClearHistory,
            Self::Tool(_) => Slot::Tool,
        }
    }
}
pub fn resume_index(eps: &[Episode], id: &str) -> Option<usize> {
    eps.iter().position(|e| e.id == id)
}
#[derive(Default)]
pub struct Model {
    pub provider: String,
    pub profile: Option<Profile>,
    pub profile_expired: bool,
    pub account: Option<String>,
    pub history: Vec<HistoryItem>,
    pub all_history: Vec<(String, HistoryItem)>,
    pub history_current: bool,
    pub local_only: bool,
    pub confirm_clear: bool,
    pub explorer: explorer::Explorer,
    pub discovered: Option<explorer::Results>,
    pub report: Option<utilities::Report>,
    pub info: Option<movie::Info>,
    pub stream: Option<movie::Stream>,
    pub quality: Option<String>,
    pub library: Option<LibraryPage>,
    pub list_kind: &'static str,
    pub list_page: u32,
    pub list_all: bool,
    pub follow: Option<FollowState>,
    pub preview: Option<FollowOp>,
    pub updating_follow: bool,
    pub player_available: bool,
    pub tab: Tab,
    pub page: u32,
    pub group: usize,
    pub query: String,
    pub search: Option<String>,
    pub latest: Page,
    pub trending: Page,
    pub results: Page,
    pub title: Option<Detail>,
    pub episode: Option<String>,
    pub servers: Vec<String>,
    pub selected_server: Option<usize>,
    pub filter: String,
    pub playing: bool,
    pub login_required: bool,
    pub notice: Option<String>,
    pub errors: HashMap<Slot, String>,
    pending: HashMap<Slot, u64>,
    seq: u64,
    refresh_after_play: bool,
}
impl Model {
    pub fn new(provider: String) -> Self {
        Self {
            list_kind: library::lists(&provider)
                .first()
                .map_or("history", |&(key, _)| key),
            list_page: 1,
            provider,
            page: 1,
            ..Default::default()
        }
    }
    pub fn switch(&mut self, provider: String) {
        let seq = self.seq;
        *self = Self::new(provider);
        self.seq = seq;
    }
    pub fn request(&mut self, action: Action) -> Request {
        let slot = action.slot();
        if let Action::Follow(_, op) = &action {
            self.updating_follow = !matches!(op, FollowOp::Check | FollowOp::Preview(_));
            self.preview = if let FollowOp::Preview(target) = op {
                Some(*target.clone())
            } else {
                None
            };
        }
        if slot == Slot::Library {
            self.library = None;
        }
        if slot == Slot::Tool {
            self.report = None;
        }
        if slot == Slot::Auth {
            // Login and logout invalidate replies queued for the previous session.
            self.forget(Slot::Bootstrap);
            self.forget(Slot::Profile);
            self.clear_private();
        }
        self.seq += 1;
        self.errors.remove(&slot);
        self.pending.insert(slot, self.seq);
        Request {
            id: self.seq,
            provider: self.provider.clone(),
            action,
        }
    }
    pub fn busy(&self, k: Slot) -> bool {
        self.pending.contains_key(&k)
    }
    pub fn pending_slot(&self, id: u64) -> Option<Slot> {
        self.pending
            .iter()
            .find_map(|(&slot, &pending)| (pending == id).then_some(slot))
    }
    pub fn forget(&mut self, slot: Slot) {
        self.pending.remove(&slot);
        self.errors.remove(&slot);
    }
    pub fn cancel(&mut self) {
        self.pending.clear();
        self.playing = false;
        self.updating_follow = false;
        // App::cancel always checks the stored session again via Bootstrap.
        self.refresh_after_play = false;
    }
    pub fn close_title(&mut self) {
        self.reset_stream();
        self.info = None;
        self.follow = None;
        self.preview = None;
        self.updating_follow = false;
        self.title = None;
        self.episode = None;
        self.servers.clear();
        self.selected_server = None;
        self.filter.clear();
        self.notice = None;
        self.login_required = false;
        for slot in [
            Slot::Title,
            Slot::Servers,
            Slot::Player,
            Slot::Enrich,
            Slot::Follow,
        ] {
            self.forget(slot)
        }
    }
    pub fn open(&mut self, card: Card, resume: Option<String>) -> Action {
        self.close_title();
        let id = card.id.clone();
        self.title = Some(Detail {
            card,
            ..Default::default()
        });
        self.episode = resume;
        Action::Detail(id)
    }
    pub fn select_episode(&mut self, id: String) -> Action {
        self.reset_stream();
        self.forget(Slot::Servers);
        self.forget(Slot::Player);
        self.episode = Some(id.clone());
        self.servers.clear();
        self.selected_server = None;
        self.notice = None;
        self.login_required = false;
        Action::Servers(id)
    }
    pub fn reset_stream(&mut self) {
        self.stream = None;
        self.quality = None;
        self.forget(Slot::Resolve);
    }
    fn clear_private(&mut self) {
        if self.report.as_ref().is_some_and(|r| r.json.is_some()) {
            self.report = None;
        }
        self.forget(Slot::Library);
        self.forget(Slot::Follow);
        self.follow = None;
        self.preview = None;
        self.updating_follow = false;
        self.library = None;
    }
    pub fn list_key(&self) -> &'static str {
        if matches!(self.tab, Tab::Explore | Tab::History) {
            "history"
        } else {
            self.list_kind
        }
    }
    pub fn library_action(&self) -> Option<Action> {
        let kind = self.list_key();
        (!self.local_only && (self.account.is_some() || library::guest_list(&self.provider, kind)))
            .then(|| Action::Library {
                kind: kind.into(),
                page: self.list_page,
                all: self.list_all,
            })
    }
    fn collection_request(&self) -> Option<Action> {
        if !matches!(self.tab, Tab::Library | Tab::History | Tab::Explore)
            || self.busy(Slot::Library)
        {
            return None;
        }
        self.library_action()
    }

    // Account entries win, even when the local episode for a matching ID differs.
    // Never write provider history back to the shared CLI database.
    pub fn resume_items(&self) -> impl Iterator<Item = &HistoryItem> {
        self.library
            .iter()
            .filter(|_| self.tab == Tab::Explore)
            .flat_map(|p| &p.items)
            .chain(&self.history)
    }
    pub fn play(&mut self) -> Option<Request> {
        if self.busy(Slot::Player) {
            return None;
        }
        self.notice = None;
        let index = self.selected_server?;
        Some(self.request(Action::Play(index, self.quality.clone())))
    }
    pub fn listing(&self) -> Listing {
        if self.tab == Tab::Trending {
            Listing::Trending
        } else {
            Listing::Latest
        }
    }
    pub fn current(&self) -> (Slot, &Page) {
        if self.search.is_some() || self.page > 1 {
            (Slot::Results, &self.results)
        } else if self.tab == Tab::Trending {
            (Slot::Hot, &self.trending)
        } else {
            (Slot::New, &self.latest)
        }
    }
    pub fn restore_session(&mut self) -> Vec<Action> {
        self.clear_private();
        self.list_page = 1;
        self.list_all = false;
        self.forget(Slot::Discover);
        self.discovered = None;
        self.profile = None;
        self.account = None;
        self.forget(Slot::Bootstrap);
        self.forget(Slot::Profile);
        self.login_required = false;
        // Profile reads run concurrently with playback. Keep the player request
        // and its stop/close controls alive until it finishes or fails.
        if self.busy(Slot::Player) {
            self.refresh_after_play = true;
            return vec![];
        }
        self.refresh_after_play = false;
        let mut actions = vec![Action::Bootstrap];
        if let Some(t) = &self.title {
            actions.push(self.open(t.card.clone(), self.episode.clone()));
        }
        actions.extend(initial_pages());
        if self.tab == Tab::Discover {
            actions.push(Action::Discover(self.explorer.current()));
        }
        if let Some(query) = &self.search {
            actions.push(Action::Search(query.clone()));
        } else if self.page > 1 {
            actions.push(Action::Catalog(self.listing(), self.page));
        }
        actions
    }
    pub fn apply(&mut self, event: Event) -> Vec<Action> {
        let Some(slot) = self.pending_slot(event.id) else {
            return vec![];
        };
        if let Reply::NextEpisode {
            episode,
            servers,
            selected,
        } = event.reply
        {
            self.playing = false;
            self.episode = Some(episode);
            self.servers = servers;
            self.selected_server = Some(selected);
            self.stream = None;
            self.forget(Slot::Resolve);
            return vec![];
        }
        if matches!(event.reply, Reply::Playing) {
            self.playing = true;
            return vec![];
        }
        self.pending.remove(&slot);
        let changed = slot == Slot::Follow && self.updating_follow;
        if slot == Slot::Follow {
            self.updating_follow = false;
        }
        let mut actions = vec![];
        if slot == Slot::Player {
            self.playing = false;
            if self.refresh_after_play {
                actions = self.restore_session();
            }
        }
        match event.reply {
            Reply::Profile(profile) => {
                let was_guest = self.account.is_none();
                self.profile_expired = false;
                if !profile.name.is_empty() {
                    self.account = Some(profile.name.clone());
                } else if self.account.is_none() {
                    self.account = Some("Đã đăng nhập".into());
                }
                self.profile = Some(profile);
                if was_guest {
                    actions.extend(self.collection_request());
                }
                if was_guest
                    && let Some(detail) = &self.title
                    && !self.busy(Slot::Title)
                {
                    actions.push(Action::Follow(detail.card.id.clone(), FollowOp::Check));
                }
            }
            Reply::Ready {
                account,
                expired,
                history,
                all_history,
                player_available,
            } => {
                // Bootstrap reads local credentials. They cannot overrule an
                // expired session or a name already verified by the provider.
                if account.is_none() {
                    self.forget(Slot::Profile);
                    self.profile = None;
                    self.account = None;
                    self.profile_expired = expired;
                    self.clear_private();
                } else if self.profile.is_none() && !self.profile_expired {
                    self.account = account;
                }
                self.player_available = player_available;
                self.history = history;
                self.all_history = all_history;
                self.fill_images();
                if self.account.is_some() && self.profile.is_none() && !self.busy(Slot::Profile) {
                    actions.push(Action::Profile);
                }
                actions.extend(self.collection_request());
            }
            Reply::Library(page) => {
                self.library = Some(page);
                self.fill_images();
            }
            Reply::HistoryCleared => {
                self.all_history.clear();
                self.history.clear();
                self.confirm_clear = false;
                // Re-read if another bootstrap already captured the old history.
                if self.busy(Slot::Bootstrap) {
                    self.forget(Slot::Bootstrap);
                    actions.push(Action::Bootstrap);
                }
            }
            Reply::Follow(state) => {
                self.follow = Some(state);
                if changed && self.tab == Tab::Library {
                    actions.extend(self.library_action());
                }
            }
            Reply::Discovered(page) => self.discovered = Some(page),
            Reply::Enriched(info) => self.info = Some(info),
            Reply::Resolved(stream) => self.stream = Some(stream),
            Reply::Report(report) => {
                if let Some(available) = report.player_available {
                    self.player_available = available;
                }
                self.report = Some(report);
            }
            Reply::Page { cards, next } => {
                let page = Page { cards, next };
                match slot {
                    Slot::New => self.latest = page,
                    Slot::Hot => self.trending = page,
                    _ => self.results = page,
                }
                self.fill_images();
            }
            Reply::Detail(mut detail) => {
                if detail.card.image.is_empty()
                    && let Some(previous) = &self.title
                    && previous.card.id == detail.card.id
                {
                    detail.card.image.clone_from(&previous.card.image);
                }
                let index = match &self.episode {
                    _ if detail.episodes_unavailable => None,
                    Some(id) => {
                        let found = resume_index(&detail.episodes, id);
                        if found.is_none() {
                            self.notice = Some(
                                "Tập đã lưu không còn trên nguồn này. Chọn tập khác để xem.".into(),
                            );
                        }
                        found
                    }
                    None => (detail.episodes.len() == 1).then_some(0),
                };
                let selected = index.map(|i| detail.episodes[i].id.clone());
                let id = detail.card.id.clone();
                if !detail.episodes_unavailable {
                    self.episode = None;
                }
                self.title = Some(detail);
                if let Some(id) = selected {
                    actions.push(self.select_episode(id));
                }
                if self.account.is_some() {
                    actions.push(Action::Follow(id, FollowOp::Check));
                }
            }
            Reply::Servers(servers) => {
                self.selected_server = (!servers.is_empty()).then_some(0);
                self.servers = servers;
            }
            Reply::AuthChanged => {
                self.profile_expired = false;
                return self.restore_session();
            }
            Reply::Finished { warning } => {
                self.notice = warning.or_else(|| Some("Đã lưu vào lịch sử xem.".into()));
                if actions.is_empty() {
                    actions.push(Action::Bootstrap);
                }
            }
            Reply::Error {
                mut message,
                login_required,
            } => {
                if matches!(slot, Slot::Profile | Slot::Library | Slot::Follow) {
                    if login_required {
                        self.forget(Slot::Profile);
                        self.clear_private();
                        self.profile_expired = true;
                        self.account = None;
                        self.profile = None;
                        if slot != Slot::Library {
                            actions.extend(self.collection_request());
                        }
                    } else if self.profile_expired {
                        message = "Chưa thể xác minh lại hồ sơ. Vui lòng thử lại sau.".into();
                    }
                } else if matches!(
                    slot,
                    Slot::Servers | Slot::Title | Slot::Player | Slot::Resolve
                ) {
                    self.login_required |= login_required;
                }
                self.errors.insert(slot, message);
                if slot == Slot::Auth {
                    return self.restore_session();
                }
            }
            Reply::Playing | Reply::NextEpisode { .. } => unreachable!(),
        }
        actions
    }
    fn fill_images(&mut self) {
        for h in self
            .history
            .iter_mut()
            .chain(self.library.iter_mut().flat_map(|page| &mut page.items))
        {
            if h.card.image.is_empty()
                && let Some(card) = self
                    .latest
                    .cards
                    .iter()
                    .chain(&self.trending.cards)
                    .chain(&self.results.cards)
                    .chain(self.title.iter().map(|d| &d.card))
                    .find(|c| c.id == h.card.id && !c.image.is_empty())
            {
                h.card.image.clone_from(&card.image);
            }
        }
        for (provider, item) in &mut self.all_history {
            if *provider == self.provider
                && item.card.image.is_empty()
                && let Some(h) = self.history.iter().find(|h| h.card.id == item.card.id)
            {
                item.card.image.clone_from(&h.card.image);
            }
        }
    }
}
pub fn initial_pages() -> [Action; 2] {
    [
        Action::Catalog(Listing::Trending, 1),
        Action::Catalog(Listing::Latest, 1),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    fn app() -> Model {
        Model::new("anime47".into())
    }
    fn bootstrap(m: &mut Model, account: Option<&str>) -> Vec<Action> {
        let id = m.request(Action::Bootstrap).id;
        m.apply(Event {
            id,
            reply: Reply::Ready {
                account: account.map(str::to_owned),
                expired: false,
                history: vec![],
                all_history: vec![],
                player_available: false,
            },
        })
    }
    fn profile(id: u64) -> Event {
        Event {
            id,
            reply: Reply::Profile(Profile {
                name: "Mai".into(),
                ..Default::default()
            }),
        }
    }
    #[test]
    fn provider_history_comes_first_and_never_overwrites_local_history() {
        let mut m = app();
        let entry = |id: &str, episode: &str| HistoryItem {
            card: Card {
                id: id.into(),
                ..Default::default()
            },
            episode_id: episode.into(),
        };
        let actions = bootstrap(&mut m, Some("Mai"));
        assert!(
            matches!(&actions[..], [Action::Profile, Action::Library{kind,page:1,all:false}] if kind=="history")
        );
        m.history = vec![entry("local", "2"), entry("same", "3")];
        let id = m.request(m.library_action().unwrap()).id;
        m.apply(Event {
            id,
            reply: Reply::Library(LibraryPage {
                items: vec![entry("same", "ova"), entry("remote", "4")],
                next: None,
            }),
        });
        let merged = crate::discovery::build_feed(
            &[],
            &[],
            m.resume_items(),
            crate::discovery::layout(800.),
            0,
        )
        .resume;
        assert_eq!(
            merged
                .iter()
                .map(|h| h.episode_id.as_str())
                .collect::<Vec<_>>(),
            ["ova", "4", "2"]
        );
        assert_eq!(m.history[1].episode_id, "3");
        m.tab = Tab::History;
        assert_eq!(m.list_key(), "history");
        m.local_only = true;
        assert!(m.library_action().is_none());
        m.local_only = false;
        m.tab = Tab::Library;
        assert_eq!(m.list_key(), "favorites");
        m.switch("animetvn".into());
        assert!(
            matches!(&bootstrap(&mut m,None)[..], [Action::Library{kind,..}] if kind=="history")
        );
        m.switch("animehay".into());
        assert!(bootstrap(&mut m, None).is_empty());
        assert!(m.resume_items().next().is_none());
    }

    #[test]
    fn expired_list_invalidates_profile_and_previous_account_replies() {
        let mut m = app();
        m.tab = Tab::Library;
        bootstrap(&mut m, Some("saved"));
        let profile_id = m.request(Action::Profile).id;
        let old = m.request(m.library_action().unwrap()).id;
        m.list_kind = "watching";
        m.list_page = 2;
        let current = m.request(m.library_action().unwrap()).id;
        m.apply(Event {
            id: old,
            reply: Reply::Library(Default::default()),
        });
        assert!(m.library.is_none() && m.busy(Slot::Library));
        m.apply(Event {
            id: current,
            reply: Reply::Error {
                message: "expired".into(),
                login_required: true,
            },
        });
        assert!(m.apply(profile(profile_id)).is_empty());
        assert!(m.profile_expired && m.account.is_none() && m.library_action().is_none());
        m.switch("animetvn".into());
        m.list_kind = "history";
        assert!(matches!(
            m.library_action(),
            Some(Action::Library {
                page: 1,
                all: false,
                ..
            })
        ));
    }
    #[test]
    fn follow_writes_refresh_library_and_preview_is_read_only() {
        let mut m = app();
        m.tab = Tab::Library;
        bootstrap(&mut m, Some("Mai"));
        let id = m.request(Action::Detail("movie".into())).id;
        let detail = Detail {
            card: Card {
                id: "movie".into(),
                ..Default::default()
            },
            episodes_unavailable: true,
            ..Default::default()
        };
        let actions = m.apply(Event {
            id,
            reply: Reply::Detail(detail),
        });
        assert!(matches!(actions.as_slice(),[Action::Follow(id,FollowOp::Check)] if id=="movie"));
        let id = m
            .request(Action::Follow(
                "movie".into(),
                FollowOp::Preview(Box::new(FollowOp::Add)),
            ))
            .id;
        let preview = FollowState {
            preview: Some(true),
            ..Default::default()
        };
        assert!(
            m.apply(Event {
                id,
                reply: Reply::Follow(preview)
            })
            .is_empty()
        );
        assert_eq!(m.preview, Some(FollowOp::Add));
        let id = m.request(Action::Follow("movie".into(), FollowOp::Add)).id;
        let added = FollowState {
            following: true,
            ..Default::default()
        };
        assert!(matches!(
            m.apply(Event {
                id,
                reply: Reply::Follow(added)
            })
            .as_slice(),
            [Action::Library { .. }]
        ));
        let stale = m
            .request(Action::Follow("movie".into(), FollowOp::Check))
            .id;
        m.close_title();
        m.apply(Event {
            id: stale,
            reply: Reply::Follow(Default::default()),
        });
        assert!(m.follow.is_none() && m.preview.is_none());
    }
    #[test]
    fn next_episode_keeps_stop_available_until_playback_finishes() {
        let mut m = app();
        m.quality = Some("720p".into());
        m.selected_server = Some(1);
        let req = m.play().unwrap();
        assert!(matches!(req.action,Action::Play(1,Some(q)) if q=="720p"));
        m.apply(Event {
            id: req.id,
            reply: Reply::Playing,
        });
        m.apply(Event {
            id: req.id,
            reply: Reply::NextEpisode {
                episode: "OVA".into(),
                servers: vec!["HDX".into()],
                selected: 0,
            },
        });
        assert!(m.busy(Slot::Player) && !m.playing);
        assert_eq!(m.episode.as_deref(), Some("OVA"));
        assert_eq!(m.selected_server, Some(0));
        assert!(m.play().is_none());
        assert!(matches!(
            m.apply(Event {
                id: req.id,
                reply: Reply::Finished { warning: None }
            })
            .as_slice(),
            [Action::Bootstrap]
        ));
    }
    #[test]
    fn fetch_profile_once_per_signed_in_session() {
        let mut m = app();
        m.tab = Tab::Latest;
        assert!(bootstrap(&mut m, None).is_empty());
        assert!(matches!(
            bootstrap(&mut m, Some("saved")).as_slice(),
            [Action::Profile]
        ));
        let id = m.request(Action::Profile).id;
        assert!(bootstrap(&mut m, Some("saved")).is_empty());
        m.apply(profile(id));
        assert!(bootstrap(&mut m, Some("saved")).is_empty());
        assert_eq!(m.account.as_deref(), Some("Mai"));
        assert!(bootstrap(&mut m, None).is_empty());
        assert!(m.profile.is_none() && m.account.is_none());
    }
    #[test]
    fn profile_refresh_distinguishes_offline_from_expired() {
        let mut m = app();
        bootstrap(&mut m, Some("saved"));
        let id = m.request(Action::Profile).id;
        m.apply(profile(id));
        for login_required in [false, true] {
            let id = m.request(Action::Profile).id;
            m.apply(Event {
                id,
                reply: Reply::Error {
                    message: "profile error".into(),
                    login_required,
                },
            });
            assert!(m.errors.contains_key(&Slot::Profile));
            assert_eq!(m.account.as_deref(), (!login_required).then_some("Mai"));
            assert_eq!(m.profile.is_none(), login_required);
            assert_eq!(m.profile_expired, login_required);
            assert!(!m.login_required);
        }
    }
    #[test]
    fn expired_profile_stays_hidden_until_verified() {
        let mut m = app();
        bootstrap(&mut m, Some("saved"));
        for login_required in [true, false] {
            let id = m.request(Action::Profile).id;
            m.apply(Event {
                id,
                reply: Reply::Error {
                    message: "profile error".into(),
                    login_required,
                },
            });
            m.player_available = true;
            assert!(bootstrap(&mut m, Some("saved")).is_empty());
            assert!(!m.player_available);
            assert!(m.profile_expired && m.account.is_none() && m.profile.is_none());
        }
        let id = m.request(Action::Profile).id;
        m.apply(profile(id));
        assert!(!m.profile_expired);
        assert_eq!(m.account.as_deref(), Some("Mai"));
    }
    #[test]
    fn failed_login_cannot_revive_an_expired_session() {
        let mut m = app();
        m.tab = Tab::Latest;
        m.profile_expired = true;
        let id = m.request(Action::Login).id;
        m.apply(Event {
            id,
            reply: Reply::Error {
                message: "login failed".into(),
                login_required: false,
            },
        });
        assert!(bootstrap(&mut m, Some("old")).is_empty());
        assert!(m.profile_expired && m.account.is_none());

        let id = m.request(Action::Login).id;
        m.apply(Event {
            id,
            reply: Reply::AuthChanged,
        });
        assert!(!m.profile_expired);
        assert!(matches!(
            bootstrap(&mut m, Some("new")).as_slice(),
            [Action::Profile]
        ));
    }
    #[test]
    fn background_auth_change_keeps_player_until_finish_or_error() {
        for finished in [true, false] {
            let mut m = app();
            bootstrap(&mut m, Some("old"));
            let profile_id = m.request(Action::Profile).id;
            m.open(
                Card {
                    id: "film".into(),
                    ..Default::default()
                },
                Some("12".into()),
            );
            m.servers = vec!["server".into()];
            m.selected_server = Some(0);
            let id = m.play().unwrap().id;
            if finished {
                m.apply(Event {
                    id,
                    reply: Reply::Playing,
                });
            }
            let actions = m.apply(Event {
                id: profile_id,
                reply: Reply::AuthChanged,
            });
            assert!(actions.is_empty());
            assert_eq!(m.pending_slot(profile_id), None);
            assert_eq!(m.pending_slot(id), Some(Slot::Player));
            assert!(m.account.is_none());
            assert_eq!(m.playing, finished);
            assert_eq!(m.servers, ["server"]);
            assert!(m.play().is_none());
            let reply = if finished {
                Reply::Finished {
                    warning: Some("sync warning".into()),
                }
            } else {
                Reply::Error {
                    message: "play error".into(),
                    login_required: false,
                }
            };
            let actions = m.apply(Event { id, reply });
            assert!(!m.busy(Slot::Player) && !m.playing);
            assert!(
                matches!(actions.as_slice(), [Action::Bootstrap, Action::Detail(film), ..] if film == "film")
            );
            assert!(m.servers.is_empty());
            assert_eq!(m.episode.as_deref(), Some("12"));
            if finished {
                assert_eq!(m.notice.as_deref(), Some("sync warning"));
            } else {
                assert_eq!(m.errors[&Slot::Player], "play error");
            }
        }
    }
    #[test]
    fn stale_profile_cannot_restore_a_previous_account() {
        let mut m = app();
        bootstrap(&mut m, Some("saved"));
        let id = m.request(Action::Profile).id;
        let logout = m.request(Action::Logout).id;
        assert_eq!(m.pending_slot(id), None);
        assert_eq!(m.pending_slot(logout), Some(Slot::Auth));
        m.apply(profile(id));
        assert!(m.profile.is_none());
        m.apply(Event {
            id: logout,
            reply: Reply::AuthChanged,
        });
        m.apply(profile(id));
        assert!(m.account.is_none());
        let id = m.request(Action::Profile).id;
        m.switch("animetvn".into());
        m.request(Action::Profile);
        m.apply(profile(id));
        assert!(m.busy(Slot::Profile));
        assert!(m.profile.is_none());
    }
    #[test]
    fn late_reply_is_ignored() {
        let mut m = app();
        let first = m.request(Action::Search("first".into())).id;
        let last = m.request(Action::Search("last".into())).id;
        let page = |id, name: &str| Event {
            id,
            reply: Reply::Page {
                cards: vec![Card {
                    title: name.into(),
                    ..Default::default()
                }],
                next: None,
            },
        };
        m.apply(page(last, "newest"));
        m.apply(page(first, "old"));
        assert_eq!(m.results.cards[0].title, "newest");
        let id = m.request(Action::Search("query".into())).id;
        m.switch("animehay".into());
        m.apply(page(id, "stale"));
        assert!(m.results.cards.is_empty());
    }
    #[test]
    fn switch_episode() {
        let mut m = app();
        let id = m.request(Action::Servers("ova".into())).id;
        m.select_episode("12".into());
        m.apply(Event {
            id,
            reply: Reply::Servers(vec!["stale".into()]),
        });
        assert!(m.selected_server.is_none());
        assert!(m.servers.is_empty());
    }
    #[test]
    fn resume_special() {
        let eps = ["1", "ova"].map(|id| Episode {
            number: id.parse().ok(),
            id: id.into(),
            title: "1".into(),
        });
        assert_eq!(resume_index(&eps, "ova"), Some(1));
        assert_eq!(resume_index(&eps, "gone"), None);
    }
    #[test]
    fn double_play() {
        let mut m = app();
        m.selected_server = Some(0);
        assert!(m.play().is_some());
        assert!(m.play().is_none());
    }
    #[test]
    fn back_restores_grid() {
        let mut m = app();
        m.tab = Tab::Latest;
        m.page = 3;
        m.group = 2;
        m.query = "Neko".into();
        m.open(Card::default(), None);
        m.close_title();
        assert_eq!(
            (m.tab, m.page, m.group, m.query.as_str()),
            (Tab::Latest, 3, 2, "Neko")
        );
    }
}
