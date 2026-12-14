//! Browser for the provider's public schedule, genres, home and full catalog.
//! The export command is deliberately separate from a refreshable query.
mod batch;
#[cfg(test)]
mod tests;
mod ui;

use crate::{protocol::Card, worker::display};
use nekostream::{provider::ProviderClient, storage::Storage};
use serde_json::Value;
use std::{collections::HashSet, sync::Arc};
use tokio_util::sync::CancellationToken;

#[derive(Clone, Debug)]
pub enum Query {
    Genres,
    Genre(String, u32),
    Schedule,
    Catalog(&'static str, u32),
    Home(&'static str, u32),
    ExportSetup,
    Export(batch::Export),
}

#[derive(Debug, Default)]
pub struct Results {
    genres: Vec<(String, String)>,
    schedule: Vec<(String, Vec<Card>)>,
    cards: Vec<Card>,
    next: Option<u32>,
    total_pages: Option<u32>,
    total_items: Option<u64>,
    report: Option<batch::Report>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Mode {
    Genres,
    Schedule,
    Catalog,
    Home,
    Export,
}

pub struct Explorer {
    mode: Mode,
    genre: Option<(String, String)>,
    genre_id: String,
    day: usize,
    section: &'static str,
    page: u32,
    jump: u32,
    export: batch::Export,
}

impl Default for Explorer {
    fn default() -> Self {
        Self {
            mode: Mode::Genres,
            genre: None,
            genre_id: String::new(),
            day: 0,
            section: "latest",
            page: 1,
            jump: 1,
            export: batch::Export {
                directory: Default::default(),
                section: "latest",
                start: 1,
                max_pages: 5,
                concurrency: 2,
                jsonl: true,
                progress: Arc::default(),
                cancel: CancellationToken::new(),
            },
        }
    }
}

impl Explorer {
    /// Safe to replay after a login, provider refresh or tab change. Only an
    /// explicit click on the export button may create a file.
    pub fn current(&self) -> Query {
        match self.mode {
            Mode::Genres => match &self.genre {
                None => Query::Genres,
                Some((id, _)) => Query::Genre(id.clone(), self.page),
            },
            Mode::Schedule => Query::Schedule,
            Mode::Catalog => Query::Catalog(self.section, self.page),
            Mode::Home => Query::Home(self.section, self.page),
            Mode::Export => Query::ExportSetup,
        }
    }

    fn goto(&mut self, page: u32) {
        self.page = page;
        self.jump = page;
    }

    fn begin_export(&mut self) -> Query {
        self.export.progress = Arc::default();
        self.export.cancel = CancellationToken::new();
        Query::Export(self.export.clone())
    }
}

pub async fn run(
    client: &ProviderClient,
    query: &Query,
    store: &Storage,
) -> Result<Results, String> {
    match query {
        Query::Genres => genres(&client.genres().await?),
        Query::Genre(id, page) => listing(&client.genre(id, *page).await?, *page, false),
        Query::Schedule => schedule(&client.schedule().await?),
        Query::Catalog(section, page) => {
            listing(&client.catalog_listing(section, *page).await?, *page, true)
        }
        Query::Home(section, page) => {
            listing(&client.home_page(section, *page).await?, *page, false)
        }
        Query::ExportSetup => Ok(Results::default()),
        Query::Export(config) => {
            let job = batch::Export {
                directory: store.data_dir().join("exports"),
                ..config.clone()
            };
            Ok(Results {
                report: Some(batch::run(client, &job).await?),
                ..Default::default()
            })
        }
    }
}

fn genres(data: &Value) -> Result<Results, String> {
    let mut seen = HashSet::new();
    let genres = data
        .as_array()
        .ok_or("invalid_data")?
        .iter()
        .filter_map(|item| {
            let id = display::field(item, &["slug", "id"])
                .map(str::to_owned)
                .or_else(|| item["id"].as_u64().map(|id| id.to_string()))?;
            if !valid_genre(&id) || !seen.insert(id.clone()) {
                return None;
            }
            let name = display::field(item, &["name", "title"])
                .or_else(|| display::field(&item["titles"], &["vi", "en", "ja"]))
                .unwrap_or(&id)
                .to_owned();
            Some((id, name))
        })
        .collect();
    Ok(Results {
        genres,
        ..Default::default()
    })
}

fn valid_genre(id: &str) -> bool {
    !id.trim().is_empty()
        && !id.contains(['/', '?', '#', '\\'])
        && !id.contains("..")
        && !id.contains(char::is_control)
}

fn schedule(data: &Value) -> Result<Results, String> {
    let mut schedule = Vec::new();
    for day in data.as_array().ok_or("invalid_data")? {
        let Some(label) = display::field(day, &["day"]) else {
            continue;
        };
        let cards = day["animes"]
            .as_array()
            .ok_or("invalid_data")?
            .iter()
            .filter_map(|item| {
                let mut card = display::card(item, display::field(item, &["id"])?);
                if let Some(time) = display::field(item, &["time", "airingTime", "airingDelay"]) {
                    card.meta = if card.meta.is_empty() {
                        time.into()
                    } else {
                        format!("{time} · {}", card.meta)
                    };
                }
                Some(card)
            })
            .collect();
        schedule.push((label.into(), cards));
    }
    Ok(Results {
        schedule,
        ..Default::default()
    })
}

fn listing(data: &Value, page: u32, catalog: bool) -> Result<Results, String> {
    let crate::protocol::Reply::Page { cards, next } = display::page(data, catalog)? else {
        return Err("invalid_data".into());
    };
    let pagination = &data["pagination"];
    let total_pages = pagination["totalPages"]
        .as_u64()
        .and_then(|n| u32::try_from(n).ok());
    let next = if catalog {
        next.filter(|&p| p > page && total_pages.is_none_or(|last| p <= last))
    } else {
        // The home and genre endpoints return plain arrays without page bounds.
        page.checked_add(1).filter(|_| !cards.is_empty())
    };
    Ok(Results {
        cards,
        next,
        total_pages,
        total_items: pagination["totalItems"].as_u64(),
        ..Default::default()
    })
}

#[cfg(feature = "demo")]
pub fn demo(query: Query) -> Results {
    let mut result = Results::default();
    match query {
        Query::Genres => {
            result.genres = ["Hành động", "Phiêu lưu", "Học đường", "Tình cảm"]
                .into_iter()
                .enumerate()
                .map(|(id, name)| (id.to_string(), name.into()))
                .collect()
        }
        Query::Schedule => {
            result.schedule = (0..7)
                .map(|i| {
                    let day = if i == 6 {
                        "Chủ nhật".into()
                    } else {
                        format!("Thứ {}", i + 2)
                    };
                    let cards = (0..3)
                        .map(|j| {
                            let mut card = crate::demo::card(i * 3 + j);
                            card.meta = format!("{}h30 · {}", j + 18, card.meta);
                            card
                        })
                        .collect();
                    (day, cards)
                })
                .collect()
        }
        Query::Catalog(_, page) | Query::Home(_, page) | Query::Genre(_, page) => {
            let start = if page == 1 { 0 } else { 12 };
            result.cards = (start..start + 12).map(crate::demo::card).collect();
            result.next = (page == 1).then_some(2);
            result.total_pages = Some(2);
            result.total_items = Some(24);
        }
        Query::Export(_) | Query::ExportSetup => {}
    }
    result
}
