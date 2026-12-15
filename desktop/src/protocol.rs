//! Only displayable data comes back from the desktop worker.
use crate::{explorer, library, login, movie, utilities};
#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub struct Card {
    pub id: String,
    pub title: String,
    pub image: String,
    pub meta: String,
}
#[derive(Clone, Default, Debug)]
pub struct HistoryItem {
    pub card: Card,
    pub episode_id: String,
}
#[derive(Clone, Default, Debug)]
pub struct Episode {
    pub number: Option<u32>,
    pub id: String,
    pub title: String,
}
#[derive(Clone, Default, Debug)]
pub struct Detail {
    pub card: Card,
    pub metadata: movie::Info,
    pub description: String,
    pub episodes: Vec<Episode>,
    pub episodes_unavailable: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Listing {
    Trending,
    Latest,
}
#[derive(Default, Clone)]
pub struct Profile {
    pub name: String,
    pub avatar: String,
    pub rows: Vec<(String, String)>,
}
impl std::fmt::Debug for Profile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Profile(..)")
    }
}
#[derive(Debug)]
pub enum Action {
    Bootstrap,
    Restart,
    Profile,
    Catalog(Listing, u32),
    Search(String),
    Detail(String),
    Enrich,
    Resolve(usize),
    Discover(explorer::Query),
    Library { kind: String, page: u32, all: bool },
    Follow(String, library::FollowOp),
    ClearHistory,
    Tool(utilities::Tool),
    Servers(String),
    Play(usize, Option<String>),
    Login,
    LoginFile(login::Login),
    Logout,
}
#[derive(Debug)]
pub enum Reply {
    Profile(Profile),
    Ready {
        account: Option<String>,
        expired: bool,
        history: Vec<HistoryItem>,
        all_history: Vec<(String, HistoryItem)>,
        player_available: bool,
    },
    Page {
        cards: Vec<Card>,
        next: Option<u32>,
    },
    Detail(Detail),
    Enriched(movie::Info),
    Resolved(movie::Stream),
    Discovered(explorer::Results),
    Library(library::LibraryPage),
    Follow(library::FollowState),
    HistoryCleared,
    Report(utilities::Report),
    Servers(Vec<String>),
    Playing,
    NextEpisode {
        episode: String,
        servers: Vec<String>,
        selected: usize,
    },
    Finished {
        warning: Option<String>,
    },
    AuthChanged,
    Error {
        message: String,
        login_required: bool,
    },
}
pub struct Request {
    pub id: u64,
    pub provider: String,
    pub action: Action,
}
pub struct Event {
    pub id: u64,
    pub reply: Reply,
}
