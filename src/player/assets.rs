//! Embedded browser assets with no filesystem, Node, or Electron bridge.
use super::{context::PlayerContext, policy};
use serde_json::{Value, json};
use url::Url;

pub struct Asset {
    pub mime: &'static str,
    pub bytes: &'static [u8],
}

pub fn asset(path: &str) -> Option<Asset> {
    let (mime, bytes): (&str, &[u8]) = match path.trim_start_matches('/') {
        "" | "index.html" => (
            "text/html; charset=utf-8",
            include_bytes!("assets/index.html"),
        ),
        "player.css" => (
            "text/css; charset=utf-8",
            include_bytes!("assets/player.css"),
        ),
        "player.js" => (
            "text/javascript; charset=utf-8",
            include_bytes!("assets/player.js"),
        ),
        "icons/neko.svg" => ("image/svg+xml", include_bytes!("assets/icons/neko.svg")),
        "icons/neko-32.png" => ("image/png", include_bytes!("assets/icons/neko-32.png")),
        "vendor/hls.min.js" => (
            "text/javascript; charset=utf-8",
            include_bytes!("assets/vendor/hls.min.js"),
        ),
        "vendor/hls.LICENSE" => (
            "text/plain; charset=utf-8",
            include_bytes!("assets/vendor/hls.LICENSE"),
        ),
        _ => return None,
    };
    Some(Asset { mime, bytes })
}

fn browser_url(value: &str) -> Option<Url> {
    Url::parse(value).ok().filter(|url| {
        matches!(url.scheme(), "https" | "http")
            && url.username().is_empty()
            && url.password().is_none()
    })
}

pub fn needs_provider_parent(stream: &Value) -> bool {
    stream["type"] == "iframe"
        && policy::host_matches(
            &policy::hostname_of(stream["url"].as_str().unwrap_or("")),
            &[
                "abyss.to",
                "abysscdn.com",
                "abyssplayer.com",
                "abysshost.com",
                "hydrax.net",
                "playhydrax.com",
                "googleapiscdn.com",
                "googleapis.com",
            ],
        )
}

pub fn embed_url(stream: &Value) -> String {
    if needs_provider_parent(stream)
        && let Some(referer) = stream["headers"]["Referer"].as_str().and_then(browser_url)
    {
        return referer.to_string();
    }
    stream["url"].as_str().unwrap_or("").to_owned()
}

fn strip_secrets(stream: &Value) -> Value {
    let mut public = stream.clone();
    if let Some(object) = public.as_object_mut() {
        for key in [
            "localStorageState",
            "sessionStorageState",
            "accessToken",
            "token",
            "cookies",
            "__nekoErudaSource",
        ] {
            object.remove(key);
        }
    }
    public
}

pub fn shell_config(context: &PlayerContext) -> Value {
    json!({"stream":strip_secrets(&context.stream),"embedUrl":embed_url(&context.stream)})
}

