//! Characterization wrapper around the same pure transformations as production.
#![forbid(unsafe_code)]
#[path = "../../../src/player/playlist.rs"]
mod playlist;
use serde_json::{Value, json};
use url::Url;

/// Port of the original media transform characterization boundary.
pub fn media_transform(request_json: String) -> Result<String, String> {
    let request: Value = match serde_json::from_str(&request_json) {
        Ok(Value::Object(value)) => Value::Object(value),
        _ => return Ok(json!({"error":"invalid_request"}).to_string()),
    };
    let result = match request["operation"].as_str() {
        Some("url") => match (request["url"].as_str(), request["referer"].as_str()) {
            (Some(url), Some(referer)) => json!({"value":playlist::proxy_url(url,referer)}),
            _ => json!({"error":"invalid_url_input"}),
        },
        Some("playlist") => {
            let hosts = request["hosts"]
                .as_array()
                .filter(|hosts| hosts.iter().all(Value::is_string));
            match (
                request["text"].as_str(),
                request["base"].as_str(),
                request["referer"].as_str(),
                hosts,
            ) {
                (Some(text), Some(base), Some(referer), Some(hosts)) => {
                    let validate = |wrapped: &str| -> bool {
                        Url::parse(wrapped)
                            .ok()
                            .and_then(|url| {
                                url.query_pairs()
                                    .find(|(key, _)| key == "url")
                                    .map(|(_, v)| v.into_owned())
                            })
                            .and_then(|url| Url::parse(&url).ok())
                            .and_then(|url| url.host_str().map(str::to_owned))
                            .is_some_and(|host| hosts.iter().any(|h| h.as_str() == Some(&host)))
                    };
                    match playlist::rewrite_playlist(text, base, referer, validate) {
                        Ok(value) => json!({"value":value}),
                        Err(error) => json!({"error":error}),
                    }
                }
                _ => json!({"error":"invalid_playlist_input"}),
            }
        }
        Some("unwrap") => {
            let bytes: Option<Vec<u8>> = request["bytes"].as_array().and_then(|array| {
                array
                    .iter()
                    .map(|v| {
                        v.as_f64()
                            .filter(|n| {
                                n.is_finite() && n.fract() == 0.0 && (0.0..=255.0).contains(n)
                            })
                            .map(|n| n as u8)
                    })
                    .collect()
            });
            match bytes {
                Some(bytes) => {
                    json!({"value":playlist::unwrap_png_transport_stream(&bytes).map(hex::encode)})
                }
                None => json!({"error":"invalid_bytes"}),
            }
        }
        _ => json!({"error":"invalid_operation"}),
    };
    Ok(result.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn malformed_and_out_of_range_binary_inputs_fail_closed() {
        assert_eq!(
            media_transform("not json".into()).unwrap(),
            r#"{"error":"invalid_request"}"#
        );
        assert_eq!(
            media_transform(r#"{"operation":"unwrap","bytes":[256]}"#.into()).unwrap(),
            r#"{"error":"invalid_bytes"}"#
        );
    }
    #[test]
    fn caller_policy_rejects_cross_host_playlist_key() {
        let request = json!({"operation":"playlist","text":"#EXTM3U\n#EXT-X-KEY:URI=\"https://untrusted.example/key\"","base":"https://cdn.example/index.m3u8","referer":"","hosts":["cdn.example"]});
        assert_eq!(
            media_transform(request.to_string()).unwrap(),
            r#"{"error":"Playlist references a disallowed host"}"#
        );
    }
}
