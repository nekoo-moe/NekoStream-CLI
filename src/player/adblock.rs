//! Provider-aware ad filtering; native engine rules supplement the frozen player policy.
pub const AD_HOST_FRAGMENTS: &[&str] = &[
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
    "gemwin",
    "789bet",
    "789club",
    "7zwin",
    "rikvip",
    "win79",
    "sun88",
    "nhatvip",
    "nhat-vip",
    "adqc.net",
    "go88",
    "b52",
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
];
pub const AD_PROBE_HOSTS: &[&str] = &[
    "doubleclick.net",
    "googleads.g.doubleclick.net",
    "googlesyndication.com",
    "googleadservices.com",
    "adservice.google.com",
];

pub fn is_intrusive_ad_host(host: &str) -> bool {
    let lower = host.to_lowercase();
    AD_HOST_FRAGMENTS
        .iter()
        .any(|fragment| lower.contains(fragment))
}

pub fn is_ad_url(url: &str) -> bool {
    let lower = url.to_lowercase();
    [
        "win79",
        "sun88",
        "nhatvip",
        "adqc.net",
        "go88",
        "b52",
        "bom88",
        "bom-88",
        "bomtan",
        "win88",
        "i9bet",
        "yo88",
        "fb88",
        "sunwin",
        "apihrx/1s_blank.mp4",
        "_news.mp4",
        "/ads",
        "doubleclick",
        "googlesyndication",
        "googleadservices",
        "adservice",
        "exoclick",
        "popads",
        "adsterra",
    ]
    .iter()
    .any(|signature| lower.contains(signature))
}

// Engine objects are intentionally thread-local: adblock-rust does not mark
// Engine Send/Sync. CEF IO callbacks share rules without an unsafe wrapper.
thread_local! {
    static ENGINE: adblock::Engine = {
        let mut filters = adblock::FilterSet::new(false);
        filters.add_filter_list("||adnxs.com^\n||taboola.com^\n||outbrain.com^\n||analytics.ahrefs.com^".into(), adblock::lists::ParseOptions::default());
        adblock::Engine::new_with_filter_set(filters)
    };
}

/// First-party probes are preserved to avoid blocking a provider's player
/// bootstrap. Intrusive/gambling requests always remain blocked.
pub fn should_block(
    url: &str,
    referrer: &str,
    initiator: &str,
    top_level_url: &str,
    resource_type: &str,
) -> bool {
    use super::policy::{host_matches, hostname_of, is_anime47_api_url, is_provider_host};
    let host = hostname_of(url);
    let advertising = is_anime47_api_url(url)
        && url::Url::parse(url).is_ok_and(|parsed| {
            parsed.path() == "/api/advertising" || parsed.path().starts_with("/api/advertising/")
        });
    let lower = url.to_lowercase();
    if advertising
        || is_intrusive_ad_host(&host)
        || (lower.contains("banner")
            && ["casino", "tai-xiu", "keo-nha-cai"]
                .iter()
                .any(|s| lower.contains(s)))
    {
        return true;
    }
    if [referrer, initiator, top_level_url, url]
        .iter()
        .any(|source| is_provider_host(&hostname_of(source)))
    {
        return false;
    }
    if url.contains("devtools-warning") || host_matches(&host, AD_PROBE_HOSTS) {
        return true;
    }
    let source = if !initiator.is_empty() {
        initiator
    } else if !referrer.is_empty() {
        referrer
    } else {
        top_level_url
    };
    adblock::request::Request::new(url, source, resource_type, "GET")
        .ok()
        .is_some_and(|request| {
            ENGINE.with(|engine| engine.check_network_request(&request).should_block())
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn probe_and_media_exceptions_do_not_allow_gambling() {
        assert!(!should_block(
            "https://googleads.g.doubleclick.net/pagead/ads.js",
            "https://animevietsub.zone/phim/x",
            "",
            "https://animevietsub.zone",
            "script"
        ));
        assert!(should_block(
            "https://googleads.g.doubleclick.net/pagead/ads.js",
            "https://abyss.to/embed/x",
            "",
            "https://abyss.to",
            "script"
        ));
        assert!(should_block(
            "https://popads.net/ad.js",
            "https://animevietsub.zone",
            "",
            "https://animevietsub.zone",
            "script"
        ));
        for media in [
            "https://abyss.to/embed/x",
            "https://storage.googleapiscdn.com/video.mp4",
            "https://cdn2.nonprofitimgs.asia/segment.png",
            "https://challenges.cloudflare.com/cdn-cgi/challenge",
        ] {
            assert!(!should_block(
                media,
                "https://anime47.best",
                "",
                "https://anime47.best",
                "media"
            ));
        }
    }
    #[test]
    fn native_engine_blocks_known_ad_network_without_substring_url_policy() {
        assert!(should_block(
            "https://cdn.adnxs.com/script.js",
            "https://abyss.to",
            "",
            "https://abyss.to",
            "script"
        ));
        assert!(!should_block(
            "https://abyss.to/watch?title=adnxs.com",
            "https://abyss.to",
            "",
            "https://abyss.to",
            "script"
        ));
    }
}
