use std::collections::HashSet;

use crate::protocol::{Card, HistoryItem};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DetailMode {
    Drawer,
    Full,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layout {
    pub featured: usize,
    pub regular: usize,
    pub resume: usize,
    pub detail: DetailMode,
}

pub fn layout(width: f32) -> Layout {
    // Include room for the navigation rail, margins and gaps in each estimate.
    let columns = |stride: f32| (width / stride).round().max(1.) as usize;
    Layout {
        featured: columns(270.),
        regular: columns(205.),
        resume: columns(165.),
        detail: if width >= 1100. {
            DetailMode::Drawer
        } else {
            DetailMode::Full
        },
    }
}

#[derive(Debug, Default)]
pub struct Feed {
    pub featured: Vec<Card>,
    pub regular: Vec<Card>,
    pub resume: Vec<HistoryItem>,
    pub updates: Vec<Card>,
    pub groups: usize,
}

/// Builds a discovery feed from listings and history for the same provider.
pub fn build_feed<'a>(
    trending: &[Card],
    latest: &[Card],
    history: impl IntoIterator<Item = &'a HistoryItem>,
    layout: Layout,
    group: usize,
) -> Feed {
    let mut seen = HashSet::new();
    let mut resume = Vec::new();
    for entry in history {
        if seen.insert(entry.card.id.as_str()) && resume.len() < layout.resume {
            resume.push(entry.clone());
        }
    }
    let mut trending = trending.iter();
    let mut new_releases = latest.iter();
    let mut recommendations = Vec::new();

    loop {
        let before = recommendations.len();
        for _ in 0..2 {
            if let Some(card) = trending.find(|card| seen.insert(card.id.as_str())) {
                recommendations.push(card);
            }
        }
        if let Some(card) = new_releases.find(|card| seen.insert(card.id.as_str())) {
            recommendations.push(card);
        }
        if recommendations.len() == before {
            break;
        }
    }

    let mut feed = Feed::default();
    let group_size = layout.featured.saturating_add(layout.regular);
    if group_size > 0 {
        let mut groups = recommendations.chunks(group_size);
        feed.groups = groups.len();
        let group = group.min(feed.groups.saturating_sub(1));
        if let Some(cards) = groups.nth(group) {
            let (featured, regular) = cards.split_at(layout.featured.min(cards.len()));
            feed.featured = featured.iter().map(|&card| card.clone()).collect();
            feed.regular = regular.iter().map(|&card| card.clone()).collect();
        }
    }

    let mut displayed: HashSet<_> = feed
        .featured
        .iter()
        .chain(&feed.regular)
        .map(|card| card.id.as_str())
        .collect();
    feed.resume = resume;
    displayed.extend(feed.resume.iter().map(|entry| entry.card.id.as_str()));
    feed.updates = latest
        .iter()
        .filter(|card| displayed.insert(card.id.as_str()))
        .cloned()
        .collect();
    feed
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEST_LAYOUT: Layout = Layout {
        featured: 2,
        regular: 3,
        resume: 5,
        detail: DetailMode::Full,
    };

    fn cards(ids: &[&str]) -> Vec<Card> {
        ids.iter()
            .map(|id| Card {
                id: (*id).into(),
                ..Card::default()
            })
            .collect()
    }

    fn history(ids: &[&str]) -> Vec<HistoryItem> {
        cards(ids)
            .into_iter()
            .map(|card| HistoryItem {
                card,
                episode_id: String::from("3"),
            })
            .collect()
    }

    fn ids(cards: &[Card]) -> Vec<&str> {
        cards.iter().map(|card| card.id.as_str()).collect()
    }

    #[test]
    fn layout_boundary() {
        for (width, featured, regular, resume, detail) in [
            (800.0, 3, 4, 5, DetailMode::Full),
            (1099.0, 4, 5, 7, DetailMode::Full),
            (1100.0, 4, 5, 7, DetailMode::Drawer),
            (1360.0, 5, 7, 8, DetailMode::Drawer),
            (1600.0, 6, 8, 10, DetailMode::Drawer),
            (1920.0, 7, 9, 12, DetailMode::Drawer),
            (2560.0, 9, 12, 16, DetailMode::Drawer),
        ] {
            assert_eq!(
                layout(width),
                Layout {
                    featured,
                    regular,
                    resume,
                    detail,
                }
            );
        }
    }

    #[test]
    fn feed_deduplicates_and_filters_seen() {
        let feed = build_feed(
            &cards(&["A", "B", "C", "D"]),
            &cards(&["B", "E", "F"]),
            &history(&["A"]),
            TEST_LAYOUT,
            0,
        );
        assert_eq!(ids(&feed.featured), ["B", "C"]);
        assert_eq!(ids(&feed.regular), ["E", "D", "F"]);
        assert_eq!(feed.groups, 1);
        assert!(feed.updates.is_empty());
        assert_eq!(feed.resume[0].episode_id, "3");
    }

    #[test]
    fn feed_works_with_either_listing_unavailable() {
        let source = cards(&["A", "B", "A", "C"]);
        for (trending, latest) in [(&source[..], &[][..]), (&[][..], &source[..])] {
            let feed = build_feed(trending, latest, &[], TEST_LAYOUT, 0);
            assert_eq!(ids(&feed.featured), ["A", "B"]);
            assert_eq!(ids(&feed.regular), ["C"]);
            assert!(feed.resume.is_empty());
        }
    }

    #[test]
    fn provider_feeds_keep_history_independent() {
        let trending = cards(&["42"]);
        let layout = layout(800.0);
        let first = build_feed(&trending, &[], &history(&["42"]), layout, 0);
        let second = build_feed(&trending, &[], &[], layout, 0);

        assert!(first.featured.is_empty());
        assert_eq!(ids(&second.featured), ["42"]);
    }

    #[test]
    fn feed_clamps_to_last_group_and_updates_use_current_group() {
        let feed = build_feed(
            &cards(&["A", "B", "C", "D", "E"]),
            &cards(&["F", "G", "G", "H"]),
            &history(&["H"]),
            TEST_LAYOUT,
            usize::MAX,
        );
        assert_eq!(feed.groups, 2);
        assert_eq!(ids(&feed.featured), ["G", "E"]);
        assert!(feed.regular.is_empty());
        assert_eq!(ids(&feed.updates), ["F"]);
    }

    #[test]
    fn feed_retains_updates_beyond_displayed_history() {
        let latest = cards(&["A", "B", "C", "D", "E", "F", "F"]);
        let feed = build_feed(
            &latest,
            &latest,
            &history(&["A", "B", "C", "D", "E", "F"]),
            TEST_LAYOUT,
            0,
        );
        assert_eq!(feed.groups, 0);
        assert!(feed.featured.is_empty() && feed.regular.is_empty());
        assert_eq!(feed.resume.len(), 5);
        assert_eq!(ids(&feed.updates), ["F"]);
    }
}
