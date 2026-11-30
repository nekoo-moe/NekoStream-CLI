//! AnimeTVN public HTML/JSON contracts. Provider scripts are never evaluated.
use regex::Regex;
use scraper::{ElementRef, Html, Selector};
use serde_json::{Value, json};
use std::collections::HashSet;
use url::Url;

fn select(pattern: &str) -> Selector {
    Selector::parse(pattern).expect("constant AnimeTVN selector")
}
fn text(node: ElementRef<'_>) -> String {
    node.text()
        .collect::<Vec<_>>()
        .join(" ")
        .split_whitespace()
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
/// Resolve safe network URLs, keeping provider-issued query parameters intact.
pub fn absolute(base: &str, raw: &str) -> Option<String> {
    if raw.trim().is_empty() || raw.trim_start().starts_with('#') {
        return None;
    }
    Url::parse(base)
        .ok()?
        .join(raw.trim())
        .ok()
        .filter(|url| {
            matches!(url.scheme(), "http" | "https")
                && url.host_str().is_some()
                && url.username().is_empty()
                && url.password().is_none()
        })
        .map(Into::into)
}
/// Resource links must stay on the selected provider origin; image/embed URLs may differ.
pub fn provider_url(base: &str, raw: &str) -> Option<String> {
    let url = absolute(base, raw)?;
    (Url::parse(base).ok()?.origin() == Url::parse(&url).ok()?.origin()).then_some(url)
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
    let id = identifier(raw);
    let first = id.strip_prefix('f')?.split('-').next()?;
    if first.is_empty() || !first.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    first.parse().ok().filter(|n| *n > 0)
}
fn number(raw: &str) -> Option<f64> {
    Regex::new(r"\d+(?:\.\d+)?")
        .expect("constant number")
        .find(raw)?
        .as_str()
        .parse()
        .ok()
}
fn count(raw: &str) -> Option<u64> {
    Regex::new(r"[0-9][0-9,.]*")
        .expect("constant count")
        .find(raw)?
        .as_str()
        .replace([',', '.'], "")
        .parse()
        .ok()
}
fn episode_counts(label: &str) -> (Option<f64>, Option<u64>) {
    let Some(c) = Regex::new(r"(\d+(?:\.\d+)?)\s*/\s*(\d+|\?+)")
        .expect("constant episode counts")
        .captures(label)
    else {
        return (None, None);
    };
    (c[1].parse().ok(), c[2].parse().ok())
}
fn episode_status(current: Option<f64>, total: Option<u64>) -> &'static str {
    match (current, total) {
        (Some(current), Some(total)) if current >= total as f64 => "Completed",
        (Some(_), _) => "Ongoing",
        _ => "Unknown",
    }
}
fn image(root: ElementRef<'_>, base: &str) -> Option<String> {
    let node = root.select(&select("img")).next()?;
    ["data-src", "data-original", "src"]
        .iter()
        .filter_map(|key| node.value().attr(key))
        .find_map(|raw| absolute(base, raw))
}
fn card(node: ElementRef<'_>, base: &str) -> Option<Value> {
    let link = node.select(&select("a[href*='/thong-tin-phim/']")).next()?;
    let url = provider_url(base, link.value().attr("href")?)?;
    let id = identifier(&url);
    let provider_id = numeric_id(&id)?;
    let title = value(node, ".title");
    let title = if title.is_empty() {
        link.value().attr("title").unwrap_or("").to_owned()
    } else {
        title
    };
    if title.is_empty() {
        return None;
    }
    let label = value(node, ".time")
        .trim_start_matches("Thời lượng:")
        .trim()
        .to_owned();
    let (current, total) = episode_counts(&label);
    let year_label = value(node, ".year");
    let year = Regex::new(r"\b(?:19|20)\d{2}\b")
        .expect("constant year")
        .find(&year_label)
        .and_then(|m| m.as_str().parse::<u32>().ok());
    let season = Regex::new(r"Q([1-4])")
        .expect("constant season")
        .captures(&year_label)
        .and_then(|c| c[1].parse::<u32>().ok());
    let long_title = attr(node, "a[title]", "title");
    let title_alt = long_title
        .strip_prefix(&format!("{title} - "))
        .unwrap_or("")
        .trim();
    let description = value(node, ".tooltip_content, .film_deatail")
        .trim_start_matches("Giới thiệu:")
        .trim()
        .to_owned();
    Some(
        json!({"id":id,"providerId":provider_id,"source":"animetvn","title":title,"titleAlt":title_alt,
        "url":url,"thumbnail":image(node,base),"episodeLabel":label,"currentEpisode":current,"totalEpisodes":total,
        "year":year,"season":season,"viewCount":count(&value(node,".viewed")),"description":description,
        "views":count(&value(node,".viewed")),"status":episode_status(current,total),
        "rank":count(&value(node,".r_c"))}),
    )
}
pub fn cards(html: &str, base: &str) -> Vec<Value> {
    let document = Html::parse_document(html);
    let mut seen = HashSet::new();
    // The other ranking tab is a separate seasonal list. Pagination on this
    // page belongs to global results, so its hidden results must stay separate.
    let root = document
        .select(&select("#list-rank-global"))
        .next()
        .unwrap_or_else(|| document.root_element());
    root.select(&select(".film-list .item, .rank-film-list.page > li.item"))
        .filter_map(|n| card(n, base))
        .filter(|item| seen.insert(item["id"].as_str().unwrap_or("").to_owned()))
        .collect()
}
pub fn pagination(html: &str, page: u32, item_count: usize) -> Value {
    let document = Html::parse_document(html);
    let current = value(document.root_element(), ".pagination .active")
        .parse::<u32>()
        .ok()
        .filter(|n| *n > 0)
        .unwrap_or(page);
    let pages: Vec<u32> = document
        .select(&select(".pagination a[href]"))
        .filter_map(|n| {
            let href = n.value().attr("href")?;
            Url::parse("https://pagination.invalid/")
                .ok()?
                .join(href)
                .ok()?
                .query_pairs()
                .find(|(k, _)| k == "page")
                .and_then(|(_, v)| v.parse().ok())
                .or_else(|| href.parse().ok())
        })
        .collect();
    let max_page = pages
        .iter()
        .copied()
        .chain([current])
        .max()
        .unwrap_or(current);
    let has_next = item_count > 0 && pages.iter().any(|n| *n > current);
    json!({"currentPage":current,"totalPages":max_page,"totalItems":null,"hasNextPage":has_next,"nextPage":has_next.then_some(current+1)})
}
pub fn episodes(html: &str, anime_id: &str, base: &str) -> Vec<Value> {
    let document = Html::parse_document(html);
    let mut seen = HashSet::new();
    let mut out:Vec<_>=document.select(&select(".eplist .svep")).flat_map(|group|{
        let group_name=value(group,".svname");
        group.select(&select("a.tapphim[href]")).filter_map(|node|{
            let href=provider_url(base,node.value().attr("href")?)?;
            if !Url::parse(&href).ok()?.path().starts_with("/xem-phim/"){return None;}
            let id=identifier(&href);let provider_id=numeric_id(&id)?;
            if !seen.insert(id.clone()){return None;}
            let label=text(node);
            let numeric=label.parse::<f64>().ok().filter(|n|n.is_finite()&&*n>=0.0);
            let title=node.value().attr("data-title").or_else(||node.value().attr("title")).map(str::to_owned).unwrap_or_else(||format!("Tập {label}"));
            Some(json!({"id":id,"providerId":provider_id,"animeId":anime_id,"number":numeric,"label":label,"title":title,
                "href":href,"source":"animetvn","group":group_name,"serverName":group_name}))
        }).collect::<Vec<_>>()
    }).collect();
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
    let title = value(root, ".name-vi, h1.h1_main_title2");
    if title.is_empty() {
        return None;
    }
    let canonical = attr(root, "link[rel='canonical']", "href");
    let og = attr(root, "meta[property='og:url']", "content");
    let requested_url = if requested.starts_with("http") || requested.starts_with('/') {
        requested.to_owned()
    } else {
        format!("/thong-tin-phim/{}.html", identifier(requested))
    };
    let url = provider_url(base, &canonical)
        .or_else(|| provider_url(base, &og))
        .or_else(|| provider_url(base, &requested_url))?;
    let id = identifier(&url);
    let provider_id = numeric_id(&id)?;
    let mut metadata = serde_json::Map::new();
    let mut genres = Vec::new();
    let mut genre_details = Vec::new();
    let mut studios = Vec::new();
    let mut fansubs = Vec::new();
    for row in root.select(&select(".more-info > li")) {
        let key = value(row, "span")
            .trim()
            .trim_end_matches(':')
            .trim()
            .to_owned();
        if key.is_empty() || key.starts_with("Đánh giá") {
            continue;
        }
        let raw = text(row);
        let val = raw
            .strip_prefix(&format!("{key}: "))
            .or_else(|| raw.strip_prefix(&format!("{key}:")))
            .unwrap_or(&raw)
            .trim()
            .to_owned();
        metadata.insert(key.clone(), json!(val));
        for link in row.select(&select("a[href]")) {
            let href = link.value().attr("href").unwrap_or("");
            let Some(url) = provider_url(base, href) else {
                continue;
            };
            if Url::parse(&url)
                .ok()
                .is_some_and(|u| u.path().starts_with("/the-loai/"))
            {
                let name = text(link);
                genres.push(name.clone());
                genre_details.push(json!({"name":name,"slug":identifier(&url),"url":url}));
            } else if Url::parse(&url)
                .ok()
                .is_some_and(|u| u.path().starts_with("/nha-san-xuat/"))
            {
                studios.push(json!({"name":text(link),"id":identifier(&url),"url":url}));
            } else if Url::parse(&url)
                .ok()
                .is_some_and(|u| u.path().starts_with("/fansub/"))
            {
                fansubs.push(json!({"name":text(link),"slug":identifier(&url),"url":url}));
            }
        }
    }
    let field = |name: &str| metadata.get(name).and_then(Value::as_str).unwrap_or("");
    let (current, total) = episode_counts(field("Số tập"));
    let season_label = field("Năm phát sóng");
    let year = Regex::new(r"\b(?:19|20)\d{2}\b")
        .expect("constant year")
        .find(season_label)
        .and_then(|m| m.as_str().parse::<u32>().ok());
    let season = Regex::new(r"Q([1-4])")
        .expect("constant season")
        .captures(season_label)
        .and_then(|c| c[1].parse::<u32>().ok());
    let alt = value(root, ".name-eng");
    let description = value(root, "#tab-film-content .content");
    let description_html = root
        .select(&select("#tab-film-content .content"))
        .next()
        .map(|n| n.inner_html())
        .unwrap_or_default();
    let watch_url = provider_url(base, &attr(root, "a.play-now", "href"));
    let status = if watch_url.is_none() {
        "Upcoming"
    } else if current.zip(total).is_some_and(|(c, t)| c >= t as f64) {
        "Completed"
    } else {
        "Ongoing"
    };
    let mut music = Vec::new();
    for li in root.select(&select("#tab-film-music li.content")) {
        music.push(text(li));
    }
    let json_ld: Vec<Value> = root
        .select(&select("script[type='application/ld+json']"))
        .filter_map(|n| serde_json::from_str(&n.inner_html()).ok())
        .collect();
    let groups: Vec<Value> = root
        .select(&select("ul.related_film.list-inline > li"))
        .filter_map(|node| {
            let link = node.select(&select("a[href]")).next()?;
            let href = provider_url(base, link.value().attr("href")?)?;
            let id = identifier(&href);
            numeric_id(&id)?;
            Some(json!({"id":id,"title":text(link),"url":href,
                "current":node.value().classes().any(|name|name=="current")}))
        })
        .collect();
    let media_type = groups
        .iter()
        .find(|group| group["current"] == true)
        .and_then(|group| group["title"].as_str());
    let mut detail = json!({"id":id,"providerId":provider_id,"source":"animetvn","title":title,"titleAlt":alt,
        "synonyms":alt.split('|').map(str::trim).filter(|s|!s.is_empty()).collect::<Vec<_>>(),
        "url":url,"thumbnail":absolute(base,&attr(root,".small_img img","src")),"cover":absolute(base,&attr(root,"img.big_img","src")),
        "description":description,"descriptionHtml":description_html,"genres":genres,"genreDetails":genre_details,"studios":studios,
        "year":year,"season":season,"seasonLabel":season_label,"status":status,"statusLabel":field("Số tập"),
        "currentEpisode":current,"episodeCount":total,"totalEpisodes":total,"episodeLabel":field("Số tập"),
        "rating":number(&value(root,".rating-text")),"ratingCount":count(&value(root,".count-rating-num")),
        "viewCount":count(field("Lượt xem")),"followerCount":count(field("Thành viên theo dõi")),"rank":count(field("AnimeTVN Rank")),
        "commentCount":count(field("Bình luận")),"watchUrl":watch_url,"following":null,"related":cards(html,base),
        "providerMetadata":{"fields":metadata,"music":music,"jsonLd":json_ld}});
    detail["fansubs"] = json!(fansubs);
    detail["animeGroups"] = json!(groups);
    detail["type"] = json!(media_type);
    detail["duration"] = json!(field("Thời gian của tập"));
    detail["premiered"] = json!(season_label);
    detail["views"] = detail["viewCount"].clone();
    Some(detail)
}
pub fn genres(html: &str, base: &str) -> Vec<Value> {
    let document = Html::parse_document(html);
    let mut seen = HashSet::new();
    document
        .select(&select("a[href*='/the-loai/']"))
        .filter_map(|node| {
            let url = provider_url(base, node.value().attr("href")?)?;
            let slug = identifier(&url);
            let name = text(node);
            if slug.is_empty() || name.is_empty() || !seen.insert(slug.clone()) {
                return None;
            }
            Some(json!({"slug":slug,"name":name,"url":url}))
        })
        .collect()
}
pub fn schedule(html: &str, base: &str) -> Vec<Value> {
    let document = Html::parse_document(html);
    document.select(&select(".row-lcp")).map(|row|{
        let animes:Vec<_>=row.select(&select(".lcp-film")).filter_map(|node|{
            let link=node.select(&select("a[href*='/thong-tin-phim/']")).next()?;
            let url=provider_url(base,link.value().attr("href")?)?;
            let id=identifier(&url);numeric_id(&id)?;
            let title=value(node,".lcp-film-name, .lcp-film-title, .title");
            let title=if title.is_empty(){link.value().attr("title").map(str::to_owned).unwrap_or_else(||text(link))}else{title};
            Some(json!({"id":id,"title":title,"url":url,"thumbnail":image(node,base),"source":"animetvn",
                "time":value(node,".lcp-film-timer"),"episodeLabel":value(node,".lcp-film-latest-ep")}))
        }).collect();
        json!({"day":value(row,".lcp-day-title"),"animes":animes})
    }).collect()
}
/// Parse every advertised server, retaining opaque provider tokens for resolution.
pub fn extra_servers(data: &Value, watch_url: &str) -> Result<Vec<Value>, String> {
    if data["success"] != true {
        return Err("AnimeTVN: không lấy được danh sách server".into());
    }
    let links = data["links"]
        .as_array()
        .ok_or("AnimeTVN: danh sách server không hợp lệ")?;
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for link in links {
        let id = link["id"]
            .as_str()
            .map(str::to_owned)
            .or_else(|| link["id"].as_u64().map(|n| n.to_string()))
            .filter(|s| !s.is_empty())
            .ok_or("AnimeTVN: ID server không hợp lệ")?;
        let token = link["link"]
            .as_str()
            .filter(|s| !s.trim().is_empty())
            .ok_or("AnimeTVN: token server không hợp lệ")?;
        if !seen.insert((id.clone(), token.to_owned())) {
            continue;
        }
        let name = link["name"]
            .as_str()
            .filter(|s| !s.trim().is_empty())
            .map(str::to_owned)
            .unwrap_or_else(|| format!("Server {}", out.len() + 1));
        out.push(json!({"id":id,"name":name,"link":token,"type":"iframe","quality":"auto","source":"animetvn","watchUrl":watch_url}));
    }
    Ok(out)
}
