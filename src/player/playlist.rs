//! Lossless HLS URI rewriting and Anime47 FE transport normalization.
//!
//! URI edits preserve unknown tags, attributes and signed query strings. A full
//! parse/write cycle would discard provider extensions and alter the recording.
use regex::Regex;
use std::sync::LazyLock;
use url::{Url, form_urlencoded};

static URI: LazyLock<Regex> = LazyLock::new(|| {
    // INFALLIBLE: a fixed, tested expression with no dynamic input.
    Regex::new(r#"URI="([^"]+)""#).expect("valid fixed URI attribute expression")
});

pub fn proxy_url(url: &str, referer: &str) -> String {
    let query = form_urlencoded::Serializer::new(String::new())
        .append_pair("url", url)
        .append_pair("referer", referer)
        .finish();
    format!("nekostream-media://proxy?{query}")
}

fn js_trim(value: &str) -> &str {
    value.trim_matches(|c: char| {
        matches!(c, '\u{9}'..='\u{d}' | '\u{20}' | '\u{a0}' | '\u{1680}'
            | '\u{2000}'..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}'
            | '\u{205f}' | '\u{3000}' | '\u{feff}')
    })
}

pub fn rewrite_playlist(
    text: &str,
    base_url: &str,
    referer: &str,
    validate: impl Fn(&str) -> bool,
) -> Result<String, String> {
    let wrap = |uri: &str| -> Result<String, String> {
        if uri.starts_with("data:") {
            return Ok(uri.to_owned());
        }
        let target = Url::parse(base_url)
            .and_then(|base| base.join(uri))
            .map_err(|_| "Invalid URL".to_owned())?;
        let wrapped = proxy_url(target.as_str(), referer);
        if !validate(&wrapped) {
            return Err("Playlist references a disallowed host".into());
        }
        Ok(wrapped)
    };
    let line_count = text.split('\n').count();
    text.split('\n')
        .enumerate()
        .map(|(index, line)| {
            let line = if index + 1 < line_count {
                line.strip_suffix('\r').unwrap_or(line)
            } else {
                line
            };
            let trimmed = js_trim(line);
            if trimmed.is_empty() {
                return Ok(line.to_owned());
            }
            if !trimmed.starts_with('#') {
                return wrap(trimmed);
            }
            let mut result = String::with_capacity(line.len());
            let mut previous = 0;
            for captures in URI.captures_iter(line) {
                if let (Some(found), Some(uri)) = (captures.get(0), captures.get(1)) {
                    result.push_str(&line[previous..found.start()]);
                    result.push_str("URI=\"");
                    result.push_str(&wrap(uri.as_str())?);
                    result.push('"');
                    previous = found.end();
                }
            }
            result.push_str(&line[previous..]);
            Ok(result)
        })
        .collect::<Result<Vec<_>, _>>()
        .map(|lines| lines.join("\n"))
}

/// Returns only the verified MPEG-TS suffix. Ordinary PNGs are untouched.
pub fn unwrap_png_transport_stream(bytes: &[u8]) -> Option<&[u8]> {
    if !bytes.starts_with(&[137, 80, 78, 71, 13, 10, 26, 10]) {
        return None;
    }
    let limit = bytes.len().min(1024 * 1024);
    let mut offset: usize = 8;
    while offset.checked_add(12)? <= limit {
        let length = u32::from_be_bytes(bytes.get(offset..offset + 4)?.try_into().ok()?) as usize;
        let end = offset.checked_add(12)?.checked_add(length)?;
        if end > limit {
            return None;
        }
        if bytes.get(offset + 4..offset + 8)? == b"IEND" {
            let remaining = bytes.len().checked_sub(end)?;
            if length != 0 || remaining < 188 * 5 || remaining % 188 != 0 {
                return None;
            }
            return bytes[end..]
                .as_chunks::<188>()
                .0
                .iter()
                .all(|packet| packet[0] == 0x47)
                .then_some(&bytes[end..]);
        }
        offset = end;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keeps_extensions_and_rejects_changed_uri_hosts() {
        let input =
            "#EXTM3U\r\n#EXT-X-PRIVATE:KEEP=yes,URI=\"key.bin?token=a+b\"\r\n../track.ts\r\n";
        let rewritten = rewrite_playlist(
            input,
            "https://cdn.example/path/index.m3u8",
            "https://anime47.best/watch",
            |_| true,
        )
        .unwrap();
        assert!(rewritten.contains("#EXT-X-PRIVATE:KEEP=yes,URI=\"nekostream-media:"));
        assert!(rewritten.contains("token%3Da%2Bb"));
        assert!(!rewritten.contains('\r'));
        assert!(rewrite_playlist(input, "https://cdn.example/index.m3u8", "", |_| false).is_err());
    }
    #[test]
    fn requires_iend_and_every_complete_packet() {
        let mut wrapped = vec![
            137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 0, 73, 69, 78, 68, 0, 0, 0, 0,
        ];
        let prefix = wrapped.len();
        wrapped.resize(prefix + 188 * 5, 0);
        for packet in wrapped[prefix..].as_chunks_mut::<188>().0 {
            packet[0] = 0x47;
        }
        assert_eq!(
            unwrap_png_transport_stream(&wrapped).map(<[u8]>::len),
            Some(188 * 5)
        );
        wrapped[prefix + 188 * 3] = 0;
        assert!(unwrap_png_transport_stream(&wrapped).is_none());
    }
}
