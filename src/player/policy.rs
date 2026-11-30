//! Origin and media-envelope policy shared by the native player adapters.
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use url::Url;

use super::adblock::is_intrusive_ad_host;

pub const PROVIDER_LABELS: &[&str] = &["animevietsub", "anime47", "animehay", "animetvn"];
pub const STREAM_HOSTS: &[&str] = &[
    "abyss.to",
    "abysscdn.com",
    "abyssplayer.com",
    "abysshost.com",
    "abysscss.com",
    "hydrax.net",
    "playhydrax.com",
    "short.ink",
    "iamcdn.net",
    "googleapiscdn.com",
    "googleapis.com",
    "gstatic.com",
    "pl.vlogphim.net",
    "nonprofitimgs.asia",
    "animevui.com",
    "vipah06.xyz",
    "ahay.stream",
    "localhost",
    "127.0.0.1",
];

pub fn hostname_of(input: &str) -> String {
    Url::parse(input)
        .ok()
        .and_then(|url| url.host_str().map(str::to_lowercase))
        .unwrap_or_default()
}

pub fn is_anime47_api_url(input: &str) -> bool {
    Url::parse(input).is_ok_and(|url| {
        url.scheme() == "https"
            && url.host_str() == Some("animevui.com")
            && url.path().starts_with("/api/")
            && url.username().is_empty()
            && url.password().is_none()
            && url.port().is_none()
    })
}

pub fn host_matches<S: AsRef<str>>(hostname: &str, hosts: &[S]) -> bool {
    let lower = hostname.to_lowercase();
    !lower.is_empty()
        && hosts
            .iter()
            .any(|host| lower == host.as_ref() || lower.ends_with(&format!(".{}", host.as_ref())))
}

pub fn is_provider_host(hostname: &str) -> bool {
    let lower = hostname.to_lowercase();
    crate::domains::matches_provider(&lower, "animehay")
        || crate::domains::matches_provider(&lower, "animetvn")
        || lower
            .rsplit('.')
            .nth(1)
            .is_some_and(|label| label != "animetvn" && PROVIDER_LABELS.contains(&label))
}

pub fn is_stream_host(hostname: &str) -> bool {
    host_matches(hostname, STREAM_HOSTS)
}

pub fn is_playback_host(hostname: &str, payload_hosts: &[String]) -> bool {
    is_provider_host(hostname)
        || is_stream_host(hostname)
        || payload_hosts.contains(&hostname.to_lowercase())
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct MediaProxyTarget {
    pub url: String,
    pub referer: String,
}

fn has_control(input: &str) -> bool {
    input.contains(['\r', '\n', '\0'])
}

pub fn parse_media_proxy_url(input: &str) -> Option<MediaProxyTarget> {
    let proxy = Url::parse(input).ok()?;
    if proxy.scheme() != "nekostream-media"
        || proxy.host_str() != Some("proxy")
        || !proxy.username().is_empty()
        || proxy.password().is_some()
        || proxy.port().is_some()
        || proxy.fragment().is_some()
        || !matches!(proxy.path(), "" | "/")
    {
        return None;
    }
    let mut targets = Vec::new();
    let mut referers = Vec::new();
    for (name, value) in proxy.query_pairs() {
        match name.as_ref() {
            "url" => targets.push(value.into_owned()),
            "referer" => referers.push(value.into_owned()),
            _ => return None,
        }
    }
    if targets.len() != 1 || referers.len() > 1 {
        return None;
    }
    let source = &targets[0];
    if has_control(source) {
        return None;
    }
    let target = Url::parse(source).ok()?;
    let host = target.host_str()?.to_lowercase();
    if !matches!(target.scheme(), "http" | "https")
        || !target.username().is_empty()
        || target.password().is_some()
        || !is_playback_host(&host, &[])
        || is_intrusive_ad_host(&host)
        || matches!(host.as_str(), "localhost" | "127.0.0.1" | "[::1]")
    {
        return None;
    }
    let referer = referers.pop().unwrap_or_default();
    if !referer.is_empty() {
        if has_control(&referer) {
            return None;
        }
        let parsed = Url::parse(&referer).ok()?;
        if !matches!(parsed.scheme(), "http" | "https")
            || !parsed.username().is_empty()
            || parsed.password().is_some()
        {
            return None;
        }
    }
    Some(MediaProxyTarget {
        url: target.to_string(),
        referer,
    })
}

/// Node's base64 input decoder accepts both alphabets and ignores non-alphabet
/// bytes, after truncating each UTF-16 unit to a byte. Padding ends the input.
fn decode_base64(encoded: &str) -> Vec<u8> {
    let mut output = Vec::with_capacity(encoded.len() * 3 / 4);
    let mut bits = 0_u32;
    let mut count = 0;
    for unit in encoded.encode_utf16() {
        let byte = unit as u8;
        let value = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            b'=' => break,
            _ => continue,
        };
        bits = (bits << 6) | u32::from(value);
        count += 6;
        if count >= 8 {
            count -= 8;
            output.push((bits >> count) as u8);
        }
    }
    output
}

