//! A small built-in policy for provider browser sessions. Filtering happens
//! before the network request; no extension installation or filter download is
//! needed on the login path.
use url::Url;

const AD_HOST_FRAGMENTS: &[&str] = &[
    "bom88",
    "bom-88",
    "bomtan",
    "in88",
    "quayhu",
    "nohu",
    "bet188",
    "188bet",
    "w88",
    "fun88",
    "m88",
    "fb88",
    "bk8",
    "cmd368",
    "letou",
    "vwin",
    "lixi88",
    "loto188",
    "kubet",
    "ku-bet",
    "thabet",
    "tha-bet",
    "ae888",
    "fi88",
    "12bet",
    "sin88",
    "vsbet",
    "five88",
    "hit.club",
    "hitclub",
    "gemwin",
    "789bet",
    "789club",
    "7zwin",
    "rikvip",
    "win79",
    "sun88",
    "sunwin",
    "tic88",
    "haywin",
    "nhatvip",
    "nhat-vip",
    "adqc.net",
    "go88",
    "b52club",
    "shbet",
    "jun88",
    "new88",
    "hi88",
    "okvip",
    "f8bet",
    "mb66",
    "ku11",
    "sv388",
    "popunder",
    "pop-under",
    "popads",
    "popcash",
    "histats.com",
    "clickadu",
    "exoclick",
    "juicyads",
    "adsterra",
    "adskeeper",
    "mgid.com",
    "ad-maven",
    "onclickads",
    "propellerads",
    "adsco.re",
    "adscore",
    "decafeligiblyhad.com",
    "morphify.net",
    "hilltopads",
    "trafficjunky",
    "zowin",
    "adnxs.com",
    "taboola.com",
    "outbrain.com",
    "analytics.ahrefs.com",
];
const PROBE_HOSTS: &[&str] = &[
    "doubleclick.net",
    "googlesyndication.com",
    "googleadservices.com",
    "adservice.google.com",
];

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Action {
    Allow,
    Block,
    /// A successful empty response avoids provider anti-adblock error overlays
    /// without fetching or executing the advertising network's script.
    EmptyProbe,
}

pub(super) fn action(raw: &str, resource_type: &str, scrape: bool) -> Action {
    let Ok(url) = Url::parse(raw) else {
        return Action::Allow;
    };
    let host = url.host_str().unwrap_or_default().to_ascii_lowercase();
    let path = url.path().to_ascii_lowercase();
    if PROBE_HOSTS
        .iter()
        .any(|domain| host == *domain || host.ends_with(&format!(".{domain}")))
    {
        return Action::EmptyProbe;
    }
    if AD_HOST_FRAGMENTS
        .iter()
        .any(|fragment| host.contains(fragment))
    {
        return Action::Block;
    }
    // CAPTCHA assets must stay available even during a scraping fallback. Do
    // not match URL query strings: an anime title or callback can contain "ads".
    let captcha = host == "challenges.cloudflare.com"
        || host == "hcaptcha.com"
        || host.ends_with(".hcaptcha.com")
        || host == "recaptcha.net"
        || host.ends_with(".recaptcha.net")
        || path.contains("captcha")
        || path.starts_with("/cdn-cgi/");
    if captcha {
        return Action::Allow;
    }
    if [
        "/quangcao/",
        "/quang-cao/",
        "/banner-ads/",
        "/ads/",
        "/adverts/",
    ]
    .iter()
    .any(|s| path.contains(s))
        || ["/ads.js", "/popunder.js", "/catfish.js", "/1s_blank.mp4"]
            .iter()
            .any(|s| path.ends_with(s))
        || path.ends_with("_news.mp4")
    {
        return Action::Block;
    }
    if scrape && matches!(resource_type, "Image" | "Font") {
        return Action::Block;
    }
    Action::Allow
}

pub(super) const SCRIPT: &str = include_str!("adblock.js");

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn blocks_ads_without_matching_anime_names_or_playback_hosts() {
        assert_eq!(
            action("https://ads.rikvip.example/ad.js", "Script", false),
            Action::Block
        );
        assert_eq!(
            action("https://provider.example/ads/banner.jpg", "Image", false),
            Action::Block
        );
        assert_eq!(
            action(
                "https://provider.example/episode/sunwin-adventure",
                "Document",
                false
            ),
            Action::Allow
        );
        assert_eq!(
            action("https://provider.example/api?title=rikvip", "XHR", false),
            Action::Allow
        );
        for url in [
            "https://abyss.to/abc",
            "https://playhydrax.com/?v=abc",
            "https://stream.googleapiscdn.com/player/abc",
            "https://storage.googleapis.com/video.mp4",
        ] {
            assert_eq!(action(url, "Document", false), Action::Allow);
            assert_eq!(action(url, "Media", true), Action::Allow);
        }
        assert_eq!(
            action(
                "https://www.google.com/recaptcha/api2/payload",
                "Image",
                true
            ),
            Action::Allow
        );
        assert_eq!(
            action("https://provider.example/captcha.png", "Image", true),
            Action::Allow
        );
        assert_eq!(
            action(
                "https://challenges.cloudflare.com/turnstile/payload",
                "Script",
                true
            ),
            Action::Allow
        );
        assert_eq!(
            action("https://provider.example/poster.jpg", "Image", false),
            Action::Allow
        );
        assert_eq!(
            action("https://provider.example/poster.jpg", "Image", true),
            Action::Block
        );
        assert_eq!(
            action(
                "https://googleads.g.doubleclick.net/pagead/ads.js",
                "Script",
                false
            ),
            Action::EmptyProbe
        );
    }
}
