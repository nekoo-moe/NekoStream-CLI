"use strict";
/**
 * Security and routing policies for the Electron player runtime.
 */
Object.defineProperty(exports, "__esModule", { value: true });
exports.isIntrusiveAdHost = exports.AD_PROBE_HOSTS = exports.AD_HOST_FRAGMENTS = exports.STREAM_HOSTS = exports.PROVIDER_LABELS = void 0;
exports.hostnameOf = hostnameOf;
exports.isAnime47ApiUrl = isAnime47ApiUrl;
exports.hostMatches = hostMatches;
exports.isProviderHost = isProviderHost;
exports.isStreamHost = isStreamHost;
exports.isPlaybackHost = isPlaybackHost;
exports.parseMediaProxyUrl = parseMediaProxyUrl;
exports.parseStreamPayload = parseStreamPayload;
const adblock_policy_1 = require("./adblock-policy.cjs");
Object.defineProperty(exports, "AD_HOST_FRAGMENTS", { enumerable: true, get: function () { return adblock_policy_1.AD_HOST_FRAGMENTS; } });
Object.defineProperty(exports, "AD_PROBE_HOSTS", { enumerable: true, get: function () { return adblock_policy_1.AD_PROBE_HOSTS; } });
Object.defineProperty(exports, "isIntrusiveAdHost", { enumerable: true, get: function () { return adblock_policy_1.isIntrusiveAdHost; } });
exports.PROVIDER_LABELS = ['animevietsub', 'anime47', 'animehay'];
exports.STREAM_HOSTS = [
    'abyss.to',
    'abysscdn.com',
    'abyssplayer.com',
    'abysshost.com',
    'abysscss.com',
    'hydrax.net',
    'playhydrax.com',
    'short.ink',
    'iamcdn.net',
    'googleapiscdn.com',
    'googleapis.com',
    'gstatic.com',
    'pl.vlogphim.net',
    'nonprofitimgs.asia',
    'animevui.com',
    'localhost',
    '127.0.0.1'
];
function hostnameOf(url) {
    if (!url)
        return '';
    try {
        return new URL(url).hostname.toLowerCase();
    }
    catch {
        return '';
    }
}
/** Anime47's current SPA API. JWTs must never follow a query-string hostname
 * or be copied to arbitrary CDNs/subdomains. */
function isAnime47ApiUrl(urlText) {
    try {
        const url = new URL(urlText);
        return url.protocol === 'https:' && url.hostname === 'animevui.com' &&
            url.pathname.startsWith('/api/') && !url.username && !url.password && !url.port;
    }
    catch {
        return false;
    }
}
/** True when hostname equals one of `hosts` or is a subdomain of one. */
function hostMatches(hostname, hosts) {
    if (!hostname)
        return false;
    const lower = hostname.toLowerCase();
    return hosts.some(h => lower === h || lower.endsWith('.' + h));
}
/** True when the registrable label of `hostname` is a known provider. */
function isProviderHost(hostname) {
    if (!hostname)
        return false;
    const parts = hostname.toLowerCase().split('.');
    if (parts.length < 2)
        return false;
    const label = parts[parts.length - 2];
    return exports.PROVIDER_LABELS.includes(label);
}
function isStreamHost(hostname) {
    return hostMatches(hostname, exports.STREAM_HOSTS);
}
function isPlaybackHost(hostname, payloadHosts = []) {
    return (isProviderHost(hostname) ||
        isStreamHost(hostname) ||
        payloadHosts.includes(hostname.toLowerCase()));
}
/** Validate the custom transport envelope, never a nested/local/file URL. */
function parseMediaProxyUrl(input) {
    try {
        const proxy = new URL(input);
        if (proxy.protocol !== 'nekostream-media:' || proxy.hostname !== 'proxy' ||
            proxy.username || proxy.password || proxy.port || proxy.hash ||
            (proxy.pathname !== '' && proxy.pathname !== '/') ||
            proxy.searchParams.getAll('url').length !== 1 ||
            proxy.searchParams.getAll('referer').length > 1 ||
            [...proxy.searchParams.keys()].some((key) => key !== 'url' && key !== 'referer'))
            return null;
        const source = proxy.searchParams.get('url') || '';
        if (/[\r\n\0]/.test(source))
            return null;
        const target = new URL(source);
        const hostname = target.hostname.toLowerCase();
        if (!['http:', 'https:'].includes(target.protocol) || target.username || target.password ||
            !isPlaybackHost(hostname) || (0, adblock_policy_1.isIntrusiveAdHost)(hostname) ||
            ['localhost', '127.0.0.1', '[::1]'].includes(hostname))
            return null;
        const referer = proxy.searchParams.get('referer') || '';
        if (referer) {
            if (/[\r\n\0]/.test(referer))
                return null;
            const parsedReferer = new URL(referer);
            if (!['http:', 'https:'].includes(parsedReferer.protocol) ||
                parsedReferer.username || parsedReferer.password)
                return null;
        }
        return { url: target.href, referer };
    }
    catch {
        return null;
    }
}
/**
 * Validate and parse the base64-encoded stream payload from the environment.
 */
function parseStreamPayload(encoded) {
    let parsed;
    try {
        parsed = JSON.parse(Buffer.from(encoded, 'base64').toString('utf-8'));
    }
    catch (err) {
        throw new Error('Stream payload is not valid base64 JSON: ' + err.message);
    }
    if (!parsed || typeof parsed !== 'object' || Array.isArray(parsed)) {
        throw new Error('Stream payload must be a JSON object');
    }
    if (typeof parsed.url !== 'string' ||
        (!/^https?:\/\//i.test(parsed.url) && !parseMediaProxyUrl(parsed.url))) {
        throw new Error('Stream payload is missing an http(s) url');
    }
    if (parsed.type === 'iframe' && !/^https?:\/\//i.test(parsed.url)) {
        throw new Error('Iframe stream payload must use an http(s) url');
    }
    const headers = {};
    const source = parsed.headers && typeof parsed.headers === 'object' ? parsed.headers : {};
    for (const name of ['Referer', 'Origin', 'User-Agent']) {
        if (typeof source[name] === 'string' && source[name] && !/[\r\n\0]/.test(source[name])) {
            headers[name] = source[name];
        }
    }
    const localStorageState = {};
    if (parsed.localStorageState && typeof parsed.localStorageState === 'object') {
        for (const [k, v] of Object.entries(parsed.localStorageState)) {
            if (typeof v === 'string') {
                localStorageState[k] = v;
            }
        }
    }
    const sessionStorageState = {};
    if (parsed.sessionStorageState && typeof parsed.sessionStorageState === 'object') {
        for (const [k, v] of Object.entries(parsed.sessionStorageState)) {
            if (typeof v === 'string')
                sessionStorageState[k] = v;
        }
    }
    return { ...parsed, url: parsed.url, headers, localStorageState, sessionStorageState };
}
