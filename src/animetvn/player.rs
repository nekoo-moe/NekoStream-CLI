//! Read the provider's serialized Alpine player data without evaluating scripts.
use crate::animetvn_parsers as parsers;
use scraper::{Html, Selector};
use serde_json::{Value, json};
use std::collections::HashSet;

fn invalid() -> String {
    "stream_not_found: dữ liệu player AnimeTVN không hợp lệ".into()
}

/// Decode the quoted JavaScript strings Laravel emits around JSON payloads.
/// Restrict the accepted syntax to data literals; no expressions are executed.
fn quoted(input: &str) -> Option<(String, &str)> {
    let quote = input.chars().next()?;
    if !matches!(quote, '\'' | '"') {
        return None;
    }
    let mut encoded = String::from("\"");
    let mut chars = input[1..].char_indices();
    while let Some((index, c)) = chars.next() {
        if c == quote {
            encoded.push('"');
            return Some((serde_json::from_str(&encoded).ok()?, &input[index + 2..]));
        }
        match c {
            '\\' => {
                let (_, escape) = chars.next()?;
                match escape {
                    '\'' => encoded.push('\''),
                    '"' | '\\' | '/' | 'b' | 'f' | 'n' | 'r' | 't' | 'u' => {
                        encoded.push('\\');
                        encoded.push(escape);
                    }
                    _ => return None,
                }
            }
            '"' => encoded.push_str("\\\""),
            '\n' | '\r' => return None,
            _ => encoded.push(c),
        }
    }
    None
}

pub(super) fn servers(html: &str, watch: &str) -> Result<Option<Vec<Value>>, String> {
    let document = Html::parse_document(html);
    let selector = Selector::parse("[x-data]").expect("constant player selector");
    let Some(data) = document
        .select(&selector)
        .filter_map(|node| node.value().attr("x-data"))
        .find_map(|data| data.trim().strip_prefix("player("))
    else {
        return Ok(None);
    };
    let data = data
        .trim_start()
        .strip_prefix("JSON.parse(")
        .ok_or_else(invalid)?;
    let (raw, tail) = quoted(data.trim_start()).ok_or_else(invalid)?;
    let tail = tail.trim_start().strip_prefix(')').ok_or_else(invalid)?;
    let tail = tail.trim_start().strip_prefix(',').ok_or_else(invalid)?;
    let (endpoint, _) = quoted(tail.trim_start()).ok_or_else(invalid)?;
    let endpoint = parsers::provider_url(watch, &endpoint).ok_or_else(invalid)?;
    let rows: Value = serde_json::from_str(&raw).map_err(|_| invalid())?;
    let rows = rows.as_array().ok_or_else(invalid)?;
    let mut seen = HashSet::new();
    let mut servers = Vec::new();
    for row in rows {
        let id = row["id"]
            .as_str()
            .map(str::to_owned)
            .or_else(|| row["id"].as_u64().map(|id| id.to_string()))
            .filter(|id| !id.is_empty())
            .ok_or_else(invalid)?;
        if !seen.insert(id.clone()) {
            continue;
        }
        let direct = row["url"]
            .as_str()
            .filter(|raw| !raw.trim().is_empty())
            .map(|raw| parsers::absolute(watch, raw).ok_or_else(invalid))
            .transpose()?;
        let token = row["token"].as_str().unwrap_or("");
        if direct.is_none() && token.trim().is_empty() {
            return Err(invalid());
        }
        let name = row["name"]
            .as_str()
            .filter(|name| !name.trim().is_empty())
            .map(str::to_owned)
            .unwrap_or_else(|| format!("Server {}", servers.len() + 1));
        servers.push(
            json!({"id":id,"name":name,"link":token,"url":direct,"resolveUrl":endpoint,
            "type":"iframe","quality":"auto","source":"animetvn","watchUrl":watch}),
        );
    }
    Ok(Some(servers))
}
