//! Whole-page AnimeVietsub parsers; no network or JavaScript runtime.
#![forbid(unsafe_code)]
use regex::Regex;
use scraper::{ElementRef, Html, Selector};
use serde_json::{Map, Value, json};
use std::collections::{HashMap, HashSet};
use std::sync::{LazyLock, Mutex};
use unicode_normalization::UnicodeNormalization;
type Obj = Map<String, Value>;
static RE: LazyLock<Mutex<HashMap<String, Regex>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
fn re(pattern: &str) -> Regex {
    // INFALLIBLE: all patterns are implementation constants; a poisoned cache can be recovered.
    let mut cache = RE.lock().unwrap_or_else(|e| e.into_inner());
    cache
        .entry(pattern.to_string())
        .or_insert_with(|| {
            Regex::new(pattern)
                .unwrap_or_else(|e| unreachable!("invalid constant regex {pattern}: {e}"))
        })
        .clone()
}
fn cap(s: &str, pattern: &str) -> String {
    re(pattern)
        .captures(s)
        .and_then(|c| c.get(1))
        .map_or(String::new(), |m| m.as_str().to_string())
}
fn has(s: &str, pattern: &str) -> bool {
    re(pattern).is_match(s)
}
fn replace(s: &str, pattern: &str, to: &str) -> String {
    re(pattern).replace_all(s, to).into_owned()
}
fn nodes<'a>(root: ElementRef<'a>, pattern: &str) -> Vec<ElementRef<'a>> {
    Selector::parse(pattern)
        .map(|sel| root.select(&sel).collect())
        .unwrap_or_default()
}
fn first<'a>(root: ElementRef<'a>, pattern: &str) -> Option<ElementRef<'a>> {
    nodes(root, pattern).into_iter().next()
}
fn text(root: ElementRef<'_>) -> String {
    root.text().collect()
}
fn txt(root: ElementRef<'_>, pattern: &str) -> String {
    first(root, pattern).map_or(String::new(), |e| trim(&text(e)).to_string())
}
fn texts(root: ElementRef<'_>, pattern: &str) -> String {
    nodes(root, pattern).into_iter().map(text).collect()
}
fn attr(root: ElementRef<'_>, pattern: &str, key: &str) -> String {
    first(root, pattern)
        .and_then(|e| e.attr(key))
        .unwrap_or_default()
        .to_string()
}
fn or(a: String, b: impl FnOnce() -> String) -> String {
    if a.is_empty() { b() } else { a }
}
fn js_space(c: char) -> bool {
    matches!(c,'\u{0009}'..='\u{000D}'|' '|'\u{00a0}'|'\u{1680}'|'\u{2000}'..='\u{200a}'|'\u{2028}'|'\u{2029}'|'\u{202f}'|'\u{205f}'|'\u{3000}'|'\u{feff}')
}
fn trim(s: &str) -> &str {
    s.trim_matches(js_space)
}
fn compact(s: &str) -> String {
    trim(&replace(s,r"[\t\n\x0B\x0C\r \u{00A0}\u{1680}\u{2000}-\u{200A}\u{2028}\u{2029}\u{202F}\u{205F}\u{3000}\u{FEFF}]+"," ")).to_string()
}
fn len(s: &str) -> usize {
    s.encode_utf16().count()
}
fn string(o: &mut Obj, key: &str, v: impl Into<String>) {
    o.insert(key.into(), Value::String(v.into()));
}
fn optional(o: &mut Obj, key: &str, v: impl Into<String>) {
    let v = v.into();
    if !v.is_empty() {
        string(o, key, v)
    }
}
fn number(o: &mut Obj, key: &str, v: Option<f64>) {
    if let Some(n) = v {
        o.insert(key.into(), json!(n));
    }
}
fn float(s: &str) -> Option<f64> {
    let n = cap(
        trim(s),
        r"^([+-]?(?:[0-9]+(?:\.[0-9]*)?|\.[0-9]+)(?:[eE][+-]?[0-9]+)?)",
    );
    if n.is_empty() { None } else { n.parse().ok() }
}
fn int(s: &str) -> Option<f64> {
    float(&cap(trim(s), r"^([+-]?[0-9]+)"))
}
fn dedup_push(v: &mut Vec<String>, s: String) {
    if !s.is_empty() && !v.contains(&s) {
        v.push(s)
    }
}
fn decode(s: &str) -> String {
    let mut v = s.to_string();
    for (from, to) in [
        ("&amp;", "&"),
        ("&lt;", "<"),
        ("&gt;", ">"),
        ("&quot;", "\""),
        ("&#039;", "'"),
        ("&#x27;", "'"),
        ("&#x2F;", "/"),
        ("&#47;", "/"),
        ("&nbsp;", " "),
    ] {
        v = v.replace(from, to)
    }
    for (pattern, radix) in [(r"&#([0-9]+);", 10), (r"&#x([0-9a-fA-F]+);", 16)] {
        v = re(pattern)
            .replace_all(&v, |c: &regex::Captures<'_>| {
                let n = u64::from_str_radix(&c[1], radix).unwrap_or(0) as u16;
                char::from_u32(u32::from(n))
                    .unwrap_or('\u{fffd}')
                    .to_string()
            })
            .into_owned()
    }
    trim(&v).to_string()
}
fn absolute(base: &str, s: &str) -> String {
    let s = trim(s);
    if s.is_empty() {
        String::new()
    } else if s.starts_with("http://") || s.starts_with("https://") {
        s.to_string()
    } else if s.starts_with("//") {
        format!("https:{s}")
    } else {
        format!(
            "{}/{}",
            base.trim_end_matches('/'),
            s.trim_start_matches('/')
        )
    }
}
fn parse_id(url: &str) -> String {
    let s = url.strip_suffix(".html").unwrap_or(url);
    let s = s.strip_suffix('/').unwrap_or(s);
    for pat in [r"/phim/([^/]+)", r"/xem-phim/([^/]+)", r"/([^/]+)$"] {
        let id = cap(s, pat);
        if !id.is_empty() {
            return id;
        }
    }
    url.into()
}
fn imdb(s: &str) -> Option<f64> {
    let s = s.replacen(',', ".", 1);
    let n = float(&cap(&s, r"(?i)imdb[^0-9]*([0-9]+(?:\.[0-9]+)?)"));
    if n.is_some_and(|n| (0.0..=10.0).contains(&n)) {
        return n;
    }
    float(&cap(&s, r"(?-u:\b)([0-9]\.[0-9])(?-u:\b)")).filter(|n| (0.0..=10.0).contains(n))
}
fn vietnamese(s: &str) -> bool {
    has(
        s,
        r"(?i)[àáạảãâầấậẩẫăằắặẳẵèéẹẻẽêềếệểễìíịỉĩòóọỏõôồốộổỗơờớợởỡùúụủũưừứựửữỳýỵỷỹđ]",
    )
}
pub fn lookup_vietnamese_title(s: &str) -> Option<String> {
    let clean: String = s
        .nfd()
        .filter(|c| !('\u{0300}'..='\u{036f}').contains(c))
        .map(|c| {
            if c == 'đ' {
                'd'
            } else if c == 'Đ' {
                'D'
            } else {
                c
            }
        })
        .collect();
    let clean = compact(&replace(
        &replace(&clean.to_lowercase(), r"[-_]+", " "),
        r"[^a-z0-9\s]",
        "",
    ));
    let map: Vec<(&str, &str)> = include!("titles.rs");
    map.iter()
        .find(|(k, _)| *k == clean)
        .or_else(|| map.iter().find(|(k, _)| clean.contains(k)))
        .map(|(_, v)| (*v).to_string())
}
fn card(root: ElementRef<'_>, base: &str) -> Option<Value> {
    let href = attr(root, "a[href*=\"/phim/\"]", "href");
    if !href.contains("/phim/") || href.contains("/xem-phim") || href.contains("/tap-") {
        return None;
    }
    let id = parse_id(&href);
    if id.is_empty() {
        return None;
    }
    let title = or(txt(root, "h2, h3, .Title, .name a"), || {
        or(
            trim(&or(attr(root, "img", "title"), || attr(root, "img", "alt"))).to_string(),
            || trim(&attr(root, "a[href*=\"/phim/\"]", "title")).to_string(),
        )
    });
    if title.is_empty() {
        return None;
    }
    let subtitle = txt(
        root,
        ".SubTitle, .sub-title, .original-title, small, span.alt",
    );
    let slug = replace(&id, r"-a[0-9]+$", "");
    let slug = slug
        .split('-')
        .map(|w| {
            let mut chars = w.chars();
            chars.next().map_or(String::new(), |c| {
                format!("{}{rest}", c.to_uppercase(), rest = chars.as_str())
            })
        })
        .collect::<Vec<_>>()
        .join(" ");
    let mapped = lookup_vietnamese_title(&title).or_else(|| lookup_vietnamese_title(&slug));
    let alt = if !subtitle.is_empty() && subtitle.to_lowercase() != title.to_lowercase() {
        if vietnamese(&subtitle) {
            mapped
        } else {
            Some(subtitle)
        }
    } else {
        mapped.or_else(|| (slug.to_lowercase() != title.to_lowercase()).then_some(slug))
    };
    let thumbnail = absolute(
        base,
        &or(attr(root, "img", "data-src"), || attr(root, "img", "src")),
    );
    let bg = "[style*=\"background-image\"]";
    let mut cover = absolute(
        base,
        &or(attr(root, bg, "data-src"), || attr(root, bg, "src")),
    );
    if cover.is_empty() {
        let style = attr(root, bg, "style");
        let inside = cap(&style, r"(?i)url\((.*?)\)");
        let inside = if inside.starts_with(['\'', '"']) && inside.ends_with(['\'', '"']) {
            &inside[1..inside.len() - 1]
        } else {
            &inside
        };
        cover = absolute(base, inside)
    }
    let raw = txt(
        root,
        ".mli-eps, .mli-quality, .quality, .Qlty, .ribbon, .episode",
    );
    let status = trim(&replace(
        &replace(&raw, r"[_\s]+", " "),
        r"[^\p{L}\p{N}\s]",
        "",
    ))
    .to_string();
    let status = if !status.is_empty() && len(&status) <= 16 {
        status
    } else {
        compact(&replace(
            &cap(&text(root), r"(?i)(HOÀN[_\s]*TẤT|TẬP[_\s]*[0-9]+|FULL)"),
            r"[_\s]+",
            " ",
        ))
    };
    let rating = txt(
        root,
        ".anime-avg-user-rating, .Vote, [class*=\"rating\"], [class*=\"imdb\"]",
    );
    let mut tags = Vec::new();
    for e in nodes(root, "a[href*=\"/the-loai/\"], .genres a, .genre a, .TAX a") {
        let t = trim(&text(e)).to_string();
        if len(&t) <= 32 && !tags.contains(&t) {
            dedup_push(&mut tags, decode(&t));
        }
    }
    let mut o = Obj::new();
    string(&mut o, "id", id);
    string(&mut o, "source", "animevietsub");
    string(&mut o, "title", decode(&title));
    optional(
        &mut o,
        "titleAlt",
        alt.map(|s| decode(&s)).unwrap_or_default(),
    );
    string(&mut o, "thumbnail", &thumbnail);
    string(
        &mut o,
        "cover",
        if cover.is_empty() { thumbnail } else { cover },
    );
    number(&mut o, "rating", float(&cap(&rating, r"([0-9]+\.?[0-9]*)")));
    number(&mut o, "imdbScore", imdb(&rating));
    optional(&mut o, "status", status);
    number(
        &mut o,
        "year",
        float(
            &re(r"(?:19|20)[0-9]{2}")
                .find(&text(root))
                .map_or(String::new(), |m| m.as_str().into()),
        ),
    );
    number(
        &mut o,
        "totalEpisodes",
        float(&cap(
            &texts(root, ".mli-eps, .episode-count, [class*=\"episode\"]"),
            r"([0-9]+)",
        )),
    );
    if !tags.is_empty() {
        o.insert("tags".into(), json!(tags));
    }
    Some(Value::Object(o))
}
fn cards(root: ElementRef<'_>, base: &str) -> Value {
    let selectors = [
        ".TPostMv",
        "article.TPostMv",
        ".TPost.TPostMv",
        ".MovieList li",
        ".MovieList article",
        ".movies-list li",
        ".movies-list article",
        "section.movies-list li",
        ".film_list-wrap .flw-item",
        ".flw-item",
        "li:has(a[href*=\"/phim/\"])",
        "article:has(a[href*=\"/phim/\"])",
        "li, article, .item, .TPost",
    ];
    let mut seen = HashSet::new();
    for sel in selectors {
        let found = nodes(root, sel);
        if found
            .iter()
            .any(|e| first(*e, "a[href*=\"/phim/\"]").is_some())
        {
            return json!(
                found
                    .into_iter()
                    .filter_map(|e| card(e, base))
                    .filter(|v| seen.insert(v["id"].as_str().unwrap_or_default().to_string()))
                    .collect::<Vec<_>>()
            );
        }
    }
    json!([])
}
fn episodes(root: ElementRef<'_>, id: &str) -> Value {
    let mut seen = HashSet::<i64>::new();
    let mut out = Vec::new();
    for e in nodes(
        root,
        ".list-episode li.episode a, .list-episode a.episode-link, a[data-id][href*=\"/tap-\"]",
    ) {
        let href = e.attr("href").unwrap_or_default();
        let title = e.attr("title").unwrap_or_default();
        let t = text(e);
        let mut n = 0;
        for (s, p) in [
            (trim(&t), r"^([0-9]+)$"),
            (title, r"(?i)Tập\s*([0-9]+)"),
            (href, r"(?i)tap-([0-9]+)"),
            (href, r"-([0-9]+)$"),
        ] {
            let c = cap(s, p);
            if !c.is_empty() {
                n = c.parse().unwrap_or(0);
                break;
            }
        }
        if n == 0 {
            n = seen.iter().max().map_or(1, |n| n + 1)
        }
        while seen.contains(&n) {
            n += 1
        }
        seen.insert(n);
        let ep = or(e.attr("data-id").unwrap_or_default().into(), || {
            or(parse_id(href), || format!("{id}-ep-{n}"))
        });
        out.push(json!({"id":ep,"animeId":id,"number":n,"title":if title.is_empty(){format!("Tập {n:03}")}else{decode(title)},"source":"animevietsub","dataHash":e.attr("data-hash").unwrap_or_default(),"href":href}));
    }
    out.sort_by_key(|v| v["number"].as_i64().unwrap_or(0));
    json!(out)
}
const LABELS: &str = r"(?i)(Tập mới|Trạng thái|Thể loại|Đạo diễn|Quốc gia|Số người theo dõi|Thời lượng|Ngôn ngữ|Chất lượng|Studio|Season|Lượt Xem)\s*:";
fn info_block(s: &str) -> bool {
    re(LABELS).find_iter(&compact(s)).count() >= 2
}
fn looks_vi(s: &str) -> bool {
    vietnamese(s)
        || has(
            s,
            r"(?i)(?-u:\b)(người|một|của|và|không|nhưng|phải|đã|để|trong|tình|gia tộc|sát thủ|kết hôn)(?-u:\b)",
        )
}
fn clean_description(s: &str) -> String {
    let s = compact(&decode(s));
    if len(&s) < 15
        || info_block(&s)
        || has(
            &s,
            r"(?i)kanefusa|fansub|webdescription|vua hải tặc đảo hải tặc|hoạt hình trung quốc",
        )
    {
        String::new()
    } else {
        s
    }
}
fn info(s: &str, label: &str) -> String {
    let s = compact(s);
    let Some(m) = re(label).find(&s) else {
        return String::new();
    };
    let tail = &s[m.end()..];
    trim(re(LABELS).find(tail).map_or(tail, |m| &tail[..m.start()])).into()
}
fn description_text(e: ElementRef<'_>) -> String {
    let Ok(exclude) = Selector::parse(
        "script, style, nav, a[href*=\"/the-loai/\"], a[href*=\"/tag/\"], .InfoList, .MovieInfo, .breadcrumb, .WebDescription",
    ) else {
        return text(e);
    };
    let mut s = String::new();
    for node in e.descendants() {
        if let Some(t) = node.value().as_text()
            && !node
                .ancestors()
                .take_while(|a| a.id() != e.id())
                .filter_map(ElementRef::wrap)
                .any(|a| exclude.matches(&a))
        {
            s.push_str(t)
        }
    }
    s
}
fn detail(root: ElementRef<'_>, html: &str, id: &str, base: &str) -> Value {
    let title = or(
        txt(
            root,
            "h1.Title, .Title h1, .movie-info h1, h1[itemprop=\"name\"]",
        ),
        || txt(root, "h1"),
    );
    if title.is_empty() {
        return Value::Null;
    }
    let mut alts = Vec::new();
    for sel in [
        ".SubTitle",
        ".sub-title",
        ".org-title",
        ".original-title",
        ".other-name",
        "span.alt",
        ".names .name-other",
    ] {
        dedup_push(&mut alts, txt(root, sel))
    }
    for e in nodes(root, ".InfoList li, .Info li, p.Info span") {
        let c = cap(trim(&text(e)), r"(?i)Tên khác\s*:\s*(.+)");
        for n in re(r"[,;/]+").split(&c) {
            dedup_push(&mut alts, trim(n).into())
        }
    }
    let alt = alts
        .iter()
        .find(|s| s.to_lowercase() != title.to_lowercase() && !vietnamese(s))
        .or_else(|| {
            alts.iter()
                .find(|s| s.to_lowercase() != title.to_lowercase())
        })
        .cloned()
        .unwrap_or_default();
    let thumbsel = ".Image figure img, .TPost .Image img";
    let thumb = absolute(
        base,
        &or(attr(root, thumbsel, "data-src"), || {
            attr(root, thumbsel, "src")
        }),
    );
    let cover = absolute(
        base,
        &or(attr(root, ".TPostBg", "src"), || {
            or(attr(root, "meta[itemprop=\"image\"]", "content"), || {
                thumb.clone()
            })
        }),
    );
    let mut descriptions = Vec::new();
    for sel in [
        ".TPost .Description",
        ".entry-content .Description",
        ".post-content .Description",
        ".MovieDescription",
        ".Description:not(.WebDescription)",
        ".film-content",
        "#film-content",
        ".detail-content",
        "[itemprop=\"description\"]",
        ".desc:not(.WebDescription)",
        ".summary:not(.WebDescription)",
        ".Synopsis",
        ".synopsis",
    ] {
        for e in nodes(root, sel) {
            if e.ancestors()
                .filter_map(ElementRef::wrap)
                .any(|a| a.value().classes().any(|c| c == "WebDescription"))
            {
                continue;
            }
            dedup_push(&mut descriptions, clean_description(&description_text(e)))
        }
    }
    let longest = |vi: bool| {
        descriptions
            .iter()
            .filter(|s| !vi || looks_vi(s))
            .max_by(|a, b| len(a).cmp(&len(b)).then(std::cmp::Ordering::Greater))
            .cloned()
            .unwrap_or_default()
    };
    let mut vi = or(longest(true), || longest(false));
    let meta = clean_description(&or(
        attr(root, "meta[name=\"description\"]", "content"),
        || attr(root, "meta[property=\"og:description\"]", "content"),
    ));
    if !meta.is_empty()
        && (vi.is_empty() || (!looks_vi(&vi) && looks_vi(&meta)) || vi.ends_with("..."))
        && meta.contains(' ')
    {
        vi = meta
    }
    let en = or(
        txt(
            root,
            ".DescriptionEn, .description-en, .summary-en, [class*=\"english\"]",
        ),
        || {
            let s = attr(root, "meta[property=\"og:description\"]", "content");
            if s.contains(' ') && !info_block(&s) {
                trim(&s).into()
            } else {
                String::new()
            }
        },
    );
    let mut description = or(vi.clone(), || en.clone());
    let mut rating = None;
    if let Some(script) = first(root, "script[type=\"application/ld+json\"]")
        && let Ok(v) = serde_json::from_str::<Value>(&script.inner_html())
    {
        let schema = v["description"].as_str().unwrap_or_default();
        if !info_block(schema)
            && !schema.is_empty()
            && (vi.is_empty() || (!looks_vi(&vi) && looks_vi(schema)))
        {
            vi = trim(schema).into();
            description = vi.clone()
        }
        if let Some(r) = v.get("aggregateRating") {
            rating = Some(
                float(
                    r["ratingValue"]
                        .as_str()
                        .map_or_else(|| r["ratingValue"].to_string(), str::to_string)
                        .as_str(),
                )
                .unwrap_or(f64::NAN),
            )
        }
    }
    if rating.is_none_or(|n| n == 0.0 || n.is_nan()) {
        let s = texts(root, "#average_score, .post-ratings strong");
        if !s.is_empty() {
            rating = Some(float(&s).unwrap_or(f64::NAN))
        }
    }
    let genresel =
        "a[href*=\"/the-loai/\"], a[href*=\"/tag/\"], a[href*=\"/genres/\"], a[href*=\"/genre/\"]";
    let inforoot = first(root, ".TPost, .MovieInfo, .InfoList, .Description").unwrap_or(root);
    let mut genres = Vec::new();
    let add = |genres: &mut Vec<String>, raw: &str| {
        let g = decode(trim(&replace(raw, r"(?i)^Phim\s+", "")));
        if len(&g) > 1 && !has(&g, r"(?i)^(xem|anime|phim|trang chủ|home)$") {
            dedup_push(genres, g)
        }
    };
    for e in nodes(inforoot, genresel) {
        add(
            &mut genres,
            &or(e.attr("title").unwrap_or_default().into(), || {
                trim(&text(e)).into()
            }),
        )
    }
    for e in nodes(
        root,
        ".InfoList li, .Info li, p.Info span, .MovieInfo li, .MovieInfo span",
    ) {
        let s = info(&text(e), r"(?i)(Thể loại|Thá»ƒ loáº¡i|Genre|Genres)\s*:");
        for g in re(r"[,/|;]+").split(&s) {
            add(&mut genres, g)
        }
    }
    let mut fields = Obj::new();
    let mut total = None;
    let mut views = None;
    let mut followers = None;
    for e in nodes(root, ".InfoList li, .Info li, p.Info span") {
        let s = trim(&text(e)).to_string();
        for (key, label, link) in [
            ("status", r"(?i)Trạng thái\s*:", false),
            ("director", r"(?i)Đạo diễn\s*:", false),
            ("studio", r"(?i)Studio\s*:", true),
            ("country", r"(?i)Quốc gia\s*:", true),
            ("language", r"(?i)Ngôn ngữ\s*:", false),
            ("quality", r"(?i)Chất lượng\s*:", false),
        ] {
            let val = info(&s, label);
            if !val.is_empty() {
                let val = if key == "status" {
                    or(
                        trim(&replace(&val, r"(?i)/?\s*Cập\s*Nhật.*$", "")).into(),
                        || val.clone(),
                    )
                } else if key == "quality" {
                    or(trim(&texts(e, ".Qlty")).into(), || val.clone())
                } else if link {
                    or(trim(&texts(e, "a")).into(), || val.clone())
                } else {
                    val
                };
                string(&mut fields, key, val)
            }
        }
        let duration = info(&s, r"(?i)Thời lượng\s*:");
        if !duration.is_empty() {
            let n = float(&cap(&duration, r"([0-9]+)/"));
            if n.is_some() {
                total = n
            }
        }
        if s.contains("Lượt Xem") || s.contains("Số người theo dõi:") {
            let n = float(&cap(&s.replace(',', ""), r"([0-9]+)"));
            if n.is_some() {
                if s.contains("Lượt Xem") {
                    views = n
                }
                if s.contains("Số người theo dõi:") {
                    followers = n
                }
            }
        }
        if s.contains("Season:") {
            let raw = or(attr(e, "a", "title"), || trim(&texts(e, "a")).into());
            let raw = re(r"(?i)List anime ").replacen(&raw, 1, "").into_owned();
            let raw = replace(
                &replace(&raw, r"(?i)\s*Vietsub\s*\|.*", ""),
                r"(?i)\s*Vietsub.*",
                "",
            );
            string(&mut fields, "season", trim(&raw))
        }
    }
    let y = or(attr(root, "p.Info .Date a, span.Date a", "title"), || {
        txt(root, "p.Info .Date a, span.Date a")
    });
    let year = or(cap(&y, r"([0-9]{4})"), || cap(html, r"([0-9]{4})"));
    if views.is_none_or(|n| n == 0.0) {
        let view = texts(root, "p.Info .View, span.View");
        if !view.is_empty() {
            views = float(&cap(&view.replace(',', ""), r"([0-9]+)"))
        }
    }
    let mut related = Vec::new();
    let mut seen = HashSet::new();
    for e in nodes(
        root,
        ".season_item a, .Season .season_item a, .related-season a[href*=\"/phim/\"], [class*=\"season\"] a[href*=\"/phim/\"]",
    ) {
        let href = absolute(base, e.attr("href").unwrap_or_default());
        let t = e.attr("title").unwrap_or_default();
        let relid = parse_id(&href);
        if !relid.is_empty() && !t.is_empty() && seen.insert(relid.clone()) {
            related.push(json!({"id":relid,"title":decode(&t.replacen("Phim ","",1)),"label":trim(&text(e)),"href":href}))
        }
    }
    let mut cast = Vec::new();
    for e in nodes(root, "#MvTb-Cast .ListCast li") {
        let name = trim(&texts(e, "figcaption")).to_string();
        if !name.is_empty() {
            let mut c = Obj::new();
            string(&mut c, "name", decode(&name));
            let img = attr(e, "img", "src");
            if !img.contains("cast-image.png") {
                optional(&mut c, "image", img)
            }
            cast.push(Value::Object(c))
        }
    }
    let count = nodes(
        root,
        ".list-episode a.episode-link, .list-episode li.episode a",
    )
    .len();
    let count = if count == 0 {
        nodes(root, "a[href*=\"/tap-\"]").len()
    } else {
        count
    };
    let mut o = Obj::new();
    string(&mut o, "id", id);
    string(&mut o, "source", "animevietsub");
    string(&mut o, "title", decode(&title));
    optional(&mut o, "titleAlt", decode(&alt));
    string(&mut o, "thumbnail", &thumb);
    string(
        &mut o,
        "cover",
        if cover.is_empty() { thumb } else { cover },
    );
    optional(&mut o, "descriptionVi", decode(&vi));
    optional(&mut o, "descriptionEn", decode(&en));
    optional(&mut o, "description", decode(&description));
    o.insert("genres".into(), json!(genres));
    o.insert("tags".into(), json!(genres));
    if let Some(v) = fields.get("status") {
        o.insert("status".into(), v.clone());
    }
    number(&mut o, "year", float(&year));
    number(&mut o, "rating", rating);
    number(
        &mut o,
        "imdbScore",
        imdb(&texts(root, ".InfoList, .Info, .MovieInfo")),
    );
    number(
        &mut o,
        "episodeCount",
        total
            .filter(|n| *n != 0.0)
            .or_else(|| (count > 0).then_some(count as f64)),
    );
    for key in ["director", "studio", "country", "language", "quality"] {
        if let Some(v) = fields.get(key) {
            o.insert(key.into(), v.clone());
        }
    }
    number(&mut o, "views", views);
    number(&mut o, "followers", followers);
    if let Some(v) = fields.get("season") {
        o.insert("season".into(), v.clone());
    }
    if !related.is_empty() {
        o.insert("relatedAnime".into(), json!(related));
    }
    if !cast.is_empty() {
        o.insert("characters".into(), json!(cast));
    }
    Value::Object(o)
}
fn server_name(name: &str, url: &str) -> String {
    let v = format!("{name} {url}").to_lowercase();
    if ["du", "googleapiscdn", "storage."]
        .iter()
        .any(|s| v.contains(s))
    {
        "DU (Dự phòng • Tốc độ trung bình)".into()
    } else if ["hdx", "hydrax", "abyss", "playhydrax"]
        .iter()
        .any(|s| v.contains(s))
    {
        "HDX (Khuyên dùng • Tốc độ cao • Không quảng cáo)".into()
    } else {
        or(trim(name).into(), || "Server".into())
    }
}
fn sort_servers(out: &mut [Value]) {
    out.sort_by_key(|v| {
        let n = v["name"].as_str().unwrap_or_default().to_uppercase();
        -if ["HDX", "HYDRAX", "ABYSS"].iter().any(|s| n.contains(s)) {
            100
        } else if n.contains("VIP") {
            80
        } else if n.contains("FB") {
            70
        } else if n.contains("GOOGLE") {
            60
        } else if n.contains("DU") {
            10
        } else {
            50
        }
    })
}
fn server(name: String, url: String, kind: Option<String>) -> Value {
    let mut o = json!({"name":name,"embedUrl":url,"quality":"FHD","source":"animevietsub"});
    if let Some(kind) = kind {
        o["type"] = json!(kind)
    }
    o
}
fn servers(root: ElementRef<'_>, html: &str) -> Value {
    let mut out = Vec::new();
    let data = cap(html, r"window\.PLAYER_DATA\s*=\s*(\{[\s\S]*?\});");
    if let Ok(v) = serde_json::from_str::<Value>(&data)
        && let Some(link) = v["link"].as_str().filter(|s| !s.is_empty())
    {
        out.push(server(
            server_name(
                if link.contains("googleapiscdn") || link.contains("storage.") {
                    "du"
                } else {
                    ""
                },
                link,
            ),
            link.into(),
            v["playTech"].as_str().map(str::to_string),
        ))
    }
    for e in nodes(
        root,
        ".list-episode a.episode-link, .list-episode li.episode a",
    ) {
        if !e.value().classes().any(|c| c == "active") {
            continue;
        }
        let hash = e.attr("data-hash").unwrap_or_default();
        if hash.is_empty() {
            continue;
        }
        let source = e.attr("data-source").unwrap_or_default();
        let mut name = server_name(source, "");
        if name == "Server" {
            name = match source {
                "fb" => "FB Server".into(),
                "gg" => "Google".into(),
                "" => name,
                _ => source.to_uppercase(),
            }
        }
        if !out
            .iter()
            .any(|s| s["name"].as_str().unwrap_or_default().contains(&name))
        {
            out.push(server(
                name,
                hash.into(),
                Some(or(e.attr("data-play").unwrap_or_default().into(), || {
                    "api".into()
                })),
            ))
        }
    }
    for e in nodes(
        root,
        ".list-server .server-title, .list-server h3.server-title",
    ) {
        let parent = e.ancestors().filter_map(ElementRef::wrap).find(|e| {
            e.value()
                .classes()
                .any(|c| c == "backup-server" || c == "server-group")
        });
        if let Some(parent) = parent
            && let Some(ep) = first(parent, ".episode-link.active, .episode-link")
        {
            let hash = ep.attr("data-hash").unwrap_or_default();
            let name = server_name(
                &or(trim(&text(e)).into(), || {
                    ep.attr("data-source").unwrap_or_default().into()
                }),
                "",
            );
            if !hash.is_empty() && !out.iter().any(|s| s["name"] == name) {
                out.push(server(
                    name,
                    hash.into(),
                    Some(or(ep.attr("data-play").unwrap_or_default().into(), || {
                        "api".into()
                    })),
                ))
            }
        }
    }
    for e in nodes(root, "#links-backup a, .backup-link a") {
        let href = e.attr("href").unwrap_or_default();
        let href = if href.starts_with("//") {
            format!("https:{href}")
        } else {
            href.into()
        };
        if href.starts_with("http") && !out.iter().any(|v| v["embedUrl"] == href) {
            out.push(server(server_name(trim(&text(e)), &href), href, None))
        }
    }
    if out.is_empty() {
        for e in nodes(root, "iframe[src]") {
            let src = e.attr("src").unwrap_or_default();
            let src = if src.starts_with("//") {
                format!("https:{src}")
            } else {
                src.into()
            };
            if src.starts_with("http") {
                let mut name = server_name("", &src);
                if name == "Server" {
                    name = if src.contains("fb") || src.contains("facebook") {
                        "FB"
                    } else if src.contains("stream") {
                        "Stream"
                    } else if src.contains("drive.google") {
                        "Google Drive"
                    } else {
                        "Server"
                    }
                    .into()
                }
                out.push(server(name, src, Some("iframe".into())))
            }
        }
    }
    if out.is_empty() {
        let url = cap(
            html,
            r#"(?i)(?:file|source|url|src)["']?\s*[:=]\s*["']([^"']+\.m3u8[^"']*)"#,
        );
        if !url.is_empty() {
            out.push(server("Direct HLS".into(), url, Some("hls".into())))
        }
    }
    sort_servers(&mut out);
    json!(out)
}
fn backup(root: ElementRef<'_>, id: &str, base: &str) -> Value {
    let watch = if id.starts_with("http") {
        id.into()
    } else if id.contains('/') {
        format!("{base}{}{id}", if id.starts_with('/') { "" } else { "/" })
    } else {
        format!(
            "{base}/xem-phim/{}.html",
            if id.contains("tap-") {
                id.into()
            } else {
                format!("tap-01-{id}")
            }
        )
    };
    let mut out = Vec::new();
    for e in nodes(root, "a") {
        let href = e.attr("data-href").unwrap_or_default();
        if href.is_empty() {
            continue;
        }
        let play = or(e.attr("data-play").unwrap_or_default().into(), || {
            "iframe".into()
        });
        let mut p = url::form_urlencoded::Serializer::new(String::new());
        p.append_pair("link", href)
            .append_pair("play", &play)
            .append_pair("id", e.attr("data-id").unwrap_or_default())
            .append_pair("referer", &watch);
        // data-href is usually an opaque lookup key. A random "du" in it
        // must not rename HDX and move the backup ahead of the main server.
        let label = text(e);
        let name = server_name(trim(&label), "");
        let name = if name == "Server" {
            server_name("", href)
        } else {
            name
        };
        out.push(server(name, p.finish(), Some(play)))
    }
    sort_servers(&mut out);
    json!(out)
}
fn schedule(root: ElementRef<'_>, base: &str, now: f64) -> Value {
    let mut out = Vec::new();
    for section in nodes(root, "section.Homeschedule") {
        let day = or(trim(&texts(section, ".Top h1 b")).into(), || {
            trim(&texts(section, ".Top h1")).into()
        });
        if day.is_empty() {
            continue;
        }
        let mut anime = Vec::new();
        for e in nodes(section, "ul.MovieList > li") {
            if let Some(mut c) = card(e, base) {
                let image = nodes(e, ".Image");
                let mut times = Vec::new();
                let mut bs = Vec::new();
                for image in image {
                    times.extend(nodes(image, ".mli-timeschedule"));
                    bs.extend(nodes(image, "span.b"));
                }
                if let Some(t) = times.first() {
                    let delay = trim(&text(*t)).to_string();
                    if !delay.is_empty() {
                        c["airingDelay"] = json!(delay)
                    }
                    if let Some(n) = int(t.attr("data-timer_second").unwrap_or_default()) {
                        c["airingInSeconds"] = json!(n)
                    }
                }
                if let Some(t) = bs.first() {
                    let t = trim(&text(*t)).to_string();
                    if !t.is_empty() {
                        c["airingTime"] = json!(t)
                    }
                }
                anime.push(c)
            }
        }
        if !anime.is_empty() {
            out.push(json!({"day":trim(&day.replace(',',"")),"animes":anime,"fetchedAt":now}))
        }
    }
    out.sort_by_key(|v| match v["day"].as_str().unwrap_or_default() {
        "Thứ Hai" | "Thứ 2" => 1,
        "Thứ Ba" | "Thứ 3" => 2,
        "Thứ Tư" | "Thứ 4" => 3,
        "Thứ Năm" | "Thứ 5" => 4,
        "Thứ Sáu" | "Thứ 6" => 5,
        "Thứ Bảy" | "Thứ 7" => 6,
        "Chủ Nhật" => 7,
        _ => 99,
    });
    json!(out)
}
fn hls(html: &str, base: &str) -> Value {
    let lines: Vec<_> = html
        .split('\n')
        .map(trim)
        .filter(|s| !s.is_empty())
        .collect();
    let mut out = Vec::new();
    let mut master = false;
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        if line.contains("#EXT-X-STREAM-INF") {
            master = true;
            let bw = float(&cap(line, r"BANDWIDTH=([0-9]+)"));
            let res = cap(line, r"RESOLUTION=([0-9]+x[0-9]+)");
            let quality = if !res.is_empty() {
                format!("{}p", res.split('x').nth(1).unwrap_or_default())
            } else if let Some(b) = bw {
                format!(
                    "{}p",
                    if b > 4000000.0 {
                        1080
                    } else if b > 2000000.0 {
                        720
                    } else if b > 1000000.0 {
                        480
                    } else {
                        360
                    }
                )
            } else {
                "unknown".into()
            };
            if let Some(url) = lines.get(i + 1).filter(|s| !s.starts_with('#')) {
                let url = if url.starts_with("http") {
                    url.to_string()
                } else {
                    url::Url::parse(base)
                        .and_then(|b| b.join(url))
                        .map(|v| v.to_string())
                        .unwrap_or_default()
                };
                let mut o = Obj::new();
                string(&mut o, "quality", quality);
                number(&mut o, "bandwidth", bw);
                optional(&mut o, "resolution", res);
                string(&mut o, "url", url);
                out.push(Value::Object(o));
                i += 1
            }
        }
        i += 1
    }
    out.sort_by_key(|v| -(int(v["quality"].as_str().unwrap_or_default()).unwrap_or(0.0) as i64));
    let mut o = Obj::new();
    string(&mut o, "type", if master { "master" } else { "media" });
    o.insert("qualities".into(), json!(out));
    if let Some(first) = out.first() {
        o.insert("defaultUrl".into(), first["url"].clone());
    }
    Value::Object(o)
}
fn pagination(root: ElementRef<'_>, html: &str) -> Value {
    let current = int(&cap(
        html,
        r#"(?i)<span[^>]*class="[^"]*current[^"]*"[^>]*>([0-9]+)"#,
    ))
    .unwrap_or(1.0);
    let total = re(r"(?i)trang-([0-9]+)\.html")
        .captures_iter(html)
        .filter_map(|c| int(&c[1]))
        .fold(1.0, f64::max);
    let heading = txt(
        root,
        ".cat-heading, .heading, h1, h2.heading, .heading-line",
    );
    let count = or(
        cap(&heading, r"(?i)(?:lưu|xem|đã lưu|đã xem)\s*([0-9]+)"),
        || cap(&heading, r"(?i)([0-9]+)\s*anime"),
    );
    let mut o = Obj::new();
    o.insert("currentPage".into(), json!(current));
    o.insert("totalPages".into(), json!(total));
    optional(&mut o, "headerTitle", heading);
    number(&mut o, "totalCount", float(&count));
    Value::Object(o)
}
fn account(root: ElementRef<'_>, base: &str) -> Value {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for e in nodes(
        root,
        "article.TPost, li.TPost, .TPost.TPostMv, .TPost, li.TPostMv, article.TPostMv, .item, div.post",
    ) {
        let href = attr(e, "a[href*=\"/phim/\"]", "href");
        let id = cap(&href, r"/phim/([^/?#]+)");
        if id.is_empty() || !seen.insert(id.clone()) {
            continue;
        }
        let title = or(txt(e, "h2.Title, h2, h3, .Title"), || {
            or(attr(e, "a[href*=\"/phim/\"]", "title"), || {
                or(attr(e, "img", "alt"), || {
                    replace(&id, r"-a[0-9]+$", "").replace('-', " ")
                })
            })
        });
        let thumbnail = absolute(
            base,
            &or(attr(e, "img", "data-src"), || attr(e, "img", "src")),
        );
        let badge = txt(e, ".mli-eps, .mli-quality, .ribbon, .episode");
        let mut ep = float(&cap(&badge, r"([0-9]+)"));
        let year = txt(
            e,
            "span.Year:not(.MovieFav):not(.MovieUpdate-recent):not(.AAIco-history)",
        );
        let raw = txt(
            e,
            "span.MovieFav, span.AAIco-bookmark, [class*=\"MovieFav\"]",
        );
        let saved = if raw.is_empty() || raw.to_lowercase().starts_with("lưu") {
            raw
        } else {
            format!("Lưu {raw}")
        };
        let updated = txt(
            e,
            "span.MovieUpdate-recent, span.AAIco-update, [class*=\"MovieUpdate\"]",
        );
        let watched = txt(e, "span.AAIco-history, [class*=\"history\"]");
        let resume = first(
            e,
            "a.hc-resume, a[href*=\"/tap-\"], a[href*=\".html\"]:has(i.fa-play)",
        );
        let mut resume_url = String::new();
        let mut ep_title = String::new();
        if let Some(r) = resume {
            resume_url = absolute(base, r.attr("href").unwrap_or_default());
            let m = cap(trim(&text(r)), r"(?i)[Tt]ập\s*([0-9]+|Full)");
            if !m.is_empty() {
                ep_title = format!("Tập {m}");
                if m != "Full" {
                    ep = Some(int(&m).unwrap_or(f64::NAN))
                }
            }
        }
        let mut o = Obj::new();
        string(&mut o, "animeId", id);
        string(&mut o, "title", title);
        optional(&mut o, "thumbnail", thumbnail);
        string(&mut o, "url", absolute(base, &href));
        number(&mut o, "episodeNumber", ep);
        optional(&mut o, "episodeTitle", ep_title);
        optional(&mut o, "status", badge);
        if has(&year, r"^[0-9]{4}$") {
            string(&mut o, "year", year)
        }
        optional(&mut o, "savedTime", saved);
        optional(&mut o, "updatedTime", updated);
        optional(&mut o, "watchedTime", watched);
        optional(&mut o, "resumeUrl", resume_url);
        optional(&mut o, "dataId", attr(e, ".movie-close-button", "data-id"));
        out.push(Value::Object(o))
    }
    json!(out)
}
fn profile(root: ElementRef<'_>, base: &str) -> Value {
    let handle = txt(root, ".upe-handle, #upe-current-username");
    let mut username = if handle.is_empty() || handle.starts_with('@') {
        handle
    } else {
        format!("@{handle}")
    };
    if username.is_empty() {
        for e in nodes(root, ".upe-meta *, .profile-header *") {
            let s = trim(&text(e)).to_string();
            if s.starts_with('@') && (2..=35).contains(&len(&s)) && !s.contains([' ', '\n']) {
                username = s;
                break;
            }
        }
    }
    if username.is_empty() {
        for e in nodes(root, "a") {
            let s = text(e);
            let href = e.attr("href").unwrap_or_default();
            if s.contains("Xem trang công khai")
                || href.contains("/u/")
                || href.contains("/member/")
            {
                let n = cap(href, r"(?i)(?:u|member|user|profile)/([a-zA-Z0-9._-]+)");
                if !n.is_empty() {
                    username = format!("@{n}");
                    break;
                }
            }
        }
    }
    let mut name = txt(root, "h1.upe-name, .upe-name, .upe-meta h1");
    if len(&name) >= 50 || name.contains("Anime") || name.contains("Trang chủ") {
        name.clear()
    }
    if name.is_empty() {
        let value = attr(
            root,
            "#upe-fullname, input[name=\"fullname\"], input[name=\"display_name\"]",
            "value",
        );
        if len(trim(&value)) < 50 {
            name = trim(&value).into()
        }
    }
    if name.is_empty()
        && let Some(e) = first(root, ".upe-meta")
    {
        let v = txt(e, "h1, h2, h3");
        if len(&v) < 50 && v != username {
            name = v
        }
    }
    if name.is_empty() {
        let sel = ".user-name, .username, .UserInfo, [data-username], .LoggedUser, .btn-user, .user-info span";
        let raw = or(txt(root, sel), || attr(root, sel, "data-username"));
        let raw = if raw.contains("Tài khoản") {
            trim(&raw.replacen("Tài khoản", "", 1)).into()
        } else {
            raw
        };
        if len(&raw) < 50 {
            name = raw
        }
    }
    if name.is_empty() {
        name = username.strip_prefix('@').unwrap_or(&username).into()
    }
    let sel = "#upe-avatar-img, .upe-avatar, #upe-avatar-preview, .user-avatar img";
    let mut avatar = or(attr(root, sel, "src"), || attr(root, sel, "data-src"));
    if avatar.is_empty() {
        for e in nodes(root, "img") {
            let src = e.attr("src").unwrap_or_default();
            if src.contains("/data/avatar/")
                || src.contains("avatar")
                || src.contains("googleusercontent.com")
            {
                avatar = src.into();
                break;
            }
        }
    }
    let mut user_id = cap(&avatar, r"user-([0-9]+)");
    if user_id.is_empty() {
        let sel = "input[name=\"user_id\"], input[name=\"id\"], [data-user-id]";
        user_id = trim(&or(attr(root, sel, "value"), || {
            attr(root, sel, "data-user-id")
        }))
        .into()
    }
    let joined = if first(root, ".upe-joined").is_some() {
        txt(root, ".upe-joined")
    } else {
        nodes(root, "span, p, small, div")
            .into_iter()
            .map(|e| trim(&text(e)).to_string())
            .find(|s| s.contains("Tham gia ") && len(s) < 40)
            .unwrap_or_default()
    };
    let avatar = if avatar.starts_with('/') {
        format!("{base}{avatar}")
    } else {
        avatar
    };
    let mut o = Obj::new();
    optional(&mut o, "userDisplayName", name);
    optional(&mut o, "username", username);
    optional(&mut o, "userAvatarUrl", avatar);
    optional(&mut o, "joinedDate", joined);
    optional(&mut o, "userId", user_id);
    Value::Object(o)
}
/// Pure stream branch after optional AJAX resolution; null means browser extraction is required.
pub fn stream_value(server: &Value, base: &str, ua: &str, from_api: bool) -> Value {
    let mut link = server["embedUrl"].as_str().unwrap_or_default().to_string();
    let name = server["name"].as_str().unwrap_or_default();
    let kind = server["type"].as_str().unwrap_or_default();
    let quality = server["quality"].as_str().filter(|s| !s.is_empty());
    let initial_direct = !from_api
        && (link.contains(".m3u8") || link.contains(".mp4") || link.contains("/playlist/"));
    if link.starts_with("//") {
        link = format!("https:{link}")
    }
    let mut result = if initial_direct {
        let lower = link.to_lowercase();
        let stream_type = if link.contains(".m3u8") || link.contains("/playlist/") {
            "hls"
        } else {
            "mp4"
        };
        if lower.contains("storage.googleapiscdn.com")
            || lower.contains("storage.googleapis.com")
            || lower.contains("/chunks/")
            || lower.contains("/playlist/")
        {
            let mut params = url::form_urlencoded::Serializer::new(String::new());
            params
                .append_pair("url", &link)
                .append_pair("referer", base);
            link = format!("nekostream-media://proxy?{}", params.finish());
        }
        json!({"url":link,"type":stream_type,"quality":quality.unwrap_or("HD"),"headers":{"Referer":base,"Origin":base}})
    } else {
        let abyss = link.contains("abyss")
            || link.contains("playhydrax")
            || link.contains("hydrax")
            || (!from_api && (name.contains("HDX") || name.contains("Hydrax")));
        let du = link.contains("googleapiscdn.com")
            || link.contains("googleapis.com")
            || link.contains("storage.")
            || (!from_api && (name.contains("DU") || kind == "iframe"));
        if abyss || du {
            let default_ref = if from_api || abyss {
                format!("{}/", base.trim_end_matches('/'))
            } else {
                base.to_string()
            };
            let referer = server["referer"]
                .as_str()
                .filter(|s| !s.is_empty())
                .unwrap_or(&default_ref);
            let origin = url::Url::parse(referer)
                .map(|u| u.origin().ascii_serialization())
                .unwrap_or_else(|_| base.to_string());
            json!({"url":link,"type":"iframe","quality":quality.unwrap_or("FHD"),"headers":{"Referer":referer,"Origin":origin}})
        } else if from_api {
            json!({"url":link,"type":if link.contains(".m3u8"){"hls"}else{"mp4"},"quality":quality.unwrap_or("HD"),"headers":{"Referer":base,"Origin":base}})
        } else {
            Value::Null
        }
    };
    if !result.is_null() && !ua.is_empty() {
        result["headers"]["User-Agent"] = json!(ua)
    }
    result
}

