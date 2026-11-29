//! Recorded Anime47 parser behavior. Runtime adapters repair legacy reversed URL arguments.
#![forbid(unsafe_code)]
use regex::Regex;
use scraper::{ElementRef, Html, Selector};
use serde_json::{Value, json};
use std::collections::HashSet;
fn re(p: &str) -> Regex {
    Regex::new(p).unwrap_or_else(|_| unreachable!("constant regex"))
}
fn s(v: &Value) -> String {
    match v {
        Value::Null => "null".into(),
        Value::String(s) => s.clone(),
        Value::Object(o) if o.get("$undefined") == Some(&json!(true)) => "undefined".into(),
        Value::Object(_) => "[object Object]".into(),
        Value::Array(a) => a.iter().map(s).collect::<Vec<_>>().join(","),
        _ => v.to_string(),
    }
}
fn truth(v: &Value) -> bool {
    !v.is_null()
        && v != &json!(false)
        && v != &json!("")
        && v != &json!(0)
        && v.get("$undefined") != Some(&json!(true))
}
fn pick(v: &Value, keys: &[&str]) -> Value {
    keys.iter()
        .map(|k| &v[*k])
        .find(|v| truth(v))
        .cloned()
        .unwrap_or(json!(""))
}
fn abs(base: &str, input: &str) -> String {
    let v = input.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}');
    if v.is_empty() {
        String::new()
    } else if v.starts_with("http://") || v.starts_with("https://") {
        v.into()
    } else if v.starts_with("//") {
        format!("https:{v}")
    } else {
        format!(
            "{}/{}",
            base.trim_end_matches('/'),
            v.trim_start_matches('/')
        )
    }
}
fn decode(v: &str) -> String {
    let mut s = v
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#039;", "'")
        .replace("&#x27;", "'")
        .replace("&#x2F;", "/")
        .replace("&#47;", "/")
        .replace("&nbsp;", " ");
    s = re(r"&#([0-9]+);")
        .replace_all(&s, |c: &regex::Captures| {
            let n = c[1].parse::<u64>().unwrap_or(0) as u16;
            String::from_utf16_lossy(&[n])
        })
        .into_owned();
    s = re(r"&#x([0-9a-fA-F]+);")
        .replace_all(&s, |c: &regex::Captures| {
            let n = u64::from_str_radix(&c[1], 16).unwrap_or(0) as u16;
            String::from_utf16_lossy(&[n])
        })
        .into_owned();
    s.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}')
        .into()
}
fn nodes<'a>(root: ElementRef<'a>, p: &str) -> Vec<ElementRef<'a>> {
    Selector::parse(p)
        .map(|s| root.select(&s).collect())
        .unwrap_or_default()
}
fn txt(root: ElementRef<'_>, p: &str) -> String {
    nodes(root, p)
        .first()
        .map(|e| e.text().collect::<String>().trim().to_owned())
        .unwrap_or_default()
}
fn attr(root: ElementRef<'_>, p: &str, k: &str) -> String {
    nodes(root, p)
        .first()
        .and_then(|e| e.attr(k))
        .unwrap_or("")
        .into()
}
fn num(v: &Value) -> f64 {
    s(v).parse().unwrap_or(0.0)
}
fn optional(o: &mut Value, k: &str, v: Value) {
    if truth(&v) {
        o[k] = v;
    }
}
pub fn extract_initial_state(html: String) -> Result<Option<Value>, String> {
    let Some(start) = html.find("window.__INITIAL_STATE__=") else {
        return Ok(None);
    };
    let Some(i) = html[start + 25..].find('{').map(|i| i + start + 25) else {
        return Ok(None);
    };
    let mut de = serde_json::Deserializer::from_str(&html[i..]).into_iter::<Value>();
    Ok(de.next().and_then(Result::ok))
}
pub fn parse_id_from_url(url: String) -> Result<String, String> {
    let clean = url.strip_suffix(".html").unwrap_or(&url);
    let clean = clean.strip_suffix('/').unwrap_or(clean);
    for p in [r"/phim/([^/]+)", r"/xem-phim/([^/]+)", r"/([^/]+)$"] {
        if let Some(c) = re(p).captures(clean) {
            return Ok(c[1].into());
        }
    }
    Ok(url)
}
pub fn normalize_anime_id_from_link(link: String, base_url: String) -> Result<String, String> {
    let n = abs(&base_url, &link);
    if let Some(c) = re(r"(?i)/phim/([^/]+)/m([0-9]+)\.html").captures(&n) {
        return Ok(format!("{}-m{}", &c[1], &c[2]));
    }
    if let Some(c) = re(r"(?i)/phim/([^/?#]+)").captures(&n) {
        return Ok(re(r"(?i)\.html$").replace(&c[1], "").into_owned());
    }
    parse_id_from_url(n)
}
pub fn extract_lists_from_state(state: Option<Value>) -> Result<Vec<Vec<Value>>, String> {
    let mut out = Vec::new();
    if let Some(q) = state
        .as_ref()
        .and_then(|v| v.pointer("/queryCache/queries"))
        .and_then(Value::as_array)
    {
        for v in q {
            let d = &v["state"]["data"];
            if let Some(a) = d
                .as_array()
                .filter(|a| !a.is_empty())
                .or_else(|| d["data"].as_array().filter(|a| !a.is_empty()))
            {
                out.push(a.clone())
            }
        }
    }
    Ok(out)
}
pub fn map_state_anime(item: Value, base_url: String) -> Result<Option<Value>, String> {
    if !item.is_object() && !item.is_array() {
        return Ok(None);
    }
    let id = normalize_anime_id_from_link(
        s(&pick(&item, &["link", "canonical_url", "url"])),
        base_url.clone(),
    )?;
    let title = s(&pick(&item, &["title", "name"])).trim().to_owned();
    if id.is_empty() || title.is_empty() {
        return Ok(None);
    }
    let poster = s(&pick(&item, &["poster", "thumbnail", "image"]));
    let poster = if poster.is_empty() {
        s(&pick(&item["images"], &["poster"]))
    } else {
        poster
    };
    let raw = s(&pick(&item, &["cover"]));
    let cover = if raw.is_empty() || raw.contains("via.placeholder.com") {
        poster.clone()
    } else {
        raw
    };
    let mut o = json!({"id":id,"source":"anime47","title":decode(&title),"thumbnail":abs(&base_url,if poster.is_empty(){&cover}else{&poster}),"cover":abs(&base_url,if cover.is_empty(){&poster}else{&cover})});
    if let Some(t) = item["titles"].as_array().and_then(|a| {
        a.iter()
            .map(|v| s(&pick(v, &["title"])))
            .find(|t| !t.is_empty() && t != &title)
    }) {
        o["titleAlt"] = json!(t)
    }
    optional(
        &mut o,
        "status",
        json!(s(&pick(&item, &["status", "badgeRating"])).trim()),
    );
    for (k, v) in [
        ("rating", num(&pick(&item, &["score", "rating"]))),
        ("year", num(&item["year"])),
        (
            "totalEpisodes",
            num(&pick(
                &json!({"a":item["episodes"]["total"],"b":item["current_episode"]["number"]}),
                &["a", "b"],
            )),
        ),
    ] {
        if v != 0.0 && v.is_finite() {
            o[k] = json!(v)
        }
    }
    Ok(Some(ordered(
        o,
        &[
            "id",
            "source",
            "title",
            "titleAlt",
            "thumbnail",
            "cover",
            "status",
            "rating",
            "year",
            "totalEpisodes",
        ],
    )))
}
pub fn parse_anime_cards_from_html(html: String, base_url: String) -> Result<Vec<Value>, String> {
    let doc = Html::parse_document(&html);
    let root = doc.root_element();
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for a in nodes(root, "a[href*=\"/phim/\"]") {
        let href = a.attr("href").unwrap_or("");
        if !re(r"(?i)/phim/.+/m[0-9]+\.html").is_match(href) {
            continue;
        }
        let id = normalize_anime_id_from_link(href.into(), base_url.clone())?;
        if seen.contains(&id) {
            continue;
        }
        let container = a
            .ancestors()
            .filter_map(ElementRef::wrap)
            .find(|e| {
                matches!(e.value().name(), "article" | "li" | "div")
                    || e.attr("class").is_some_and(|s| {
                        s.split_whitespace()
                            .any(|v| matches!(v, "item" | "card" | "swiper-slide"))
                    })
            })
            .unwrap_or(a);
        let img = nodes(a, "img")
            .first()
            .copied()
            .or_else(|| nodes(container, "img").first().copied());
        let mut title = txt(a, ".anime-title");
        if title.is_empty() {
            title = a.attr("title").unwrap_or("").trim().into()
        }
        if title.is_empty() {
            title = txt(
                container,
                "h1,h2,h3,.title,.name,.text-subtitle1,.text-subtitle2",
            )
        }
        if title.is_empty() {
            title = img.and_then(|i| i.attr("alt")).unwrap_or("").trim().into()
        }
        if title.is_empty() {
            title = re(r"\s+")
                .replace_all(&a.text().collect::<String>(), " ")
                .trim()
                .into();
            title = re(r"(?i)^[0-9]{1,2}([a-z])")
                .replace(&title, "$1")
                .into_owned()
        }
        if title.encode_utf16().count() < 2 {
            continue;
        }
        seen.insert(id.clone());
        let image = img
            .and_then(|i| i.attr("data-src").or_else(|| i.attr("src")))
            .unwrap_or("");
        let mut o = json!({"id":id,"source":"anime47","title":decode(&title),"thumbnail":abs(&base_url,image),"cover":abs(&base_url,image)});
        optional(
            &mut o,
            "status",
            json!(txt(container, ".status,.badge,.episode,.ep")),
        );
        out.push(o)
    }
    Ok(out)
}
pub fn parse_episode_links_from_html(
    html: String,
    anime_id: String,
    base_url: String,
) -> Result<Vec<Value>, String> {
    let doc = Html::parse_document(&html);
    let root = doc.root_element();
    let mut out = Vec::new();
    for a in nodes(
        root,
        "a[href*=\"/xem/\"][href*=\"/ep-\"],a[href*=\"/xem/\"][href*=\"/tap-\"],.episodes-list a,.server-episodes a,a.q-btn[href*=\"/xem/\"]",
    ) {
        let text = a.text().collect::<String>().trim().to_owned();
        if text.is_empty() || re(r"(?i)xem ngay|play_arrow").is_match(&text) {
            continue;
        }
        let href = abs(&base_url, a.attr("href").unwrap_or(""));
        let n = re(r"(?i)/(?:ep|tap)-([0-9]+)")
            .captures(&href)
            .and_then(|c| c[1].parse::<f64>().ok())
            .or_else(|| {
                re(r"([0-9]+)")
                    .captures(&text)
                    .and_then(|c| c[1].parse::<f64>().ok())
            })
            .filter(|n| *n != 0.0)
            .unwrap_or(out.len() as f64 + 1.0);
        out.push(json!({"id":href,"animeId":anime_id,"number":n,"title":text,"source":"anime47","href":href}))
    }
    Ok(out)
}
pub fn get_detail_data(state: Option<Value>) -> Result<Option<Value>, String> {
    Ok(state
        .as_ref()
        .and_then(|v| v.pointer("/queryCache/queries"))
        .and_then(Value::as_array)
        .and_then(|q| {
            q.iter().map(|v| &v["state"]["data"]).find(|v| {
                v.is_object()
                    && truth(&v["title"])
                    && (truth(&v["canonical_url"]) || truth(&v["link"]))
            })
        })
        .cloned())
}
pub fn parse_detail_from_html(
    html: String,
    fallback_id: String,
    detail_url: String,
    base_url: String,
) -> Result<Value, String> {
    let doc = Html::parse_document(&html);
    let root = doc.root_element();
    let mut schema = json!({});
    for script in nodes(root, "script[type=\"application/ld+json\"]") {
        if let Ok(v) = serde_json::from_str::<Value>(&script.inner_html())
            && (v["@type"] == "TVSeries" || v["@type"] == "Movie" || truth(&v["name"]))
        {
            schema = v
        }
    }
    let state = get_detail_data(extract_initial_state(html.clone())?)?.unwrap_or(json!({}));
    let link = if truth(&schema["url"]) {
        s(&schema["url"])
    } else if truth(&state["canonical_url"]) {
        s(&state["canonical_url"])
    } else {
        detail_url
    };
    let id = normalize_anime_id_from_link(link, base_url.clone())?;
    let title = if truth(&schema["name"]) {
        s(&schema["name"])
    } else if truth(&state["title"]) {
        s(&state["title"])
    } else {
        let t = txt(root, "h1,.movie-title,.title");
        if t.is_empty() { fallback_id.clone() } else { t }
    };
    let mut genres = Vec::new();
    let mut add = |v: String| {
        let v = decode(v.trim());
        if v.len() > 1 && !genres.contains(&v) {
            genres.push(v)
        }
    };
    if let Some(g) = schema["genre"].as_array() {
        for v in g {
            add(s(v))
        }
    } else if let Some(g) = schema["genre"].as_str() {
        for v in re(r"[,/|;]+").split(g) {
            add(v.into())
        }
    }
    if let Some(g) = state["genres"].as_array() {
        for v in g {
            add(if v.is_string() {
                s(v)
            } else {
                s(&pick(v, &["name", "title"]))
            })
        }
    }
    for a in nodes(
        root,
        "a[href*=\"/the-loai/\"],a[href*=\"/genre/\"],a[href*=\"/genres/\"]",
    ) {
        add(a.text().collect::<String>())
    }
    let poster = if truth(&schema["image"]) {
        s(&schema["image"])
    } else if truth(&state["poster"]) {
        s(&state["poster"])
    } else {
        let t = attr(
            root,
            "img[src*=\"/poster/\"],.movie-l-img img,.thumbnail img",
            "src",
        );
        if t.is_empty() {
            s(&pick(&state["images"], &["poster"]))
        } else {
            t
        }
    };
    let raw = s(&pick(&state, &["cover"]));
    let cover = if raw.is_empty() || raw.contains("via.placeholder.com") {
        poster.clone()
    } else {
        raw
    };
    let description = if truth(&schema["description"]) {
        schema["description"].clone()
    } else if truth(&state["description"]) {
        state["description"].clone()
    } else {
        json!(txt(
            root,
            ".text-caption,.text-body2,.description,.movie-dd"
        ))
    };
    let mut o = json!({"id":if id.is_empty(){fallback_id}else{id},"source":"anime47","title":decode(&title),"thumbnail":abs(&poster,&base_url),"cover":abs(&cover,&base_url),"description":description,"genres":genres});
    if let Some(t) = state["titles"].as_array().and_then(|a| {
        a.iter()
            .map(|v| s(&pick(v, &["title"])))
            .find(|t| !t.is_empty() && t != &title)
    }) {
        o["titleAlt"] = json!(t)
    }
    optional(
        &mut o,
        "status",
        json!(s(&pick(&state, &["status"])).trim()),
    );
    let mut year = num(&state["year"]);
    if year == 0.0 {
        year = s(&schema["datePublished"])
            .get(..4)
            .and_then(|s| s.parse().ok())
            .unwrap_or(0.0)
    }
    let mut count = num(&state["episodes"]["total"]);
    if count == 0.0 {
        count = num(&schema["numberOfEpisodes"])
    }
    for b in nodes(root, ".q-chip,.q-badge") {
        let t = b.text().collect::<String>().trim().to_owned();
        if re(r"^20[0-9]{2}$").is_match(&t) && year == 0.0 {
            year = t.parse().unwrap_or(0.0)
        }
        if let Some(c) = re(r"(?i)([0-9]+)\s+Episodes?").captures(&t)
            && count == 0.0
        {
            count = c[1].parse().unwrap_or(0.0)
        }
    }
    for (k, n) in [
        ("year", year),
        ("rating", num(&pick(&state, &["score", "rating"]))),
        ("imdbScore", num(&state["malScore"])),
        ("episodeCount", count),
    ] {
        if n != 0.0 && n.is_finite() {
            o[k] = json!(n)
        }
    }
    for key in [
        "titleAlt",
        "status",
        "year",
        "rating",
        "imdbScore",
        "episodeCount",
        "relatedAnime",
    ] {
        if o.get(key).is_none() {
            o[key] = json!({"$undefined": true});
        }
    }
    Ok(ordered(
        o,
        &[
            "id",
            "source",
            "title",
            "titleAlt",
            "thumbnail",
            "cover",
            "description",
            "genres",
            "status",
            "year",
            "rating",
            "imdbScore",
            "episodeCount",
            "relatedAnime",
        ],
    ))
}
fn dedup(mut v: Vec<Value>) -> Vec<Value> {
    let mut seen = HashSet::new();
    v.retain(|v| seen.insert(v["number"].to_string()));
    v.sort_by(|a, b| num(&a["number"]).total_cmp(&num(&b["number"])));
    v
}
pub fn parse_episodes_from_api(
    data: Value,
    anime_id: String,
    base_url: String,
) -> Result<Vec<Value>, String> {
    let mut out = Vec::new();
    if let Some(teams) = data["teams"].as_array() {
        for t in teams {
            if let Some(groups) = t["groups"].as_array() {
                for g in groups {
                    if let Some(eps) = g["episodes"].as_array() {
                        for ep in eps {
                            let n = num(&pick(ep, &["number", "episodeNumber"]));
                            let n = if n == 0.0 { out.len() as f64 + 1.0 } else { n };
                            let link = s(&pick(ep, &["link"]));
                            if !link.is_empty() {
                                let href = abs(&link, &base_url);
                                let title = if truth(&ep["title"]) {
                                    s(&ep["title"])
                                } else {
                                    format!("Tập {n}")
                                };
                                out.push(json!({"id":href,"animeId":anime_id,"number":n,"title":title,"source":"anime47","href":href}))
                            }
                        }
                    }
                }
            }
        }
    } else if let Some(eps) = data["data"].as_array() {
        for ep in eps {
            if !ep.is_object() {
                continue;
            }
            let n = num(&pick(ep, &["name", "number", "episodeNumber"]));
            let n = if n == 0.0 { out.len() as f64 + 1.0 } else { n };
            let href = abs(
                &format!("/xem/{anime_id}/ep-{n}-{}", s(&ep["id"])),
                &base_url,
            );
            out.push(json!({"id":href,"animeId":anime_id,"number":n,"title":format!("Tập {n}"),"source":"anime47","href":href}))
        }
    }
    Ok(dedup(out))
}
pub fn parse_episodes_from_html(
    detail_html: String,
    anime_id: String,
    base_url: String,
    watch_html: Option<String>,
) -> Result<Vec<Value>, String> {
    let state = get_detail_data(extract_initial_state(detail_html.clone())?)?.unwrap_or(json!({}));
    let mut out = Vec::new();
    if let Some(o) = state["latestEpisodes"].as_object() {
        for ep in o.values() {
            let href = abs(&s(&pick(ep, &["link"])), &base_url);
            if href.is_empty() {
                continue;
            }
            let n = num(&pick(ep, &["episodeNumber", "title"]));
            let n = if n == 0.0 { out.len() as f64 + 1.0 } else { n };
            let title = if truth(&ep["title"]) {
                s(&ep["title"])
            } else {
                format!("Tập {n}")
            };
            out.push(json!({"id":href,"animeId":anime_id,"number":n,"title":title,"source":"anime47","href":href}))
        }
    }
    if let Some(w) = watch_html {
        let doc = Html::parse_document(&w);
        for el in nodes(doc.root_element(), "script[type=\"application/ld+json\"]") {
            if let Ok(v) = serde_json::from_str::<Value>(&el.inner_html()) {
                for item in v.as_array().cloned().unwrap_or(vec![v]) {
                    if item["@type"] == "TVEpisode"
                        || item["@type"] == "VideoObject"
                        || (truth(&item["episodeNumber"]) && truth(&item["url"]))
                    {
                        let n = num(&pick(&item, &["episodeNumber", "name"]));
                        if n == 0.0 {
                            continue;
                        }
                        let href = abs(&s(&pick(&item, &["url"])), &base_url);
                        out.push(json!({"id":href,"animeId":anime_id,"number":n,"title":format!("Tập {n}"),"source":"anime47","href":href}))
                    }
                }
            }
        }
        if out.len() < 8 {
            out.extend(parse_episode_links_from_html(
                w,
                anime_id.clone(),
                base_url.clone(),
            )?)
        }
    }
    if out.is_empty() {
        out.extend(parse_episode_links_from_html(
            detail_html,
            anime_id,
            base_url,
        )?)
    }
    Ok(dedup(out))
}
fn ordered(v: Value, keys: &[&str]) -> Value {
    let mut o = serde_json::Map::new();
    for k in keys {
        o.insert(
            (*k).into(),
            v.get(*k)
                .cloned()
                .unwrap_or_else(|| json!({"$undefined":true})),
        );
    }
    Value::Object(o)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn state_and_ids() {
        let v = extract_initial_state(
            "window.__INITIAL_STATE__={\"queryCache\":{\"queries\":[]}};".into(),
        )
        .unwrap();
        assert!(v.is_some());
        assert_eq!(
            normalize_anime_id_from_link(
                "/phim/one-piece/m7667.html".into(),
                "https://anime47.best".into()
            )
            .unwrap(),
            "one-piece-m7667"
        );
    }
    #[test]
    fn cards_and_episodes() {
        let cards=parse_anime_cards_from_html("<article><a href='/phim/one-piece/m7667.html'><img alt='One Piece' src='/poster.jpg'></a></article>".into(),"https://anime47.best".into()).unwrap();
        assert_eq!(cards.len(), 1);
        assert_eq!(cards[0]["title"], "One Piece");
        let eps = parse_episode_links_from_html(
            "<a href='/xem/one-piece/ep-1-22'>Tập 1</a>".into(),
            "one-piece-m7667".into(),
            "https://anime47.best".into(),
        )
        .unwrap();
        assert_eq!(eps[0]["number"], 1.0);
    }
}