fn position_message(message: &str, text: &str, byte: usize) -> String {
    let prefix = &text[..byte.min(text.len())];
    let position = prefix.encode_utf16().count();
    let line = prefix.bytes().filter(|b| *b == b'\n').count() + 1;
    let column = prefix
        .rsplit('\n')
        .next()
        .unwrap_or_default()
        .encode_utf16()
        .count()
        + 1;
    format!("{message} in JSON at position {position} (line {line} column {column})")
}

fn json_error(text: &str, error: &serde_json::Error) -> String {
    let trimmed = text.trim_matches([' ', '\t', '\n', '\r']);
    if trimmed.is_empty() {
        return "Unexpected end of JSON input".into();
    }
    let first = trimmed.chars().next().unwrap_or_default();
    if error.is_eof() {
        let object = trimmed.starts_with('{');
        if object && (trimmed.ends_with('{') || trimmed.ends_with(',')) {
            return position_message(
                if trimmed.ends_with(',') {
                    "Expected double-quoted property name"
                } else {
                    "Expected property name or '}'"
                },
                text,
                text.len(),
            );
        }
        return "Unexpected end of JSON input".into();
    }
    // Match the offending character while parsing JSON's three literal tokens.
    let literal = match first {
        'n' => Some("null"),
        't' => Some("true"),
        'f' => Some("false"),
        _ => None,
    };
    let token = if let Some(literal) = literal {
        trimmed
            .chars()
            .zip(literal.chars())
            .find(|(a, b)| a != b)
            .map(|(a, _)| a)
            .unwrap_or(first)
    } else {
        first
    };
    let units: Vec<_> = text.encode_utf16().collect();
    let snippet = if units.len() > 20 {
        format!("\"{}\"...", String::from_utf16_lossy(&units[..10]))
    } else {
        format!("\"{text}\"")
    };
    format!("Unexpected token '{token}', {snippet} is not valid JSON")
}

fn string_entries(value: Option<&Value>) -> Map<String, Value> {
    match value {
        Some(Value::Object(map)) => map
            .iter()
            .filter(|(_, value)| value.is_string())
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect(),
        Some(Value::Array(values)) => values
            .iter()
            .enumerate()
            .filter(|(_, v)| v.is_string())
            .map(|(i, v)| (i.to_string(), v.clone()))
            .collect(),
        _ => Map::new(),
    }
}

pub fn parse_stream_payload(encoded: &str) -> Result<Value, String> {
    let decoded = decode_base64(encoded);
    let text = String::from_utf8_lossy(&decoded);
    let mut parsed: Value = serde_json::from_str(&text).map_err(|error| {
        format!(
            "Stream payload is not valid base64 JSON: {}",
            json_error(&text, &error)
        )
    })?;
    let object = parsed
        .as_object_mut()
        .ok_or("Stream payload must be a JSON object")?;
    let url = object
        .get("url")
        .and_then(Value::as_str)
        .ok_or("Stream payload is missing an http(s) url")?;
    let is_http = url
        .get(..7)
        .is_some_and(|s| s.eq_ignore_ascii_case("http://"))
        || url
            .get(..8)
            .is_some_and(|s| s.eq_ignore_ascii_case("https://"));
    if !is_http && parse_media_proxy_url(url).is_none() {
        return Err("Stream payload is missing an http(s) url".into());
    }
    if object.get("type").and_then(Value::as_str) == Some("iframe") && !is_http {
        return Err("Iframe stream payload must use an http(s) url".into());
    }
    let mut headers = Map::new();
    for name in ["Referer", "Origin", "User-Agent"] {
        if let Some(value) = object
            .get("headers")
            .and_then(|headers| headers.get(name))
            .and_then(Value::as_str)
            && !value.is_empty()
            && !has_control(value)
        {
            headers.insert(name.into(), Value::String(value.into()));
        }
    }
    let local = string_entries(object.get("localStorageState"));
    let session = string_entries(object.get("sessionStorageState"));
    object.insert("headers".into(), Value::Object(headers));
    object.insert("localStorageState".into(), Value::Object(local));
    object.insert("sessionStorageState".into(), Value::Object(session));
    Ok(parsed)
}

