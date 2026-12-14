//! Best-effort Discord presence. IPC runs on one bounded background worker.
use discord_rich_presence::{DiscordIpc, DiscordIpcClient, activity};
use std::sync::mpsc::{self, SyncSender};

#[derive(Clone)]
pub struct Presence {
    sender: Option<SyncSender<Update>>,
}
enum Update {
    Set {
        details: String,
        state: String,
        image: String,
        image_text: String,
    },
    Clear,
}

pub fn clean_text(value: &str, fallback: &str) -> String {
    let collapsed = value.split_whitespace().collect::<Vec<_>>().join(" ");
    let value = if collapsed.is_empty() {
        fallback
    } else {
        &collapsed
    };
    if value.encode_utf16().count() <= 120 {
        return value.to_owned();
    }
    let mut length = 0;
    let mut output = String::new();
    for ch in value.chars() {
        if length + ch.len_utf16() > 119 {
            return format!("{}…", output.trim_end());
        }
        output.push(ch);
        length += ch.len_utf16();
    }
    output
}

impl Presence {
    pub fn new(enabled: bool) -> Self {
        if !enabled {
            return Self { sender: None };
        }
        let (sender, receiver) = mpsc::sync_channel(8);
        let spawned = std::thread::Builder::new()
            .name("nekostream-presence".into())
            .spawn(move || {
                let mut client = DiscordIpcClient::new("1490936797541437440");
                let mut connected = false;
                while let Ok(mut update) = receiver.recv() {
                    // Only the latest activity is useful after a slow IPC attempt.
                    while let Ok(newer) = receiver.try_recv() {
                        update = newer;
                    }
                    if !connected {
                        connected = client.connect().is_ok();
                    }
                    if !connected {
                        continue;
                    }
                    let result = match update {
                        Update::Set {
                            details,
                            state,
                            image,
                            image_text,
                        } => client.set_activity(
                            activity::Activity::new()
                                .details(details)
                                .state(state)
                                .assets(
                                    activity::Assets::new()
                                        .large_image(image)
                                        .large_text(image_text),
                                )
                                .buttons(vec![
                                    activity::Button::new(
                                        "NekoStream",
                                        "https://github.com/nekoo-moe/NekoStream-CLI/releases/latest",
                                    ),
                                    activity::Button::new(
                                        "Discord",
                                        "https://discord.gg/Y2kq2y26pZ",
                                    ),
                                ]),
                        ),
                        Update::Clear => client.clear_activity(),
                    };
                    if result.is_err() {
                        let _ = client.close();
                        connected = false;
                    }
                }
                if connected {
                    let _ = client.clear_activity();
                    let _ = client.close();
                }
            });
        Self {
            sender: spawned.ok().map(|_| sender),
        }
    }
    pub fn browsing(&self, details: &str, provider: &str) {
        self.set(
            details,
            &format!("{} - CLI", provider.to_uppercase()),
            None,
            None,
        )
    }
    pub fn desktop_browsing(&self, provider: &str) {
        self.set(
            "Đang duyệt anime",
            &format!("{} - Desktop", provider.to_uppercase()),
            None,
            None,
        )
    }
    pub fn watching(&self, title: &str, episode: &str, provider: &str, image: Option<&str>) {
        self.set(
            title,
            &format!("{episode} - {}", provider.to_uppercase()),
            image,
            Some(title),
        )
    }
    fn set(&self, details: &str, state: &str, image: Option<&str>, image_text: Option<&str>) {
        if let Some(sender) = &self.sender {
            let _ = sender.try_send(Update::Set {
                details: clean_text(details, "Đang duyệt NekoStream"),
                state: clean_text(state, "CLI"),
                image: image
                    .map(str::to_owned)
                    .or_else(|| std::env::var("NEKOSTREAM_RPC_IMAGE_KEY").ok())
                    .unwrap_or_else(|| "nekostream".into()),
                image_text: clean_text(image_text.unwrap_or("NekoStream"), "NekoStream"),
            });
        }
    }
    pub fn clear(&self) {
        if let Some(sender) = &self.sender {
            let _ = sender.try_send(Update::Clear);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn discord_text_limit_handles_unicode_without_cutting_characters() {
        assert_eq!(clean_text("  a\n b  ", "fallback"), "a b");
        assert_eq!(clean_text("  ", "fallback"), "fallback");
        let text = clean_text(&"😺".repeat(80), "fallback");
        assert!(text.encode_utf16().count() <= 120);
        assert!(text.ends_with('…'));
        let disabled = Presence::new(false);
        disabled.browsing("test", "animevietsub");
        disabled.clear();
    }

    #[test]
    fn desktop_browsing_and_watching_share_the_same_rpc_channel() {
        let (sender, receiver) = mpsc::sync_channel(4);
        let presence = Presence {
            sender: Some(sender),
        };
        presence.desktop_browsing("animehay");
        presence.watching("Phim", "Tập 1.5", "animehay", None);
        presence.desktop_browsing("animehay");
        for expected in [
            "ANIMEHAY - Desktop",
            "Tập 1.5 - ANIMEHAY",
            "ANIMEHAY - Desktop",
        ] {
            assert!(matches!(receiver.try_recv(), Ok(Update::Set{state, ..}) if state == expected));
        }
    }
}
