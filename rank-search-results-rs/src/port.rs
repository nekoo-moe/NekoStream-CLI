//! Provider search ranking, preserving JavaScript normalization and stable ties.
#![forbid(unsafe_code)]

use regex::Regex;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;
use std::{cell::RefCell, rc::Rc};
use unicode_normalization::UnicodeNormalization;

// ECMAScript whitespace differs from Rust's: FEFF is whitespace, 0085 is not.
const SPACE: &str = r"[\t\n\x0B\x0C\r \u{00A0}\u{1680}\u{2000}-\u{200A}\u{2028}\u{2029}\u{202F}\u{205F}\u{3000}\u{FEFF}]";
static LABELS: LazyLock<(Regex, Regex)> = LazyLock::new(|| {
    let label = format!(r"(?:vietsub|thuyết minh|lồng tiếng|fhd|hd|full|tập{SPACE}+[0-9]+)");
    // INFALLIBLE: both expressions are fixed, valid patterns, not user input.
    let bracket = Regex::new(&format!(
        r"(?i){SPACE}*[\[(]{SPACE}*{label}{SPACE}*[\])]{SPACE}*$"
    ))
    .unwrap_or_else(|e| unreachable!("invalid constant pattern: {e}"));
    let trailing = Regex::new(&format!(
        r"(?i)(?:{SPACE}*[-–—|:]{SPACE}*|{SPACE}+){label}{SPACE}*$"
    ))
    .unwrap_or_else(|e| unreachable!("invalid constant pattern: {e}"));
    (bracket, trailing)
});
static NON_TEXT: LazyLock<Regex> = LazyLock::new(|| {
    // INFALLIBLE: this is a fixed valid Unicode property expression.
    Regex::new(r"[^\p{L}\p{N}]+").unwrap_or_else(|e| unreachable!("invalid constant pattern: {e}"))
});

fn js_space(c: char) -> bool {
    matches!(c, '\u{0009}'..='\u{000D}' | ' ' | '\u{00A0}' | '\u{1680}' |
        '\u{2000}'..='\u{200A}' | '\u{2028}' | '\u{2029}' | '\u{202F}' |
        '\u{205F}' | '\u{3000}' | '\u{FEFF}')
}

fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(v) => *v,
        Value::String(s) => !s.is_empty(),
        _ if crate::js::is_undefined(value) => false,
        _ => crate::js::as_number(value).is_none_or(|n| n != 0.0 && !n.is_nan()),
    }
}

// String(input || '') from cleanSearchQuery, including data-only malformed input.
fn js_string(value: &Value) -> String {
    if !truthy(value) {
        return String::new();
    }
    if let Some(s) = value.as_str() {
        return s.to_owned();
    }
    if let Some(units) = crate::js::string_units(value) {
        return String::from_utf16_lossy(&units);
    }
    if let Some(n) = crate::js::as_number(value) {
        return crate::js::number_to_string(n);
    }
    match value {
        Value::Bool(v) => v.to_string(),
        Value::Array(items) => items
            .iter()
            .map(|v| {
                if v.is_null() || crate::js::is_undefined(v) {
                    String::new()
                } else if v == &Value::Bool(false) {
                    "false".into()
                } else if crate::js::as_number(v) == Some(0.0) {
                    "0".into()
                } else {
                    js_string(v)
                }
            })
            .collect::<Vec<_>>()
            .join(","),
        _ => "[object Object]".into(),
    }
}

fn clean(input: &str) -> String {
    let mut result = String::with_capacity(input.len());
    let mut space = false;
    for c in input.nfkc() {
        if js_space(c) {
            space = !result.is_empty();
        } else {
            if space {
                result.push(' ');
                space = false;
            }
            result.push(c);
        }
    }
    result
}

struct Text {
    accented: String,
    folded: String,
    tokens: Vec<String>,
}

fn digits(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit())
}

thread_local! {
    static TEXT_CACHE: RefCell<HashMap<String, Rc<Text>>> = RefCell::new(HashMap::new());
}