/// Direct Rust API, returning owned DTOs. `now` is supplied by the caller for deterministic schedules.
pub fn parse_value(kind: &str, html: &str, id: &str, base_url: &str, now: f64) -> Value {
    if kind == "stream" {
        return stream_value(
            &serde_json::from_str(html).unwrap_or(Value::Null),
            base_url,
            id,
            serde_json::from_str::<Value>(html).unwrap_or(Value::Null)["fromApi"]
                .as_bool()
                .unwrap_or(false),
        );
    }
    if kind == "hls" {
        return hls(html, base_url);
    }
    let doc = Html::parse_document(html);
    let root = doc.root_element();
    match kind {
        "cards" => cards(root, base_url),
        "detail" => detail(root, html, id, base_url),
        "episodes" => episodes(root, id),
        "schedule" => schedule(root, base_url, now),
        "servers" => servers(root, html),
        "backup" => backup(root, id, base_url),
        "account" => account(root, base_url),
        "pagination" => pagination(root, html),
        "profile" => profile(root, base_url),
        _ => Value::Null,
    }
}
/// Normalization used by provider search; no shell or network effects.
pub fn clean_search_query(input: &str) -> String {
    compact(&input.nfkc().collect::<String>())
}
fn canonical(value: Value) -> Value {
    match value {
        Value::Array(v) => Value::Array(v.into_iter().map(canonical).collect()),
        Value::Object(v) => {
            let mut pairs: Vec<_> = v.into_iter().collect();
            pairs.sort_by(|(a, _), (b, _)| a.cmp(b));
            Value::Object(pairs.into_iter().map(|(k, v)| (k, canonical(v))).collect())
        }
        Value::Number(ref n) => {
            if let Some(f) = n.as_f64()
                && f.fract() == 0.0
                && f.abs() < (i64::MAX as f64)
            {
                return json!(f as i64);
            }
            value
        }
        _ => value,
    }
}
/// JSON-text bridge used by Rust Anything characterization.
pub fn parse_avs(
    kind: String,
    html: String,
    id: String,
    base_url: String,
    now: f64,
) -> Result<String, String> {
    serde_json::to_string(&canonical(parse_value(&kind, &html, &id, &base_url, now)))
        .map_err(|e| format!("Error: {e}"))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn duplicate_episodes_preserve_numbering() {
        let html = "<div class='list-episode'><a class='episode-link'>1</a><a class='episode-link'>1</a><a class='episode-link'>Full</a></div>";
        let v = parse_value("episodes", html, "a", "https://test", 0.0);
        assert_eq!(v[0]["number"], 1);
        assert_eq!(v[1]["number"], 2);
        assert_eq!(v[2]["number"], 3);
    }
    #[test]
    fn iframe_servers_and_relative_backup_referer() {
        let v = parse_value(
            "servers",
            "<iframe src='//abyss.to/a'></iframe>",
            "x",
            "https://test",
            0.0,
        );
        assert_eq!(v[0]["type"], "iframe");
        assert_eq!(v[0]["embedUrl"], "https://abyss.to/a");
        let b = parse_value(
            "backup",
            "<a data-href='hash' data-play='api'>HDX</a>",
            "123",
            "https://test",
            0.0,
        );
        assert!(b[0]["embedUrl"].as_str().is_some_and(|s| {
            s.contains("referer=https%3A%2F%2Ftest%2Fxem-phim%2Ftap-01-123.html")
        }));
    }
    #[test]
    fn direct_stream_precedes_iframe_name_and_preserves_proxy() {
        let value = stream_value(
            &json!({"name":"HDX","embedUrl":"https://storage.googleapis.com/v.mp4","type":"iframe"}),
            "https://animevietsub.news",
            "ua",
            false,
        );
        assert_eq!(value["type"], "mp4");
        assert!(
            value["url"]
                .as_str()
                .is_some_and(|s| s.starts_with("nekostream-media://proxy?"))
        );
        let iframe = stream_value(
            &json!({"name":"HDX","embedUrl":"https://abyss.to/embed"}),
            "https://animevietsub.news",
            "ua",
            false,
        );
        assert_eq!(iframe["type"], "iframe");
        assert_eq!(iframe["quality"], "FHD");
        assert_eq!(iframe["headers"]["Referer"], "https://animevietsub.news/");
        let du = stream_value(
            &json!({"name":"DU","embedUrl":"https://storage.example/embed"}),
            "https://animevietsub.news",
            "ua",
            false,
        );
        assert_eq!(du["headers"]["Referer"], "https://animevietsub.news");
    }
    #[test]
    fn query_unicode_normalization() {
        assert_eq!(clean_search_query("  Ａ\u{feff}Ｂ\nConan "), "A B Conan");
    }
}
