#![forbid(unsafe_code)]

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub mod anime47;
#[path = "compat/anime47_parsers.rs"]
pub mod anime47_parsers;
pub mod animehay;
pub mod animetvn;
pub mod animetvn_parsers;
pub mod auth;
pub mod avs;
pub mod browser;
pub mod cleanup;
pub mod domains;
#[path = "compat/js.rs"]
pub mod js;
pub mod metadata;
#[path = "compat/parsers.rs"]
pub mod parsers;
pub mod playback;
pub mod player;
pub mod presence;
pub mod provider;
#[path = "compat/ranking.rs"]
pub mod ranking;
pub mod storage;
pub mod terminal;
pub mod transport;
pub mod update;
pub mod watch;