fn normalize(input: &str) -> Rc<Text> {
    TEXT_CACHE.with(|entries| {
        let mut entries = entries.borrow_mut();
        if let Some(text) = entries.get(input) {
            return Rc::clone(text);
        }
        let text = Rc::new(normalize_uncached(input));
        // Provider lists repeat titles between queries; bound both entry count and key length.
        if input.len() <= 4096 {
            if entries.len() >= 512 {
                entries.clear();
            }
            entries.insert(input.into(), Rc::clone(&text));
        }
        text
    })
}

fn normalize_uncached(input: &str) -> Text {
    let mut text = clean(input);
    loop {
        let previous = text.clone();
        text = LABELS.0.replace(&text, "").into_owned();
        text = LABELS
            .1
            .replace(&text, "")
            .trim_matches(js_space)
            .to_owned();
        if text == previous {
            break;
        }
    }
    let lower = text.to_lowercase();
    let accented = NON_TEXT.replace_all(&lower, " ").trim().to_owned();
    let folded: String = accented
        .nfd()
        .filter(|c| !('\u{0300}'..='\u{036F}').contains(c))
        .map(|c| if c == 'đ' { 'd' } else { c })
        .collect();
    let tokens = folded
        .split(' ')
        .filter(|t| t.encode_utf16().count() >= 3 || digits(t))
        .map(str::to_owned)
        .collect();
    Text {
        accented,
        folded,
        tokens,
    }
}

fn prefix(text: &str, query: &str) -> bool {
    !query.is_empty()
        && text
            .strip_prefix(query)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with(' '))
}

fn phrase(text: &str, query: &str) -> bool {
    !query.is_empty() && format!(" {text} ").contains(&format!(" {query} "))
}

fn score(title: &Value, query: &Text, alt: bool) -> u32 {
    if !truthy(title) {
        return 0;
    }
    let candidate = normalize(&js_string(title));
    if candidate.folded.is_empty() || query.folded.is_empty() {
        return 0;
    }
    let offset = if alt { 30 } else { 0 };
    let marks = query.accented != query.folded;
    if marks && candidate.accented == query.accented {
        return 1000 - offset;
    }
    if candidate.folded == query.folded {
        return 940 - offset;
    }
    if query.folded.encode_utf16().count() >= 3 || digits(&query.folded) {
        if marks && prefix(&candidate.accented, &query.accented) {
            return 850 - offset;
        }
        if prefix(&candidate.folded, &query.folded) {
            return 800 - offset;
        }
        if marks && phrase(&candidate.accented, &query.accented) {
            return 700 - offset;
        }
        if phrase(&candidate.folded, &query.folded) {
            return 650 - offset;
        }
    }
    if query.tokens.is_empty() {
        return 0;
    }
    let tokens: HashSet<_> = candidate.tokens.iter().collect();
    let matched = query.tokens.iter().filter(|t| tokens.contains(t)).count();
    let coverage = matched as f64 / query.tokens.len() as f64;
    if coverage < 0.6 {
        return 0;
    }
    (400.0 + coverage * 100.0).round() as u32 - if alt { 20 } else { 0 }
}

