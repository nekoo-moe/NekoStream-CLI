//! Extract only display fields. Provider objects and playback inputs stay on the worker.
use super::*;

pub(crate) fn field<'a>(value: &'a Value, keys: &[&str]) -> Option<&'a str> {
    keys.iter()
        .find_map(|k| value[*k].as_str().map(str::trim).filter(|s| !s.is_empty()))
}

fn number(value: &Value) -> Option<String> {
    value
        .as_f64()
        .map(|n| n.to_string())
        .or_else(|| value.as_str().filter(|s| !s.is_empty()).map(str::to_owned))
}

pub(crate) fn card(value: &Value, id: &str) -> Card {
    let status = field(
        value,
        &["episodeLabel", "episodeTitle", "statusLabel", "status"],
    )
    .map(
        |status| match status.strip_prefix("TẬP").map(str::trim_start) {
            Some(ep) if ep.starts_with(|c: char| c.is_ascii_digit()) => format!("Tập {ep}"),
            _ => status.to_owned(),
        },
    )
    .or_else(|| number(&value["currentEpisode"]).map(|ep| format!("Tập {ep}")))
    .or_else(|| number(&value["totalEpisodes"]).map(|ep| format!("{ep} tập")));
    Card {
        id: id.into(),
        title: field(value, &["title", "animeTitle"])
            .unwrap_or("Chưa có tên")
            .into(),
        image: field(value, &["thumbnail", "cover"])
            .unwrap_or_default()
            .into(),
        meta: [status, number(&value["year"])]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" · "),
    }
}

pub(crate) fn page(data: &Value, listing: bool) -> Result<Reply, String> {
    let items = if listing { &data["items"] } else { data };
    let cards = items
        .as_array()
        .ok_or("invalid_data")?
        .iter()
        .filter_map(|v| Some(card(v, field(v, &["id"])?)))
        .collect();
    let next = data["pagination"]["nextPage"]
        .as_u64()
        .and_then(|n| u32::try_from(n).ok())
        .filter(|n| *n > 0);
    Ok(Reply::Page { cards, next })
}

pub(super) fn all_history(data: &Value) -> Vec<(String, HistoryItem)> {
    data.as_array()
        .into_iter()
        .flatten()
        .filter_map(|row| {
            let provider = field(row, &["provider"])?;
            if !ProviderClient::SUPPORTED.contains(&provider) {
                return None;
            }
            Some((
                provider.into(),
                HistoryItem {
                    card: card(row, field(row, &["animeId"])?),
                    episode_id: field(row, &["episodeId"]).unwrap_or_default().into(),
                },
            ))
        })
        .collect()
}

/// Preserve provider order even when two distinct streams share a display name.
pub(super) fn server_labels(servers: &[Value]) -> Vec<String> {
    servers
        .iter()
        .enumerate()
        .map(|(i, server)| {
            let name = match field(server, &["name", "label"]) {
                Some(name) if servers.len() > 1 => format!("{} · {name}", i + 1),
                Some(name) => name.to_owned(),
                None => format!("Máy chủ {}", i + 1),
            };
            if let Some(quality) = crate::movie::server_quality(server)
                && !name.contains(quality)
            {
                format!("{name} · {quality}")
            } else {
                name
            }
        })
        .collect()
}

pub(super) fn episode(raw: &Value) -> Option<Episode> {
    let id = field(raw, &["id"])?;
    let title = field(raw, &["title"])
        .map(str::to_owned)
        .or_else(|| number(&raw["number"]).map(|n| format!("Tập {n}")))
        .unwrap_or_else(|| "Phim lẻ".into());
    Some(Episode {
        number: nekostream::watch::episode_number(&raw["number"]),
        id: id.into(),
        title,
    })
}

pub(super) fn profile(user: &Value, base: &str) -> Profile {
    let name = field(user, &["userDisplayName", "username"])
        .unwrap_or_default()
        .chars()
        .take(80)
        .collect();
    let avatar = field(user, &["userAvatarUrl"])
        .and_then(|s| {
            let url = reqwest::Url::parse(base).ok()?.join(s).ok()?;
            (url.scheme() == "https" && url.username().is_empty() && url.password().is_none())
                .then(|| url.to_string())
        })
        .unwrap_or_default();
    let mut rows = Vec::new();
    for (key, label) in [
        ("username", "Tên đăng nhập"),
        ("userId", "ID"),
        ("level", "Cấp độ"),
        ("exp", "Kinh nghiệm"),
        ("joinedDate", "Tham gia"),
    ] {
        let val = &user[key];
        let text = if val.is_number() {
            Some(val.to_string())
        } else {
            field(user, &[key]).map(|s| s.chars().take(80).collect())
        };
        if let Some(v) = text {
            rows.push((label.into(), v));
        }
    }
    let vip = &user["isVip"];
    let vip = vip.as_bool().or_else(|| match number(vip)?.as_str() {
        "1" | "true" => Some(true),
        "0" | "false" => Some(false),
        _ => None,
    });
    if let Some(v) = vip {
        rows.push(("Hạng".into(), if v { "VIP" } else { "Thành viên" }.into()));
    }
    Profile { name, avatar, rows }
}
