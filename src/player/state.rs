//! Commands accepted only from the local player shell, never provider frames.
use serde::{Deserialize, Serialize};

pub const SHELL_ORIGIN: &str = "nekostream-app://player";

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(tag = "command", rename_all = "kebab-case", deny_unknown_fields)]
pub enum WindowCommand {
    Fullscreen,
    Escape,
    WindowState,
    Close,
    Retry,
}

pub fn window_title(stream: &serde_json::Value) -> String {
    let clean = |value: Option<&str>| {
        value
            .unwrap_or_default()
            .trim()
            .chars()
            .filter(|character| !character.is_control())
            .take(72)
            .collect::<String>()
    };
    let title = clean(stream["title"].as_str());
    let title = if title.is_empty() {
        "NekoStream"
    } else {
        &title
    };
    let episode = clean(stream["episodeTitle"].as_str());
    let provider = match stream["provider"].as_str() {
        Some("anime47") => "Anime47",
        Some("animevietsub") => "AnimeVietsub",
        Some("animetvn") => "AnimeTVN",
        _ => "",
    };
    let mut parts = vec![title.to_owned()];
    if !episode.is_empty() {
        parts.push(episode);
    }
    if !provider.is_empty() {
        parts.push(provider.to_owned());
    }
    parts.join(" · ").chars().take(160).collect()
}

impl WindowCommand {
    pub fn from_shell(message: &str, frame_url: &str, is_main_frame: bool) -> Result<Self, String> {
        let trusted = url::Url::parse(frame_url).is_ok_and(|url| {
            url.scheme() == "nekostream-app"
                && url.host_str() == Some("player")
                && url.username().is_empty()
                && url.password().is_none()
                && url.port().is_none()
        });
        if !is_main_frame || !trusted || message.len() > 256 {
            return Err("player_ipc: untrusted window command".into());
        }
        // Serde ignores fields alongside internally tagged unit variants. Check
        // the envelope separately so a future command cannot smuggle options.
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Envelope {
            command: String,
        }
        let envelope: Envelope = serde_json::from_str(message)
            .map_err(|_| "player_ipc: invalid window command".to_string())?;
        if envelope.command.is_empty() {
            return Err("player_ipc: invalid window command".into());
        }
        serde_json::from_str(message).map_err(|_| "player_ipc: invalid window command".into())
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum PlayerState {
    Loading,
    Playing,
    Error { code: String, retryable: bool },
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn remote_frames_and_extra_privileges_cannot_control_native_window() {
        let close = r#"{"command":"close"}"#;
        assert_eq!(
            WindowCommand::from_shell(close, SHELL_ORIGIN, true).unwrap(),
            WindowCommand::Close
        );
        for origin in [
            "https://abyss.to",
            "nekostream-app://player.attacker",
            "https://player",
            "nekostream-app://user@player",
        ] {
            assert!(WindowCommand::from_shell(close, origin, true).is_err());
        }
        assert!(WindowCommand::from_shell(close, SHELL_ORIGIN, false).is_err());
        assert!(
            WindowCommand::from_shell(
                r#"{"command":"close","shell":"anything"}"#,
                SHELL_ORIGIN,
                true
            )
            .is_err()
        );
        assert!(WindowCommand::from_shell(r#"{"command":"update"}"#, SHELL_ORIGIN, true).is_err());
        for (name, command) in [
            ("fullscreen", WindowCommand::Fullscreen),
            ("escape", WindowCommand::Escape),
            ("window-state", WindowCommand::WindowState),
        ] {
            let message = format!(r#"{{"command":"{name}"}}"#);
            assert_eq!(
                WindowCommand::from_shell(&message, SHELL_ORIGIN, true).unwrap(),
                command
            );
            assert!(WindowCommand::from_shell(&message, SHELL_ORIGIN, false).is_err());
            assert!(WindowCommand::from_shell(&message, "https://anime47.best", true).is_err());
        }
    }

    #[test]
    fn native_title_keeps_playback_context_on_one_line() {
        assert_eq!(
            window_title(&serde_json::json!({
                "title": "Dược Sư Tự Sự 3",
                "episodeTitle": "Tập 07",
                "provider": "animevietsub"
            })),
            "Dược Sư Tự Sự 3 · Tập 07 · AnimeVietsub"
        );
        assert_eq!(window_title(&serde_json::json!({})), "NekoStream");
        assert_eq!(
            window_title(
                &serde_json::json!({"title":"Anime", "episodeTitle":"Tập 2", "provider":"animetvn"})
            ),
            "Anime · Tập 2 · AnimeTVN"
        );
        assert!(!window_title(&serde_json::json!({"title":"Bad\nTitle"})).contains('\n'));
    }
}