/// Rank titles, keep the strongest duplicate and return original item data.
pub fn rank_search_results(items: Value, query: Value, limit: f64) -> Result<Vec<Value>, String> {
    let query = normalize(&js_string(&query));
    if query.folded.is_empty() || limit <= 0.0 {
        return Ok(Vec::new());
    }
    let Some(items) = items.as_array() else {
        return Err(if items.is_null() || crate::js::is_undefined(&items) {
            format!(
                "TypeError: Cannot read properties of {} (reading 'forEach')",
                if items.is_null() { "null" } else { "undefined" }
            )
        } else {
            "TypeError: items.forEach is not a function".into()
        });
    };
    let mut by_id: HashMap<String, (usize, u32)> = HashMap::new();
    for (index, item) in items.iter().enumerate() {
        if item.is_null() || crate::js::is_undefined(item) {
            return Err(format!(
                "TypeError: Cannot read properties of {} (reading 'title')",
                if item.is_null() { "null" } else { "undefined" }
            ));
        }
        let score =
            score(&item["title"], &query, false).max(score(&item["titleAlt"], &query, true));
        if score == 0 {
            continue;
        }
        let id = clean(&js_string(&item["id"])).to_lowercase();
        if id.is_empty() {
            continue;
        }
        if by_id.get(&id).is_none_or(|(_, current)| score > *current) {
            by_id.insert(id, (index, score));
        }
    }
    let mut ranked: Vec<_> = by_id.into_values().collect();
    ranked.sort_unstable_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    // JS slice converts NaN to 0 and positive fractions to their integer part.
    ranked.truncate(if limit.is_nan() { 0 } else { limit as usize });
    Ok(ranked
        .into_iter()
        .map(|(index, _)| items[index].clone())
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn rank(items: Value, query: &str, limit: f64) -> Vec<Value> {
        rank_search_results(items, json!(query), limit).unwrap()
    }

    #[test]
    fn accents_alternates_labels_and_extra_fields() {
        let items = json!([
            {"id":"plain", "title":"Co Dau", "source":"anime47", "rating":9},
            {"id":"accent", "title":"Có Dấu [Vietsub] - HD", "titleAlt":"Other"}
        ]);
        let result = rank(items.clone(), "có dấu", 10.0);
        assert_eq!(result, vec![items[1].clone(), items[0].clone()]);
        assert_eq!(rank(items.clone(), "other", 10.0), vec![items[1].clone()]);
        assert_eq!(
            rank(
                json!([{"id":"d", "title":"Đấu La Đại Lục"}]),
                "dau la",
                10.0
            )
            .len(),
            1
        );
    }

    #[test]
    fn duplicates_stable_ties_and_fractional_limits() {
        let items = json!([
            {"id":" SAME ", "title":"One Piece Special"},
            {"id":"same", "title":"One Piece"},
            {"id":"next", "title":"One Piece Movie"},
            {"id":"last", "title":"One Piece More"}
        ]);
        assert_eq!(
            rank(items.clone(), "one piece", 10.0),
            vec![items[1].clone(), items[2].clone(), items[3].clone()]
        );
        assert_eq!(
            rank(items.clone(), "one piece", 1.9),
            vec![items[1].clone()]
        );
        assert!(rank(items, "one piece", f64::NAN).is_empty());
    }

    #[test]
    fn unicode_spaces_numbers_and_utf16_token_lengths() {
        assert_eq!(clean("\u{FEFF} One\u{3000} Piece \u{FEFF}"), "One Piece");
        assert_eq!(clean("a\u{0085}b"), "a\u{0085}b");
        assert_eq!(normalize("ＦＲＩＥＲＥＮ - TẬP １２").folded, "frieren");
        assert_eq!(normalize("ΣΊΣΥΦΟΣ").accented, "σίσυφος");
        assert_eq!(normalize("İstanbul").accented, "i stanbul");
        assert_eq!(normalize("𐐀a").tokens, vec!["𐐨a"]);
        assert_eq!(normalize("Bleach 2024").tokens, vec!["bleach", "2024"]);
        assert!(rank(json!([{"id":"x", "title":"Tales of Demons"}]), "of", 10.0).is_empty());
        assert_eq!(
            rank(json!([{"id":"x", "title":"Bleach 2024"}]), "2024", 10.0).len(),
            1
        );
    }

    #[test]
    fn overlapping_phrase_occurrences() {
        assert_eq!(
            rank(json!([{"id":"x", "title":"ax x x"}]), "x x", 10.0).len(),
            1
        );
    }

    #[test]
    fn token_coverage_and_original_error_paths() {
        assert_eq!(
            rank(
                json!([{"id":"x", "title":"Red Piece Blue"}]),
                "one piece red",
                10.0
            )
            .len(),
            1
        );
        assert!(
            rank(
                json!([{"id":"x", "title":"One Random Show"}]),
                "one piece red",
                10.0
            )
            .is_empty()
        );
        assert!(rank(Value::Null, "", 10.0).is_empty());
        assert!(rank(Value::Null, "one", 0.0).is_empty());
        assert_eq!(
            rank_search_results(Value::Null, json!("one"), 10.0).unwrap_err(),
            "TypeError: Cannot read properties of null (reading 'forEach')"
        );
        assert_eq!(
            rank_search_results(json!({}), json!("one"), 10.0).unwrap_err(),
            "TypeError: items.forEach is not a function"
        );
        assert_eq!(
            rank_search_results(json!([null]), json!("one"), 10.0).unwrap_err(),
            "TypeError: Cannot read properties of null (reading 'title')"
        );
    }
}
