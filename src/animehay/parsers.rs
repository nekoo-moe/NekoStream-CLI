//! AnimeHay's current HTML contract. No provider JavaScript is evaluated here.
use regex::Regex;
use scraper::{ElementRef, Html, Selector};
use serde_json::{Value, json};
use std::{collections::HashSet, sync::LazyLock};
use url::Url;

fn select(pattern: &str) -> Selector {
    Selector::parse(pattern).expect("constant AnimeHay selector")
}
fn text(node: ElementRef<'_>) -> String {
    node.text()
        .flat_map(str::split_whitespace)
        .collect::<Vec<_>>()
        .join(" ")
}
fn value(root: ElementRef<'_>, pattern: &str) -> String {
    root.select(&select(pattern))
        .next()
        .map(text)
        .unwrap_or_default()
}
fn attr(root: ElementRef<'_>, pattern: &str, name: &str) -> String {
    root.select(&select(pattern))
        .next()
        .and_then(|n| n.value().attr(name))
        .unwrap_or_default()
        .into()
}
pub fn absolute(base: &str, raw: &str) -> Option<String> {
    if raw.trim().is_empty() {
        return None;
    }
    Url::parse(base)
        .ok()?
        .join(raw)
        .ok()
        .filter(|url| {
            matches!(url.scheme(), "http" | "https")
                && url.username().is_empty()
                && url.password().is_none()
        })
        .map(Into::into)
}
pub fn identifier(raw: &str) -> String {
    raw.split(['?', '#'])
        .next()
        .unwrap_or(raw)
        .trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or("")
        .trim_end_matches(".html")
        .into()
}
pub fn numeric_id(raw: &str) -> Option<u64> {
    identifier(raw).rsplit('-').next()?.parse().ok()
}
fn number(raw: &str) -> Option<f64> {
    static NUMBER: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"[0-9]+(?:\.[0-9]+)?").expect("constant number"));
    NUMBER.find(raw)?.as_str().parse().ok()
}
fn integer_count(raw: &str) -> Option<u64> {
    static COUNT: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"[0-9][0-9,.]*").expect("constant count"));
    COUNT
        .find(raw)?
        .as_str()
        .replace([',', '.'], "")
        .parse()
        .ok()
}
fn json_variable(html: &str, name: &str) -> Option<Value> {
    let pattern = format!(
        r"(?s)(?:var|let|const)\s+{}\s*=\s*(\{{[^;]*?\}})\s*;",
        regex::escape(name)
    );
    let captures = Regex::new(&pattern).ok()?.captures(html)?;
    serde_json::from_str(&captures[1]).ok()
}
pub fn user(html: &str) -> Value {
    json_variable(html, "$user").filter(|v| v["id"].as_u64().is_some_and(|id| id > 0)).map(|v| {
        json!({"id":v["id"],"nickname":v["nickname"],"avatar":v["avatar"],"isVip":v["is_vip"],"level":v["level"],"exp":v["exp"]})
    }).unwrap_or(Value::Null)
}

