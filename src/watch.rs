//! Shared playback preparation and local history for the CLI and desktop.
use crate::{playback, storage::Storage};
use serde_json::{Value, json};

pub struct Selection<'a> {
    pub anime_id: &'a str,
    pub detail: &'a Value,
    pub episode: &'a Value,
    pub server: &'a Value,
}

impl Selection<'_> {
    fn title(&self) -> &str {
        self.detail["title"].as_str().unwrap_or(self.anime_id)
    }

    fn episode_title(&self) -> String {
        self.episode["title"]
            .as_str()
            .map(str::to_owned)
            .unwrap_or_else(|| format!("Tập {}", self.episode["number"]))
    }
}

pub fn episode_ref(episode: &Value) -> Result<&str, String> {
    episode["href"]
        .as_str()
        .filter(|href| !href.is_empty())
        .or_else(|| episode["id"].as_str())
        .ok_or_else(|| "stream_not_found: tập phim thiếu id/href".into())
}

pub fn prepare(
    mut source: Value,
    selection: &Selection<'_>,
    quality: Option<&str>,
) -> Result<Value, String> {
    if let Some(quality) = quality
        && source.is_object()
    {
        source["quality"] = json!(quality);
        if let Some(url) = source["qualities"]
            .as_array()
            .and_then(|qualities| qualities.iter().find(|entry| entry["quality"] == quality))
            .and_then(|entry| entry["url"].as_str())
            .map(str::to_owned)
        {
            source["url"] = json!(url);
        }
    }
    playback::validate_stream(&source)?;
    source["title"] = json!(selection.title());
    source["episodeTitle"] = json!(selection.episode_title());
    source["episodeNumber"] = selection.episode["number"].clone();
    source["serverName"] = selection.server["name"].clone();
    Ok(source)
}

pub fn record(store: &Storage, provider: &str, selection: &Selection<'_>) -> Result<(), String> {
    store.save_history_entry(json!({
        "provider": provider,
        "animeId": selection.anime_id,
        "animeTitle": selection.title(),
        "episodeId": selection.episode["id"],
        "episodeTitle": selection.episode_title()
    }))
}

/// Return a non-negative integral episode number. Provider parsers may encode
/// episode 1 as JSON `1.0`, while fractional specials retain their fractional
/// value and are deliberately excluded from numeric ordering.
pub fn episode_number(value: &Value) -> Option<u32> {
    value
        .as_f64()
        .filter(|n| n.is_finite() && n.fract() == 0.0 && *n >= 0.0 && *n <= f64::from(u32::MAX))
        .map(|n| n as u32)
}

/// Match the CLI's auto-next semantics. AnimeHay and AnimeTVN expose special
/// episodes in provider order, so the next array item is authoritative. The
/// other providers use the next greater integral episode number and skip
/// fractional specials that cannot be ordered safely as numbered episodes.
pub fn next_episode(provider: &str, episodes: &[Value], index: usize) -> Option<usize> {
    let current = episodes.get(index)?;
    if matches!(provider, "animehay" | "animetvn") {
        return (index + 1 < episodes.len()).then_some(index + 1);
    }
    let current_number = episode_number(&current["number"])?;
    episodes.iter().position(|episode| {
        episode_number(&episode["number"]).is_some_and(|number| number > current_number)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefers_nonempty_href() {
        assert_eq!(
            episode_ref(&json!({"href":"/watch/example", "id":"42"})).unwrap(),
            "/watch/example"
        );
        assert_eq!(episode_ref(&json!({"href":"", "id":"42"})).unwrap(), "42");
        assert_eq!(episode_ref(&json!({"id":"42"})).unwrap(), "42");
        assert!(episode_ref(&json!({"href":""})).is_err());
    }

    #[test]
    fn quality_matches_cli() {
        let selection = Selection {
            anime_id: "anime-42",
            detail: &json!({"title":"Example"}),
            episode: &json!({"id":"42", "number":4, "title":"Tập bốn"}),
            server: &json!({"name":"HDX"}),
        };
        let source = json!({
            "url":"https://example.com/default",
            "qualities":[{"quality":"720p", "url":"https://example.com/720"}]
        });
        let prepared = prepare(source.clone(), &selection, Some("720p")).unwrap();
        assert_eq!(prepared["url"], "https://example.com/720");
        assert_eq!(prepared["quality"], "720p");
        assert_eq!(prepared["title"], "Example");
        assert_eq!(prepared["episodeTitle"], "Tập bốn");
        assert_eq!(prepared["episodeNumber"], 4);
        assert_eq!(prepared["serverName"], "HDX");

        let unmatched = prepare(source.clone(), &selection, Some("1080p")).unwrap();
        assert_eq!(unmatched["url"], source["url"]);
        assert_eq!(unmatched["quality"], "1080p");
        let unchanged = prepare(source, &selection, None).unwrap();
        assert_eq!(unchanged["url"], "https://example.com/default");
        assert!(unchanged.get("quality").is_none());
    }

    #[test]
    fn episode_number_accepts_integral_json_float_only() {
        assert_eq!(episode_number(&json!(1.0)), Some(1));
        assert_eq!(episode_number(&json!(0)), Some(0));
        assert_eq!(episode_number(&json!(1.5)), None);
        assert_eq!(episode_number(&json!(-1)), None);
        assert_eq!(episode_number(&json!(4294967296_u64)), None);
    }

    #[test]
    fn next_episode_preserves_special_order_for_account_providers() {
        let episodes = vec![
            json!({"id":"1","number":1.0}),
            json!({"id":"s","number":1.5}),
            json!({"id":"2","number":2}),
            json!({"id":"ova"}),
        ];
        for provider in ["animehay", "animetvn"] {
            assert_eq!(next_episode(provider, &episodes, 0), Some(1));
            assert_eq!(next_episode(provider, &episodes, 1), Some(2));
            assert_eq!(next_episode(provider, &episodes, 2), Some(3));
            assert_eq!(next_episode(provider, &episodes, 3), None);
        }
        for provider in ["animevietsub", "anime47"] {
            assert_eq!(next_episode(provider, &episodes, 0), Some(2));
            assert_eq!(next_episode(provider, &episodes, 1), None);
            assert_eq!(next_episode(provider, &episodes, 2), None);
            assert_eq!(next_episode(provider, &episodes, 3), None);
        }
    }
}