/// Exact origins carried by this playback, never substring matches on URLs.
pub fn playback_hosts(stream: &Value) -> Vec<String> {
    [
        stream["url"].as_str(),
        stream["headers"]["Referer"].as_str(),
        stream["headers"]["Origin"].as_str(),
    ]
    .into_iter()
    .flatten()
    .map(hostname_of)
    .filter(|host| !host.is_empty())
    .collect()
}

fn configured_origin(stream: &Value) -> Option<Url> {
    stream["headers"]["Origin"]
        .as_str()
        .or_else(|| stream["headers"]["Referer"].as_str())
        .and_then(|value| Url::parse(value).ok())
}

/// Storage restore happens in a frame only at its configured provider origin.
/// A synthetic loopback provider is allowed only at that exact origin/port.
pub fn storage_origin_allowed(input: &str, stream: &Value) -> bool {
    let Some(provider) = configured_origin(stream) else {
        return false;
    };
    let Ok(target) = Url::parse(input) else {
        return false;
    };
    matches!(target.scheme(), "http" | "https")
        && target.origin() == provider.origin()
        && target.username().is_empty()
        && target.password().is_none()
}

/// Request modifications contain only the three playback headers and a scoped
/// Anime47 bearer. Redirects call this again for the new URL; credentials from
/// the preceding request must be removed before applying this result.
pub fn request_headers(input: &str, stream: &Value) -> std::collections::BTreeMap<String, String> {
    let mut result = std::collections::BTreeMap::new();
    let host = hostname_of(input);
    if is_playback_host(&host, &playback_hosts(stream)) {
        for name in ["Referer", "Origin"] {
            if let Some(value) = stream["headers"][name]
                .as_str()
                .filter(|value| !value.is_empty() && !has_control(value))
            {
                result.insert(name.into(), value.into());
            }
        }
    }
    if let Some(value) = stream["headers"]["User-Agent"]
        .as_str()
        .filter(|value| !value.is_empty() && !has_control(value))
    {
        result.insert("User-Agent".into(), value.into());
    }
    if stream["provider"] == "anime47"
        && (is_anime47_api_url(input) || storage_origin_allowed(input, stream))
    {
        let token = stream["sessionStorageState"]["access_token"]
            .as_str()
            .or_else(|| {
                ["access_token", "token", "auth_token", "authToken"]
                    .iter()
                    .find_map(|key| stream["localStorageState"][*key].as_str())
            });
        if let Some(token) = token.filter(|token| !token.is_empty() && !has_control(token)) {
            result.insert("Authorization".into(), format!("Bearer {token}"));
        }
    }
    result
}