fn card(node: ElementRef<'_>, base: &str) -> Option<Value> {
    let link = attr(node, "a.mc__link, a[href*='/thong-tin-phim/']", "href");
    let url = absolute(base, &link)?;
    let title = value(node, ".mc__name");
    let title = if title.is_empty() {
        attr(node, "a[title]", "title")
    } else {
        title
    };
    if title.is_empty() || link.is_empty() {
        return None;
    }
    let label = value(node, ".mc__ep-badge, .mc__watch-text");
    let mut out = json!({"id":identifier(&url),"providerId":numeric_id(&url),"title":title,
        "source":"animehay","url":url,"thumbnail":absolute(base,&attr(node,"img","src")),
        "episodeLabel":label,"latestEpisodeUrl":absolute(base,&attr(node,".mc__ep-badge, .mc__watch","href"))});
    if let Some(n) = number(&value(node, ".mc__score")) {
        out["rating"] = json!(n);
    }
    if let Some((current, total)) = label.split_once('/') {
        out["currentEpisode"] = current
            .parse::<f64>()
            .ok()
            .map_or(Value::Null, |n| json!(n));
        out["totalEpisodes"] = total.parse::<u64>().ok().map_or(Value::Null, |n| json!(n));
    } else if let Some(current) = label
        .strip_prefix("Tập ")
        .and_then(|label| label.trim().parse::<f64>().ok())
        .filter(|number| number.is_finite() && *number >= 0.0)
    {
        out["currentEpisode"] = json!(current);
    }
    Some(out)
}
pub fn cards(html: &str, base: &str) -> Vec<Value> {
    let document = Html::parse_document(html);
    cards_from(&document, base)
}
fn cards_from(document: &Html, base: &str) -> Vec<Value> {
    let mut seen = HashSet::new();
    document
        .select(&select(".mc"))
        .filter_map(|node| card(node, base))
        .filter(|item| seen.insert(item["id"].as_str().unwrap_or("").to_owned()))
        .collect()
}
pub fn pagination(html: &str, page: u32, count: usize) -> Value {
    let document = Html::parse_document(html);
    let root = document.root_element();
    let summary = value(root, ".ah-pag__summary");
    let current_page = summary
        .split('/')
        .next()
        .and_then(|v| v.trim().parse::<u32>().ok())
        .unwrap_or(page);
    let total_pages = summary
        .split('/')
        .nth(1)
        .and_then(|v| v.trim().parse::<u32>().ok())
        .unwrap_or(1);
    let total_text = value(root, ".sp-meta__count, .sp-result-count, .sp-count");
    let total = integer_count(&total_text);
    json!({"currentPage":current_page,"totalPages":total_pages,"totalItems":total,
        "hasNextPage":count>0 && current_page<total_pages,"nextPage":(count>0 && current_page<total_pages).then_some(current_page+1)})
}
pub fn episodes(html: &str, anime_id: &str, base: &str) -> Vec<Value> {
    let document = Html::parse_document(html);
    episodes_from(&document, anime_id, base)
}
fn episodes_from(document: &Html, anime_id: &str, base: &str) -> Vec<Value> {
    let mut seen = HashSet::new();
    let mut out: Vec<_> = document
        .select(&select("a.aim-ep-btn, a.wp-ep"))
        .filter_map(|node| {
            let href = absolute(base, node.value().attr("href")?)?;
            let id = numeric_id(&href)?.to_string();
            if !seen.insert(id.clone()) {
                return None;
            }
            let label = node
                .value()
                .attr("data-no")
                .map(str::to_owned)
                .unwrap_or_else(|| text(node));
            let numeric = label
                .parse::<f64>()
                .ok()
                .filter(|n| n.is_finite() && *n >= 0.0);
            Some(
                json!({"id":id,"animeId":anime_id,"number":numeric,"label":label,
            "title":format!("Tập {label}"),"href":href,"source":"animehay"}),
            )
        })
        .collect();
    // Keep fractional episodes and separately named specials rather than inventing numbers.
    out.reverse();
    out.sort_by(|a, b| match (a["number"].as_f64(), b["number"].as_f64()) {
        (Some(a), Some(b)) => a.total_cmp(&b),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        _ => std::cmp::Ordering::Equal,
    });
    out
}
pub fn detail(html: &str, requested: &str, base: &str) -> Option<Value> {
    let document = Html::parse_document(html);
    let root = document.root_element();
    let title = value(root, "h1.aim-hero__title, h1.ib-title");
    if title.is_empty() {
        return None;
    }
    let canonical = attr(root, "link[rel='canonical']", "href");
    let id = if canonical.contains("/thong-tin-phim/") {
        identifier(&canonical)
    } else {
        identifier(requested)
    };
    let eps = episodes_from(&document, &id, base);
    let alternate = value(root, ".aim-hero__alt-name, .ib-alt");
    let meta = value(root, ".aim-hero__meta, .ib-chips");
    let mut genres = Vec::new();
    let mut genre_details = Vec::new();
    for node in root.select(&select(".aim-hero__cates a, .ib-info .ib-tags a")) {
        let name = text(node);
        genres.push(name.clone());
        genre_details.push(json!({"name":name,"slug":identifier(node.value().attr("href").unwrap_or("")),"url":absolute(base,node.value().attr("href").unwrap_or(""))}));
    }
    let status_label = value(
        root,
        ".aim-status--airing, .aim-status--completed, .aim-status--upcoming, .ib-chip--live, .ib-chip--done, .ib-chip--soon",
    );
    let status = if meta.contains("Hoàn thành") {
        "Completed"
    } else if meta.contains("Đang chiếu") {
        "Ongoing"
    } else if meta.contains("Sắp") {
        "Upcoming"
    } else {
        "Unknown"
    };
    static YEAR: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\b(?:19|20)\d{2}\b").expect("constant year"));
    let year = YEAR
        .find(&meta)
        .and_then(|m| m.as_str().parse::<u32>().ok());
    static TOTAL: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)(?:\d+|\?\?)\s*/\s*(\d+)\s*tập|\b(\d+)\s*tập").expect("constant episodes")
    });
    let total = TOTAL
        .captures(&meta)
        .and_then(|c| c.get(1).or_else(|| c.get(2))?.as_str().parse::<u32>().ok());
    let count_text = value(root, ".aim-meta-score__count, .ib-chip--score small");
    let rating_count = integer_count(&count_text);
    let score = value(root, ".aim-meta-score, .ib-chip--score");
    let description_html = root
        .select(&select("#aim-desc-content, .aim-desc__content"))
        .next()
        .map(|n| n.inner_html())
        .unwrap_or_default();
    let description = value(root, "#aim-desc-content, .aim-desc__content");
    let followed = Regex::new(r"\$user_followed\s*=\s*(true|false)")
        .expect("constant follow")
        .captures(html)
        .map(|c| &c[1] == "true");
    let thumbnail = absolute(
        base,
        &attr(root, ".aim-hero__poster img, img.ib-poster", "src"),
    );
    let json_ld: Vec<Value> = root
        .select(&select("script[type='application/ld+json']"))
        .filter_map(|n| serde_json::from_str(&n.inner_html()).ok())
        .collect();
    let linked: Vec<_> = root.select(&select(".aim-bind__item")).filter_map(|node| {
        let url=absolute(base,node.value().attr("href")?)?;
        Some(json!({"id":identifier(&url),"title":text(node),"url":url,"current":node.value().classes().any(|c|c=="active")}))
    }).collect();
    Some(
        json!({"id":id,"providerId":numeric_id(&id),"source":"animehay","title":title,
        "titleAlt":alternate,"synonyms":alternate.split('|').map(str::trim).filter(|s|!s.is_empty()).collect::<Vec<_>>(),
        "url":absolute(base,if canonical.is_empty(){requested}else{&canonical}),"thumbnail":thumbnail,"cover":thumbnail,
        "description":description,"descriptionHtml":description_html,"year":year,"status":status,"statusLabel":status_label,
        "genres":genres,"genreDetails":genre_details,"rating":number(&score),"ratingCount":rating_count,
        "episodeCount":total,"availableEpisodeCount":eps.len(),"currentEpisode":eps.iter().filter_map(|e|e["number"].as_f64()).max_by(f64::total_cmp),
        "watchUrl":absolute(base,&attr(root,".aim-btn-watch","href")),"following":followed,
        "commentCount":integer_count(&value(root,"#cmt-total-count, #count-comments, #comments-count, #count_comments")),
        "related":cards_from(&document,base),"animeGroups":linked,"providerMetadata":{"metaText":meta,"jsonLd":json_ld}}),
    )
}
pub fn servers(html: &str, watch_url: &str, base: &str) -> Vec<Value> {
    let map = Regex::new(r"(?s)\$wp_servers\s*=\s*\{(.*?)\}\s*;").expect("constant server map");
    let Some(captures) = map.captures(html) else {
        return Vec::new();
    };
    let pairs =
        Regex::new(r#"['"]([^'"\s]+)['"]\s*:\s*(?:'((?:\\.|[^'\\])*)'|"((?:\\.|[^"\\])*)")"#)
            .expect("constant server pairs");
    let document = Html::parse_document(html);
    let mut seen = HashSet::new();
    pairs.captures_iter(&captures[1]).filter_map(|c| {
        let name = c[1].to_owned();
        if !seen.insert(name.clone()) { return None; }
        let raw = c.get(2).or_else(|| c.get(3))?.as_str().replace("\\'", "'");
        let decoded: String = serde_json::from_str(&format!("\"{raw}\"")).ok()?;
        let url = absolute(base,&decoded)?;
        let quality = document.select(&select(".wp-svtab")).find(|n|n.value().attr("id")==Some(format!("wp-sv-{name}").as_str())).map(|n|value(n,".wp-svtab__badge")).filter(|s|!s.is_empty()).unwrap_or_else(||"auto".into());
        Some(json!({"id":name,"name":name,"embedUrl":url,"type":"iframe","quality":quality,"source":"animehay","watchUrl":watch_url}))
    }).collect()
}
pub fn genres(html: &str, base: &str) -> Vec<Value> {
    let document = Html::parse_document(html);
    let config = document
        .select(&select("script#fsheet-cfg[type='application/json']"))
        .next()
        .and_then(|node| serde_json::from_str::<Value>(&node.inner_html()).ok());
    if let Some(genres) = config.as_ref().and_then(|cfg| cfg["GENRES"].as_object()) {
        return genres
            .iter()
            .filter_map(|(id, name)| {
                let id = id.parse::<u64>().ok()?;
                let name = name.as_str()?;
                let url = absolute(base, &format!("/loc-phim/?cates%5B0%5D={id}"))?;
                Some(json!({"slug":id.to_string(),"name":name,"url":url}))
            })
            .collect();
    }
    let mut seen = HashSet::new();
    document
        .select(&select("a[href*='/the-loai/']"))
        .filter_map(|n| {
            let href = n.value().attr("href")?;
            let slug = identifier(href);
            if !seen.insert(slug.clone()) {
                return None;
            }
            Some(json!({"slug":slug,"name":text(n),"url":absolute(base,href)}))
        })
        .collect()
}
pub fn schedule(html: &str, base: &str) -> Vec<Value> {
    let document = Html::parse_document(html);
    document.select(&select(".schedule-col, .sc-day")).map(|column|{
        let animes:Vec<_>=column.select(&select("a.schedule-item, a.sc-card__link")).filter_map(|node|{
            let url=absolute(base,node.value().attr("href")?)?;
            let time = node.select(&select(".air-time, .sc-time")).next().map(|time| {
                time.text().filter(|part| part.trim() != "schedule").flat_map(str::split_whitespace).collect::<Vec<_>>().join(" ")
            }).unwrap_or_default();
            Some(json!({"id":identifier(&url),"title":value(node,".schedule-item-name, .sc-card__name"),"url":url,
                "thumbnail":absolute(base,&attr(node,"img","src")),"time":time.trim_start_matches('🕐').trim(),
                "episodeLabel":value(node,".schedule-item-meta, .sc-chip"),"source":"animehay"}))
        }).collect();
        json!({"day":value(column,".schedule-col-header, .sc-day__title"),"animes":animes})
    }).collect()
}
pub fn account_item(item: &Value, base: &str) -> Value {
    let id = identifier(item["movie_url"].as_str().unwrap_or(""));
    json!({"id":id,"animeId":id,"providerId":item["movie_id"],"source":"animehay","title":item["name"],
        "thumbnail":absolute(base,item["poster"].as_str().unwrap_or("")),"url":item["movie_url"],
        "episodeId":item["episode_id"].as_u64().map(|n|n.to_string()),"episodeTitle":format!("Tập {}",item["no_ep"].as_str().unwrap_or("")),
        "episodeUrl":item["episode_url"],"episodeLabel":item["no_ep"],"viewedTime":item["viewed_time"],
        "progressPercent":item["progress_pct"],"updatedAt":item["updated_at"]})
}
