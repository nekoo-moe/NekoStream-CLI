//! Optional metadata enrichment. Deadlines and cache misses never fail provider work.
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::sync::Mutex;

#[derive(Clone)]
pub struct MetadataClient {
    http: reqwest::Client,
    cache: Arc<Mutex<HashMap<String, (Instant, Value)>>>,
    next_anilist: Arc<Mutex<Instant>>,
    next_jikan: Arc<Mutex<Instant>>,
    anilist_url: String,
    jikan_url: String,
}
impl Default for MetadataClient {
    fn default() -> Self {
        Self::new()
    }
}
impl MetadataClient {
    pub fn new() -> Self {
        Self::with_endpoints(
            "https://graphql.anilist.co".into(),
            "https://api.jikan.moe/v4/anime".into(),
        )
    }
    pub fn with_endpoints(anilist_url: String, jikan_url: String) -> Self {
        Self {
            http: reqwest::Client::new(),
            cache: Arc::new(Mutex::new(HashMap::new())),
            next_anilist: Arc::new(Mutex::new(Instant::now())),
            next_jikan: Arc::new(Mutex::new(Instant::now())),
            anilist_url,
            jikan_url,
        }
    }
    async fn pace(next: &Mutex<Instant>, spacing: Duration) {
        let when = {
            let mut next = next.lock().await;
            let when = (*next).max(Instant::now());
            *next = when + spacing;
            when
        };
        tokio::time::sleep_until(when.into()).await;
    }
    pub async fn lookup(&self, title: &str, title_alt: Option<&str>) -> Value {
        let key = format!(
            "{}|{}",
            title.to_lowercase(),
            title_alt.unwrap_or_default().to_lowercase()
        );
        let mapped = crate::parsers::lookup_vietnamese_title(title)
            .or_else(|| title_alt.and_then(crate::parsers::lookup_vietnamese_title));
        let mut variants = Vec::new();
        for text in [mapped.as_deref(), title_alt, Some(title)]
            .into_iter()
            .flatten()
        {
            for variant in text.split(',').map(str::trim) {
                let uppercase_acronym =
                    variant.len() <= 5 && variant.chars().all(|c| c.is_ascii_uppercase());
                if variant.chars().count() >= 4
                    && !uppercase_acronym
                    && !variants
                        .iter()
                        .any(|v: &String| v.to_lowercase() == variant.to_lowercase())
                {
                    variants.push(variant.to_owned());
                }
            }
        }
        if variants.is_empty() {
            return json!({});
        }
        if let Some((time, value)) = self.cache.lock().await.get(&key)
            && time.elapsed() < Duration::from_secs(86400)
        {
            return value.clone();
        }
        let value = tokio::time::timeout(Duration::from_millis(3500), self.fetch(&variants))
            .await
            .unwrap_or_else(|_| json!({}));
        let mut cache = self.cache.lock().await;
        if cache.len() >= 256 {
            cache.retain(|_, (time, _)| time.elapsed() < Duration::from_secs(3600));
            if cache.len() >= 256 {
                cache.clear();
            }
        }
        cache.insert(key, (Instant::now(), value.clone()));
        value
    }
    async fn fetch(&self, variants: &[String]) -> Value {
        let query = "query($search:String){Page(page:1,perPage:8){media(search:$search,type:ANIME){id idMal title{romaji english native} synonyms description coverImage{extraLarge large} bannerImage averageScore genres status episodes studios(isMain:true){nodes{name}}}}}";
        for variant in variants {
            Self::pace(&self.next_anilist, Duration::from_millis(1100)).await;
            let response = self
                .http
                .post(&self.anilist_url)
                .timeout(Duration::from_secs(2))
                .json(&json!({"query":query,"variables":{"search":clean_title(variant)}}))
                .send()
                .await;
            if let Ok(response) = response
                && response.status().is_success()
                && let Ok(body) = response.json::<Value>().await
                && let Some(media) = body["data"]["Page"]["media"].as_array()
                && let Some(best) = best_match(media, variants)
            {
                return map_anilist(best);
            }
        }
        // Cover fallback is optional, never used as a provider/stream source.
        Self::pace(&self.next_jikan, Duration::from_millis(1100)).await;
        let response = self
            .http
            .get(&self.jikan_url)
            .query(&[("q", variants[0].as_str()), ("limit", "1")])
            .timeout(Duration::from_millis(1200))
            .send()
            .await;
        if let Ok(response) = response
            && response.status().is_success()
            && let Ok(body) = response.json::<Value>().await
        {
            let first = &body["data"][0];
            if let Some(image) = first["images"]["webp"]["large_image_url"]
                .as_str()
                .or_else(|| first["images"]["jpg"]["large_image_url"].as_str())
            {
                return json!({"cover":image});
            }
        }
        json!({})
    }
    pub async fn enrich(&self, mut detail: Value) -> Value {
        let title = detail["title"].as_str().unwrap_or_default().to_owned();
        let alternate = detail["titleAlt"].as_str().map(str::to_owned);
        let extra = self.lookup(&title, alternate.as_deref()).await;
        if !detail.is_object() {
            return detail;
        }
        for field in ["cover", "banner"] {
            if let Some(value) = extra.get(field) {
                detail[field] = value.clone();
            }
        }
        let description = detail["description"].as_str().unwrap_or_default();
        if (description.is_empty()
            || description.ends_with("...")
            || description.chars().count() < 80)
            && let Some(text) = extra["synopsis"].as_str()
        {
            detail["description"] = text.into();
            detail["descriptionEn"] = text.into();
        }
        if detail["genres"].as_array().is_none_or(Vec::is_empty)
            && let Some(genres) = extra["genres"].as_array().filter(|v| !v.is_empty())
        {
            detail["genres"] = json!(genres);
            detail["tags"] = json!(genres);
        }
        if detail["status"].as_str().is_none_or(str::is_empty)
            && let Some(value) = extra.get("status")
        {
            detail["status"] = value.clone();
        }
        if detail["episodeCount"].as_f64().unwrap_or_default() == 0.0
            && let Some(value) = extra.get("episodes")
        {
            detail["episodeCount"] = value.clone();
        }
        detail
    }
}

