//! Display-only movie metadata and stream information. Playback retains the
//! original provider data on the worker, including all media and subtitle URLs.
use nekostream::{metadata::MetadataClient, playback};
use serde_json::Value;
use std::sync::OnceLock;

#[derive(Default, Debug, Clone, PartialEq, Eq)]
pub struct Info {
    pub rows: Vec<(&'static str, String)>,
    pub description: String,
    pub artwork: Option<String>,
    pub enriched: bool,
}

pub async fn enrich(detail: Value) -> Info {
    // Keep the CLI client's per-service rate limits and cache across titles.
    static CLIENT: OnceLock<MetadataClient> = OnceLock::new();
    let original = info(&detail);
    let detail = CLIENT.get_or_init(MetadataClient::new).enrich(detail).await;
    let mut result = info(&detail);
    result.enriched = result != original;
    result
}

fn text(value: &Value) -> Option<&str> {
    value.as_str().map(str::trim).filter(|s| {
        !s.is_empty()
            && *s != "Unknown"
            && !s.contains("://")
            && !s.starts_with("//")
            && !s.contains('<')
    })
}

fn display_value(value: &Value) -> Option<String> {
    if let Some(entries) = value.as_array() {
        let labels: Vec<_> = entries
            .iter()
            .filter_map(|v| text(v).or_else(|| text(&v["name"]).or_else(|| text(&v["title"]))))
            .take(32)
            .collect();
        return (!labels.is_empty()).then(|| labels.join(", "));
    }
    if let Some(n) = value.as_f64() {
        return (n >= 0.).then(|| n.to_string());
    }
    text(value).map(str::to_owned)
}

pub fn info(detail: &Value) -> Info {
    let mut rows = Vec::new();
    for (label, keys) in [
        ("Tên khác", &["titleAlt"][..]),
        ("Tên gọi", &["synonyms"]),
        ("Chủ đề", &["themes"]),
        ("Nhà sản xuất", &["producers"]),
        ("Bản quyền", &["licensors"]),
        ("Lượt đánh giá", &["ratingCount"]),
        ("Tập đã có", &["availableEpisodeCount"]),
        ("Mùa", &["season"]),
        ("Phụ đề", &["subtitleLanguages"]),
        ("Chất lượng", &["quality"]),
        ("Phân loại tuổi", &["contentRating"]),
        ("Nguồn chuyển thể", &["sourceMaterial"]),
        ("Phong cách", &["animeStyles"]),
        ("Phim liên quan", &["animeGroups"]),
        ("Thể loại", &["genres", "tags"]),
        ("Định dạng", &["type"]),
        ("Tình trạng", &["status", "statusLabel"]),
        ("Số tập", &["episodeCount", "totalEpisodes"]),
        ("Thời lượng", &["duration"]),
        ("Ra mắt", &["premiered", "seasonLabel", "year"]),
        ("Studio", &["studios", "studio"]),
        ("Đạo diễn", &["director"]),
        ("Điểm", &["rating"]),
        ("Điểm MAL", &["malScore"]),
        ("Lượt xem", &["viewCount", "views"]),
    ] {
        if let Some(value) = keys.iter().find_map(|key| display_value(&detail[*key])) {
            let value = match (keys[0], value.as_str()) {
                ("status", "RELEASING" | "ongoing") => "Đang phát",
                ("status", "FINISHED" | "completed") => "Đã hoàn thành",
                ("status", "NOT_YET_RELEASED" | "upcoming") => "Sắp chiếu",
                ("status", "CANCELLED") => "Đã hủy",
                ("status", "HIATUS") => "Tạm dừng",
                _ => &value,
            };
            rows.push((label, value.chars().take(512).collect()));
        }
    }
    for (label, key, nested) in [
        ("Ngày bắt đầu", "aired_from", "from"),
        ("Ngày kết thúc", "aired_to", "to"),
    ] {
        if let Some(date) =
            display_value(&detail[key]).or_else(|| display_value(&detail["aired"][nested]))
        {
            rows.push((label, date));
        }
    }
    let artwork = ["banner", "cover"].into_iter().find_map(|field| {
        let url = reqwest::Url::parse(detail[field].as_str()?).ok()?;
        (url.scheme() == "https"
            && url.username().is_empty()
            && url.password().is_none()
            && url.query().is_none()
            && url.fragment().is_none())
        .then(|| url.to_string())
    });
    Info {
        rows,
        artwork,
        description: ["descriptionVi", "description", "descriptionEn", "synopsis"]
            .into_iter()
            .find_map(|key| {
                let raw = detail[key].as_str()?;
                let html = scraper::Html::parse_fragment(raw);
                let clean = html
                    .root_element()
                    .text()
                    .flat_map(str::split_whitespace)
                    .filter(|word| !word.contains("://") && !word.starts_with("//"))
                    .collect::<Vec<_>>()
                    .join(" ");
                text(&Value::String(clean)).map(|s| s.chars().take(8000).collect())
            })
            .unwrap_or_default(),
        enriched: false,
    }
}

#[derive(Default, Debug)]
pub struct Stream {
    pub kind: &'static str,
    pub quality: String,
    pub subtitles: usize,
    pub qualities: Vec<String>,
}

pub fn server_quality(server: &Value) -> Option<&str> {
    let label = server["quality"].as_str()?;
    match label.to_ascii_lowercase().as_str() {
        "sd" | "hd" | "fhd" | "uhd" | "full hd" | "fullhd" | "2k" | "4k" | "8k" => Some(label),
        _ => {
            let size = label.trim_end_matches(['p', 'P']);
            ((3..=4).contains(&size.len())
                && label.len() <= size.len() + 1
                && size.bytes().all(|b| b.is_ascii_digit()))
            .then_some(label)
        }
    }
}

pub fn inspect(source: &Value) -> Stream {
    let kind = match source["type"].as_str() {
        Some("iframe") => "Trình phát nhúng",
        Some("hls") => "HLS",
        Some("mp4") => "MP4",
        Some("dash") => "DASH",
        _ => "Video",
    };
    let mut qualities = Vec::new();
    for variant in source["qualities"].as_array().into_iter().flatten() {
        if let Some(q) = server_quality(variant)
            && !qualities.iter().any(|other| other == q)
            && playback::validate_stream(variant).is_ok()
        {
            qualities.push(q.to_owned());
        }
    }
    Stream {
        kind,
        quality: server_quality(source).unwrap_or_default().to_owned(),
        subtitles: source["subtitles"].as_array().map_or(0, Vec::len),
        qualities,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn metadata_handles_all_provider_shapes_without_nested_payloads() {
        let detail = json!({
            "episodeCount": 12.0, "genres": ["Fantasy", {"name":"Drama","url":"private"}],
            "studios": [{"name":"Aurora"}], "status":"FINISHED", "descriptionEn":"Synopsis",
            "watchUrl": "private", "providerMetadata": {"studio":"private"},
            "banner":"https://art.test/banner?private", "cover":"https://art.test/public"
        });
        let result = info(&detail);
        assert!(result.rows.contains(&("Số tập", "12".into())));
        assert!(result.rows.contains(&("Thể loại", "Fantasy, Drama".into())));
        assert!(result.rows.contains(&("Studio", "Aurora".into())));
        assert!(
            result
                .rows
                .contains(&("Tình trạng", "Đã hoàn thành".into()))
        );
        assert_eq!(result.description, "Synopsis");
        assert_eq!(result.artwork.as_deref(), Some("https://art.test/public"));
        assert!(!format!("{result:?}").contains("private"));
    }

    #[test]
    fn vietnamese_synopsis_and_extended_info() {
        let v = info(
            &json!({"descriptionVi":"<p>Chào &amp; mừng</p>","description":"Other","animeGroups":[{"title":"OVA"}],"aired":{"from":"2026"},"subtitleLanguages":["VI"]}),
        );
        assert_eq!(v.description, "Chào & mừng");
        for row in [
            ("Phim liên quan", "OVA"),
            ("Ngày bắt đầu", "2026"),
            ("Phụ đề", "VI"),
        ] {
            assert!(v.rows.contains(&(row.0, row.1.into())));
        }
        assert_eq!(
            info(&json!({"synopsis":"Fallback"})).description,
            "Fallback"
        );
    }
    #[tokio::test]
    async fn missing_title_keeps_provider_metadata_without_online_lookup() {
        let result = enrich(json!({"studio":"Aurora", "description":"Nội dung"})).await;
        assert_eq!(result.rows, [("Studio", "Aurora".into())]);
        assert_eq!(result.description, "Nội dung");
        assert!(!result.enriched);
    }

    #[test]
    fn stream_has_only_eligible_unique_quality_labels() {
        let stream = inspect(&json!({
            "type":"hls", "url":"https://test.invalid/private", "quality":"FHD",
            "headers":{"Authorization":"private"}, "subtitles":[{"file":"private"}],
            "localStorageState":{"token":"private"}, "sessionStorageState":{"id":"private"},
            "qualities":[{"quality":"1080p","url":"https://test.invalid/private"},
                         {"quality":"720p","url":"https://test.invalid/private"},
                         {"quality":"720p","url":"https://test.invalid/private"},
                         {"quality":"360p","url":"file:///private"},
                         {"quality":"private","url":"https://test.invalid/hi"},
                         {"quality":"480p"}]
        }));
        assert_eq!(stream.kind, "HLS");
        assert_eq!(stream.quality, "FHD");
        assert_eq!(stream.subtitles, 1);
        assert_eq!(stream.qualities, ["1080p", "720p"]);
        assert!(!format!("{stream:?}").contains("private"));
    }

    #[test]
    fn embedded_server_quality_is_only_a_label() {
        let stream = inspect(&json!({"type":"iframe", "quality":"HD"}));
        assert!(stream.qualities.is_empty());
        assert_eq!(stream.quality, "HD");
        assert!(server_quality(&json!({"quality":"auto"})).is_none());
    }
}