fn storage_origin(stream: &Value, frame: &Url) -> bool {
    let is_provider = policy::is_provider_host(frame.host_str().unwrap_or(""));
    let is_loopback = matches!(frame.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"));
    (is_provider || is_loopback)
        && ["Origin", "Referer"].iter().any(|name| {
            stream["headers"][name]
                .as_str()
                .and_then(browser_url)
                .is_some_and(|origin| frame.origin() == origin.origin())
        })
}

/// Run at CEF render-context creation, before provider scripts. The host must
/// execute this separately for each actual frame, never concatenate all sessions
/// into a script registered globally across unrelated origins.
pub fn initialization_script(
    context: &PlayerContext,
    frame_url: &str,
    is_main_frame: bool,
) -> Result<Option<String>, String> {
    let frame = Url::parse(frame_url).map_err(|_| "player_frame: invalid frame URL")?;
    if is_main_frame
        && frame.scheme() == "nekostream-app"
        && frame.host_str() == Some("player")
        && frame.username().is_empty()
        && frame.password().is_none()
        && frame.port().is_none()
    {
        return Ok(Some(format!(
            "window.__nekoConfig={};",
            shell_config(context)
        )));
    }
    let Some(frame) = browser_url(frame_url) else {
        return Ok(None);
    };
    let payload_hosts: Vec<_> = [
        context.stream["url"].as_str().unwrap_or(""),
        context.stream["headers"]["Referer"].as_str().unwrap_or(""),
        context.stream["headers"]["Origin"].as_str().unwrap_or(""),
    ]
    .into_iter()
    .map(policy::hostname_of)
    .filter(|host| !host.is_empty())
    .collect();
    if !policy::is_playback_host(frame.host_str().unwrap_or(""), &payload_hosts) {
        return Ok(None);
    }
    let mut scoped = strip_secrets(&context.stream);
    if storage_origin(&context.stream, &frame) {
        for key in ["localStorageState", "sessionStorageState"] {
            let mut storage = serde_json::Map::new();
            for session in &context.sessions {
                if let Some(values) = session[key].as_object() {
                    storage.extend(
                        values
                            .iter()
                            .filter(|(_, value)| value.is_string())
                            .map(|(key, value)| (key.clone(), value.clone())),
                    );
                }
            }
            if let Some(values) = context.stream[key].as_object() {
                storage.extend(
                    values
                        .iter()
                        .filter(|(_, value)| value.is_string())
                        .map(|(key, value)| (key.clone(), value.clone())),
                );
            }
            scoped[key] = Value::Object(storage);
        }
    }
    let bootstrap = needs_provider_parent(&context.stream)
        && browser_url(&embed_url(&context.stream)).is_some_and(|parent| {
            parent.origin() == frame.origin() && parent.path() == frame.path()
        });
    let source = serde_json::to_string(&scoped).map_err(|_| "player_frame: invalid source")?;
    let prefix = format!("(()=>{{const __streamInfo={source};const __nekoBootstrap={bootstrap};");
    Ok(Some(format!(
        "{prefix}\n{}\n{}\n}})();",
        include_str!("assets/frame.js"),
        include_str!("assets/frame-events.js"),
    )))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn neutral_player_copy() {
        let html = std::str::from_utf8(asset("index.html").unwrap().bytes).unwrap();
        let js = std::str::from_utf8(asset("player.js").unwrap().bytes).unwrap();
        assert!(html.contains("Esc để quay lại"));
        assert!(js.contains("Nguồn phát gặp lỗi. Thử kết nối lại hoặc chọn máy chủ khác."));
        assert!(!html.contains("CLI"));
        assert!(!js.contains("CLI"));
    }

    #[test]
    fn hls_quality_preference_is_optional_and_independent_of_provider_metadata() {
        let mut stream =
            json!({"type":"hls", "url":"https://example.org/playlist.m3u8", "quality":"HD"});
        for preference in [None, Some("720p"), Some("auto")] {
            if let Some(value) = preference {
                stream["requestedQuality"] = json!(value);
            }
            let context = PlayerContext::new(&stream, None, Path::new("data"), false).unwrap();
            let config = shell_config(&context);
            assert_eq!(config["stream"]["requestedQuality"].as_str(), preference);
            assert_eq!(config["stream"]["quality"], "HD");
        }
    }

    #[test]
    fn iframe_bootstrap_keeps_provider_parent_without_exposing_session_to_cdn() {
        let context = PlayerContext::new(
            &json!({"url":"https://abyss.to/embed","type":"iframe","provider":"anime47","headers":{"Origin":"https://anime47.best","Referer":"https://anime47.best/watch/1"},"sessionStorageState":{"access_token":"private-jwt-marker"}}),
            Some(json!({"cookies":[],"localStorageState":{"refresh_token":"private-refresh-marker"}})),
            Path::new("data"), false,
        ).unwrap();
        assert_eq!(embed_url(&context.stream), "https://anime47.best/watch/1");
        let provider = initialization_script(&context, "https://anime47.best/watch/1", false)
            .unwrap()
            .unwrap();
        assert!(provider.contains("private-jwt-marker"));
        assert!(provider.contains("private-refresh-marker"));
        assert!(provider.contains("__nekoBootstrap=true"));
        let cdn = initialization_script(&context, "https://abyss.to/embed", false)
            .unwrap()
            .unwrap();
        assert!(!cdn.contains("private-jwt-marker"));
        assert!(!cdn.contains("private-refresh-marker"));
        assert!(
            !shell_config(&context)
                .to_string()
                .contains("private-jwt-marker")
        );
        assert!(
            initialization_script(&context, "nekostream-app://player/index.html", true)
                .unwrap()
                .unwrap()
                .contains("window.__nekoConfig=")
        );
        assert!(
            initialization_script(&context, "https://evil.example/?anime47", false)
                .unwrap()
                .is_none()
        );
        assert!(asset("../private").is_none());
    }
}