fn replace(input: &str, pattern: &str, replacement: &str) -> String {
    regex::Regex::new(pattern).map_or_else(
        |_| input.to_owned(),
        |re| re.replace_all(input, replacement).into_owned(),
    )
}
fn clean_title(value: &str) -> String {
    let value = replace(
        value,
        r"(?i)\s*(vietsub|thuyết minh|lồng tiếng|fhd|hd|full|tập [0-9]+)",
        "",
    );
    let value = replace(&value, r"(?i)\s*(phần|season|ss|mùa)\s*[0-9]+", "");
    let value = replace(&value, r"[△▽★☆♪♫]", "");
    let value = replace(&value, r"\s*\([^)]+\)\s*", " ");
    replace(&replace(&value, r"\s*\[[^\]]+\]\s*", " "), r"\s+", " ")
        .trim()
        .to_owned()
}
fn normalize(value: &str) -> String {
    replace(
        &replace(&value.to_lowercase(), r"[△▽★☆♪♫]", ""),
        r"[^A-Za-z0-9_\s]",
        "",
    )
    .split_whitespace()
    .collect::<Vec<_>>()
    .join(" ")
}
fn best_match<'a>(media: &'a [Value], queries: &[String]) -> Option<&'a Value> {
    let terms: Vec<String> = queries
        .iter()
        .map(|q| normalize(&clean_title(q)))
        .filter(|q| !q.is_empty())
        .collect();
    let mut best = None;
    let mut best_score = 15.0;
    for anime in media {
        let romaji = normalize(anime["title"]["romaji"].as_str().unwrap_or_default());
        let english = normalize(anime["title"]["english"].as_str().unwrap_or_default());
        let native = normalize(anime["title"]["native"].as_str().unwrap_or_default());
        let synonyms: Vec<String> = anime["synonyms"]
            .as_array()
            .map(|v| v.iter().filter_map(Value::as_str).map(normalize).collect())
            .unwrap_or_default();
        let mut score = 0.0;
        for term in &terms {
            if [&romaji, &english, &native]
                .into_iter()
                .chain(synonyms.iter())
                .any(|name| !name.is_empty() && name == term)
            {
                score += 100.0;
            }
            if !romaji.is_empty() && (romaji.contains(term) || term.contains(&romaji)) {
                score += 50.0;
            }
            if !english.is_empty() && (english.contains(term) || term.contains(&english)) {
                score += 40.0;
            }
            for synonym in &synonyms {
                if synonym == term {
                    score += 70.0;
                } else if synonym.contains(term) || term.contains(synonym) {
                    score += 25.0;
                }
            }
            let words: Vec<&str> = term.split(' ').filter(|w| w.len() > 2).collect();
            let anime_words: Vec<&str> = romaji.split(' ').filter(|w| w.len() > 2).collect();
            if !words.is_empty() && !anime_words.is_empty() {
                let overlap = words.iter().filter(|w| anime_words.contains(w)).count();
                score +=
                    (overlap as f64 / words.len().max(anime_words.len()) as f64 * 40.0).round();
            }
        }
        score += anime["averageScore"].as_f64().unwrap_or_default() / 20.0;
        if score > best_score {
            best_score = score;
            best = Some(anime);
        }
    }
    best
}
pub fn map_anilist(media: &Value) -> Value {
    let mut result = json!({});
    for (source, target) in [
        ("id", "anilistId"),
        ("idMal", "malId"),
        ("bannerImage", "banner"),
        ("genres", "genres"),
        ("status", "status"),
        ("episodes", "episodes"),
        ("averageScore", "score"),
    ] {
        if let Some(value) = media.get(source).filter(|v| !v.is_null()) {
            result[target] = value.clone();
        }
    }
    if let Some(cover) = media["coverImage"]["extraLarge"]
        .as_str()
        .or_else(|| media["coverImage"]["large"].as_str())
    {
        result["cover"] = cover.into();
    }
    if let Some(text) = media["description"].as_str() {
        let value = replace(&replace(text, r"(?i)<br\s*/?>|</p>", " "), r"<[^>]+>", "");
        let value = value
            .replace("&quot;", "\"")
            .replace("&#039;", "'")
            .replace("&apos;", "'")
            .replace("&amp;", "&")
            .replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&nbsp;", " ");
        result["synopsis"] = replace(&value, r"\s+", " ").trim().into();
    }
    if let Some(studios) = media["studios"]["nodes"].as_array() {
        result["studios"] = studios
            .iter()
            .filter_map(|v| v.get("name").cloned())
            .collect::<Vec<_>>()
            .into();
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mapping_does_not_emit_nulls_or_invent_provider_fields() {
        let value = map_anilist(
            &json!({"id":7,"bannerImage":null,"coverImage":{"extraLarge":"https://image.example/cover"},"averageScore":85,"tags":[{"name":"Space","isMediaSpoiler":false},{"name":"Ending","isMediaSpoiler":true}]}),
        );
        assert_eq!(value["score"], 85);
        assert!(value.get("tags").is_none());
        assert!(value.get("banner").is_none());
    }
    #[test]
    fn confident_title_matching_rejects_unrelated_results() -> Result<(), String> {
        let results = vec![
            json!({"id":1,"title":{"romaji":"Unrelated Show"},"averageScore":100}),
            json!({"id":2,"title":{"romaji":"One Piece"},"synonyms":["Pirates"],"averageScore":80}),
        ];
        let best =
            best_match(&results, &["One Piece Vietsub".into()]).ok_or("Expected title match")?;
        assert_eq!(best["id"], 2);
        assert!(best_match(&results, &["Totally Different".into()]).is_none());
        assert_eq!(clean_title("One Piece (TV) Vietsub"), "One Piece");
        Ok(())
    }
    #[tokio::test]
    async fn unavailable_enrichment_keeps_original_detail() {
        let client = MetadataClient::with_endpoints(
            "http://127.0.0.1:1".into(),
            "http://127.0.0.1:1".into(),
        );
        let original =
            json!({"id":"original","title":"Synthetic","description":"provider","rating":9});
        assert_eq!(client.enrich(original.clone()).await, original);
    }
}
