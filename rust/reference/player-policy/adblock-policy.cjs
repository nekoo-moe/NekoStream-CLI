"use strict";
/**
 * Centralized Ad Blocking Policies and Host Allow/Block Lists
 *
 * Ad-blocking rules retained by the Electron iframe player runtime.
 */
Object.defineProperty(exports, "__esModule", { value: true });
exports.AD_HIDE_CSS = exports.AD_NETWORK_HOSTS = exports.AD_PROBE_HOSTS = exports.AD_HOST_FRAGMENTS = void 0;
exports.isIntrusiveAdHost = isIntrusiveAdHost;
exports.isAdUrl = isAdUrl;
/**
 * Gambling, popunder, and intrusive ad host fragments.
 * Matched strictly against hostnames to prevent false positives on URL paths.
 */
exports.AD_HOST_FRAGMENTS = [
    'bom88',
    'bom-88',
    'bomtan',
    'in88',
    'quayhu',
    'nohu',
    'bet188',
    '188bet',
    'w88',
    'fun88',
    'm88',
    'fb88',
    'bk8',
    'cmd368',
    'letou',
    'vwin',
    'lixi88',
    'loto188',
    'kubet',
    'ku-bet',
    'thabet',
    'tha-bet',
    'ae888',
    'fi88',
    '12bet',
    'sin88',
    'vsbet',
    'five88',
    'hit.club',
    'gemwin',
    '789bet',
    '789club',
    '7zwin',
    'rikvip',
    'win79',
    'sun88',
    'nhatvip',
    'nhat-vip',
    'adqc.net',
    'go88',
    'b52',
    'b52club',
    'shbet',
    'jun88',
    'new88',
    'hi88',
    'okvip',
    'f8bet',
    'mb66',
    'ku11',
    'sv388',
    'popunder',
    'pop-under',
    'popads',
    'popcash',
    'histats.com',
    'clickadu',
    'exoclick',
    'juicyads',
    'adsterra',
    'adskeeper',
    'mgid.com',
    'ad-maven',
    'onclickads',
    'propellerads',
    'adsco.re',
    'adscore',
    'decafeligiblyhad.com',
    'morphify.net',
    'hilltopads',
    'trafficjunky'
];
/**
 * Ad probes that the provider itself fetches to detect adblockers.
 * (e.g. AnimeVietsub expects these to resolve from provider tabs to avoid anti-adblock modals).
 */
exports.AD_PROBE_HOSTS = [
    'doubleclick.net',
    'googleads.g.doubleclick.net',
    'googlesyndication.com',
    'googleadservices.com',
    'adservice.google.com'
];
/**
 * Known ad networks and telemetry endpoints to block during automated crawling.
 */
exports.AD_NETWORK_HOSTS = [
    ...exports.AD_PROBE_HOSTS,
    'adnxs.com',
    'taboola.com',
    'outbrain.com',
    'popads.net',
    'propellerads.com',
    'adsterra.com',
    'exoclick.com',
    'hilltopads.net',
    'trafficjunky.net',
    'juicyads.com',
    'analytics.ahrefs.com'
];
/**
 * Checks if a hostname belongs to an intrusive ad or gambling network.
 */
function isIntrusiveAdHost(hostname) {
    if (!hostname)
        return false;
    const lower = hostname.toLowerCase();
    return exports.AD_HOST_FRAGMENTS.some((fragment) => lower.includes(fragment));
}
/**
 * Checks if a URL matches known intrusive video/banner ad signatures.
 */
function isAdUrl(urlText) {
    if (!urlText)
        return false;
    const lower = urlText.toLowerCase();
    return (lower.includes('win79') ||
        lower.includes('sun88') ||
        lower.includes('nhatvip') ||
        lower.includes('adqc.net') ||
        lower.includes('go88') ||
        lower.includes('b52') ||
        lower.includes('bom88') ||
        lower.includes('bom-88') ||
        lower.includes('bomtan') ||
        lower.includes('win88') ||
        lower.includes('i9bet') ||
        lower.includes('yo88') ||
        lower.includes('fb88') ||
        lower.includes('sunwin') ||
        lower.includes('apihrx/1s_blank.mp4') ||
        lower.includes('_news.mp4') ||
        lower.includes('/ads') ||
        lower.includes('doubleclick') ||
        lower.includes('googlesyndication') ||
        lower.includes('googleadservices') ||
        lower.includes('adservice') ||
        lower.includes('exoclick') ||
        lower.includes('popads') ||
        lower.includes('adsterra'));
}
/**
 * CSS stylesheet injected into pages to hide ad elements and overlays.
 */
exports.AD_HIDE_CSS = `
  #pc-catfixx, .pc-catfixx, .pc_catfix_adv, .notif-300,
  [class*="catfix"], [id*="catfix"],
  [class*="float-ck"], [id*="div-banner-floating"],
  a[href*="win79"], a[href*="sun88"], a[href*="nhatvip"], a[href*="adqc"],
  a[href*="go88"], a[href*="b52"], a[href*="chinhhang"],
  img[src*="win79"], img[src*="sun88"], img[src*="nhatvip"],
  img[alt*="win79"], img[alt*="sun88"], img[title*="sun88"], img[alt*="nhatvip"],
  img[alt*="game bài"], img[title*="game bài"], img[alt*="game-bai"],
  a[href*="bom88"], a[href*="bomtan"],
  a[href*="win88"], a[href*="yo88"], a[href*="i9bet"],
  a[href*="sunwin"], a[href*="vsbet"], a[href*="five88"],
  a[href*="hit.club"], a[href*="gemwin"], a[href*="789bet"],
  a[href*="7zwin"], a[href*="rikvip"], a[href*="casino"],
  img[src*="bom88"], img[src*="bomtan"],
  img[src*="win88"], img[src*="yo88"], img[src*="i9bet"],
  img[src*="sunwin"], img[src*="gemwin"],
  img[src*="vsbet"], img[src*="five88"], img[src*="hit.club"],
  img[src*="7zwin"], img[src*="rikvip"], img[src*="casino"],
  [class*="bom88"], [id*="bom88"], [class*="bomtan"],
  [class*="quang-cao"], [id*="quang-cao"], [class*="quangcao"], [id*="quangcao"],
  [class*="advert"], [id*="advert"], [class*="banner-ad"], [id*="banner-ad"],
  [class*="popup-ad"], [class*="ad-overlay"],
  [class*="sticky-ad"], [class*="fixed-ad"], [class*="float-ad"],
  div.header-ads-pc, div[class*="header-ads"], div[id*="header-ads"] {
    display: none !important;
    visibility: hidden !important;
    pointer-events: none !important;
    max-height: 0 !important;
    overflow: hidden !important;
    opacity: 0 !important;
  }
`;