/// Only the playback window's trusted local shell can receive native commands.
pub fn trusted_shell_url(input: &str) -> bool {
    Url::parse(input).is_ok_and(|url| {
        url.scheme() == "nekostream-app"
            && url.host_str() == Some("player")
            && url.username().is_empty()
            && url.password().is_none()
            && url.port().is_none()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn animetvn_provider_identity_and_storage_remain_origin_scoped() {
        for host in ["animetvn.gay", "www.animetvn.gay"] {
            assert!(is_provider_host(host));
        }
        for host in [
            "animetvn.com",
            "animetvn.gay.attacker.example",
            "notanimetvn.gay",
        ] {
            assert!(!is_provider_host(host));
        }
        let stream = serde_json::json!({"provider":"animetvn","url":"https://abyss.to/embed/x","headers":{"Origin":"https://animetvn.gay","Referer":"https://animetvn.gay/xem-phim/e1.html"},"localStorageState":{"access_token":"private-marker"}});
        assert!(storage_origin_allowed(
            "https://animetvn.gay/xem-phim/e1.html",
            &stream
        ));
        for url in [
            "http://animetvn.gay/xem-phim/e1.html",
            "https://animetvn.gay:8443/xem-phim/e1.html",
            "https://www.animetvn.gay/xem-phim/e1.html",
            "https://animetvn.gay.attacker.example/xem-phim/e1.html",
            "https://abyss.to/embed/x",
        ] {
            assert!(!storage_origin_allowed(url, &stream));
            assert!(!request_headers(url, &stream).contains_key("Authorization"));
            assert!(!request_headers(url, &stream).contains_key("Cookie"));
        }
        assert!(
            !request_headers("https://animetvn.gay/xem-phim/e1.html", &stream)
                .contains_key("Authorization")
        );
    }
    #[test]
    fn proxy_is_host_bounded_and_keeps_signed_query() {
        let valid = "nekostream-media://proxy?url=https%3A%2F%2Fcdn2.nonprofitimgs.asia%2Fv.png%3Fsig%3Da%252Fb&referer=https%3A%2F%2Fanime47.best%2Fwatch%2Fx";
        let parsed = parse_media_proxy_url(valid).unwrap();
        assert_eq!(
            parsed.url,
            "https://cdn2.nonprofitimgs.asia/v.png?sig=a%2Fb"
        );
        assert_eq!(parsed.referer, "https://anime47.best/watch/x");
        for target in [
            "http://127.0.0.1/private",
            "file:///secret",
            "https://abyss.to.attacker.example/v",
            "https://user:pass@abyss.to/v",
        ] {
            assert!(
                parse_media_proxy_url(&format!("nekostream-media://proxy?url={target}")).is_none()
            );
        }
    }
    #[test]
    fn api_credentials_have_exact_origin_and_path() {
        assert!(is_anime47_api_url("https://animevui.com/api/me"));
        for url in [
            "http://animevui.com/api/me",
            "https://animevui.com:8443/api/me",
            "https://cdn.animevui.com/api/me",
            "https://evil.example/?u=https://animevui.com/api/me",
            "https://user:pass@animevui.com/api/me",
        ] {
            assert!(!is_anime47_api_url(url));
        }
    }
    #[test]
    fn decoder_matches_node_padding_and_utf16_behavior() {
        assert_eq!(decode_base64("!!e30=!!"), b"{}");
        assert!(decode_base64("a😀b😀c").is_empty());
        assert!(parse_stream_payload("W10=").is_err());
    }
    #[test]
    fn credentials_and_storage_do_not_follow_external_frames_or_redirects() {
        let stream = serde_json::json!({"provider":"anime47","url":"https://abyss.to/embed/x","headers":{"Origin":"https://anime47.best","Referer":"https://anime47.best/watch/x"},"sessionStorageState":{"access_token":"session-secret"},"localStorageState":{"refresh_token":"refresh-secret"}});
        for url in [
            "https://anime47.best/watch/x",
            "https://animevui.com/api/user/me",
        ] {
            assert_eq!(
                request_headers(url, &stream)
                    .get("Authorization")
                    .map(String::as_str),
                Some("Bearer session-secret")
            );
        }
        for url in [
            "https://abyss.to/embed/x",
            "https://cdn.animevui.com/api/me",
            "https://anime47.best.attacker.example/watch",
            "https://animevui.com/api",
            "https://user:pass@anime47.best/watch/x",
        ] {
            assert!(!request_headers(url, &stream).contains_key("Authorization"));
            assert!(!storage_origin_allowed(url, &stream));
        }
        assert!(storage_origin_allowed(
            "https://anime47.best/watch/x",
            &stream
        ));
        let fixture = serde_json::json!({"headers":{"Origin":"http://127.0.0.1:1234"}});
        assert!(storage_origin_allowed(
            "http://127.0.0.1:1234/watch/x",
            &fixture
        ));
        assert!(!storage_origin_allowed(
            "http://127.0.0.1:5678/watch/x",
            &fixture
        ));
    }
}
