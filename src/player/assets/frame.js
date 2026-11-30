/* global sessionStorage */
/**
 * Preload script for the player <webview>.
 *
 * Runs with nodeIntegration=no in every frame of the stream page. Its job is to
 * survive hostile pages: fake the ad globals sites probe for, strip the overlays
 * they show when a probe fails, and keep anti-devtools traps from freezing
 * playback.
 *
 * Host checks in here go through `nekoHost` / `isProviderHost` below. Substring
 * matches on the full URL are not used: `location.href.includes('anime47')` is
 * true on any page that merely mentions the string in a query parameter, and
 * this file injects auth tokens into localStorage based on that decision.
 */

/** Registrable labels of the providers we ship. */
var NEKO_PROVIDER_LABELS = ['animevietsub', 'anime47', 'animehay', 'animetvn'];

/** Lowercased hostname of this frame. */
var nekoHost = (window.location.hostname || '').toLowerCase();

/**
 * True when `host`'s registrable label is one of ours, so `cdn.anime47.best`
 * matches and `anime47.attacker.example` does not.
 */
function nekoIsProviderHost(host, label) {
  if (!host) return false;
  var parts = host.split('.');
  if (parts.length < 2) return false;
  var found = parts[parts.length - 2];
  if (found === 'animetvn') {
    return parts[parts.length - 1] === 'gay' && (!label || label === found);
  }
  if (label) return found === label;
  return NEKO_PROVIDER_LABELS.indexOf(found) !== -1;
}

// Explicit loopback provider overrides are used for offline operation/testing.
// Never replay a session into an unrelated player/CDN frame.
function nekoMayRestoreAnime47Storage() {
  if (nekoIsProviderHost(nekoHost, 'anime47')) return true;
  try {
    if (typeof __streamInfo === 'undefined' || __streamInfo.provider !== 'anime47') return false;
    if (!['localhost', '127.0.0.1', '[::1]'].includes(nekoHost)) return false;
    const origin = window.location.origin;
    return origin === new URL(__streamInfo.url).origin &&
      origin === new URL(__streamInfo.headers.Origin).origin &&
      origin === new URL(__streamInfo.headers.Referer).origin;
  } catch { return false; }
}

// Restore both namespaces before the provider SPA executes. Current Anime47
// keeps its access token in sessionStorage and refresh identity in localStorage.
;(function injectProviderStorage() {
  try {
    if (typeof __streamInfo === 'undefined' || !__streamInfo || !nekoMayRestoreAnime47Storage()) return;
    const local = __streamInfo.localStorageState || {};
    const session = __streamInfo.sessionStorageState || {};
    for (const [k, v] of Object.entries(local)) {
      if (typeof v === 'string') { try { localStorage.setItem(k, v); } catch {} }
    }
    for (const [k, v] of Object.entries(session)) {
      if (typeof v === 'string') { try { sessionStorage.setItem(k, v); } catch {} }
    }
    // Sessions recorded by older versions merged these values into localStorage.
    for (const key of ['access_token', 'user', 'token_expires_at']) {
      if (typeof session[key] !== 'string' && typeof local[key] === 'string') {
        try { sessionStorage.setItem(key, local[key]); } catch {}
      }
    }
  } catch (err) {
    console.error('[Preload] Provider session restoration failed:', err.name);
  }
})();

// ═══════════════════════════════════════════════════════════════════════════
// 0-A. ADBLOCK DETECTION BYPASS — runs SYNCHRONOUSLY before any site JS
//      Must be at the very top so it executes before site scripts check globals
// ═══════════════════════════════════════════════════════════════════════════
;(function bypassAdblockDetection() {
  try {
    // AVS is left alone: the site is itself the provider, and faking its ad
    // globals breaks its player bootstrap.
    if (nekoIsProviderHost(nekoHost, 'animevietsub')) {
      return;
    }

    // Neutralize anti-devtools console serialization probe & devtools-warning redirect on DU/googleapiscdn
    if (/(^|\.)googleapiscdn\.com$|(^|\.)googleapis\.com$/.test(nekoHost)) {
      try {
        var noop = function() {};
        window.console.log = noop;
        window.console.warn = noop;
        window.console.error = noop;
        window.console.info = noop;
        window.console.clear = noop;
        window.console.table = noop;

        var _origReplace = window.location.replace ? window.location.replace.bind(window.location) : null;
        var _origAssign = window.location.assign ? window.location.assign.bind(window.location) : null;
        if (_origReplace) {
          window.location.replace = function(u) {
            if (typeof u === 'string' && u.includes('devtools-warning')) return;
            return _origReplace(u);
          };
        }
        if (_origAssign) {
          window.location.assign = function(u) {
            if (typeof u === 'string' && u.includes('devtools-warning')) return;
            return _origAssign(u);
          };
        }
      } catch (e) {}
    }

    // Neutralize anti-adblock click-jacking / popup triggers without throwing
    window.open = function(url, target, features) {
      return {
        closed: false,
        focus: function() {},
        blur: function() {},
        close: function() {},
        postMessage: function() {},
        location: { href: url || '' }
      };
    };

    // Guard document.write against wiping out the player with anti-adblock / sandbox warnings
    const _origDocWrite = document.write.bind(document);
    document.write = function(content) {
      if (
        typeof content === 'string' &&
        (content.includes('AdBlock/Sandbox') ||
         content.includes('Due to certain reasons') ||
         content.includes('disable AdBlock') ||
         content.includes('removing the Sandbox'))
      ) {
        return;
      }
      return _origDocWrite(content);
    };

    // ── 1. Fake Google Ad Manager (DFP / GPT) ──────────────────────────────
    if (!window.googletag) {
      const cmd = [];
      cmd.push = function(fn) { try { fn(); } catch(e) {} };
      window.googletag = {
        cmd,
        apiReady: true,
        pubadsReady: true,
        defineSlot: function() {
          const slot = { addService: function() { return slot; }, setTargeting: function() { return slot; } };
          return slot;
        },
        defineOutOfPageSlot: function() {
          const slot = { addService: function() { return slot; } };
          return slot;
        },
        pubads: function() {
          return {
            enableSingleRequest: function() {},
            enableLazyLoad: function() {},
            collapseEmptyDivs: function() {},
            setTargeting: function() { return this; },
            refresh: function() {},
            disableInitialLoad: function() {},
            addEventListener: function() {},
            getSlots: function() { return []; },
            updateCorrelator: function() {}
          };
        },
        companionAds: function() { return { setRefreshUnfilledSlots: function() {} }; },
        enableServices: function() {},
        display: function() {},
        destroySlots: function() { return true; },
        getVersion: function() { return '2024'; },
        openConsole: function() {}
      };
    }

    // ── 2. Fake Google AdSense ─────────────────────────────────────────────
    if (!window.adsbygoogle) {
      try {
        Object.defineProperty(window, 'adsbygoogle', {
          get: function() { return window._fakeAds || (window._fakeAds = { push: function() {}, loaded: true }); },
          configurable: true
        });
      } catch(e) {
        window.adsbygoogle = { push: function() {}, loaded: true };
      }
    }

    // ── 3. Fake other common ad globals ───────────────────────────────────
    window.__cmp    = window.__cmp    || function(cmd, arg, cb) { if (typeof cb === 'function') cb({}, true); };
    window.__tcfapi = window.__tcfapi || function(cmd, v, cb) {  if (typeof cb === 'function') cb({ gdprApplies: false }, true); };
    window.__uspapi = window.__uspapi || function(cmd, v, cb) {  if (typeof cb === 'function') cb('1---', true); };
    window.yaads    = window.yaads    || { addPlacements: function() {}, refresh: function() {} };
    window._ym_     = window._ym_     || {};
    window.fbq      = window.fbq      || function() {};
    window._fbq     = window._fbq     || window.fbq;

    // ── 4. Inject CSS: hide overlay + fake .adsbox as visible ─────────────
    const style = document.createElement('style');
    style.id = '__neko_adbypass__';
    style.textContent = [
      '[class*="adblock"],[id*="adblock"],',
      '[class*="ad-block"],[id*="ad-block"],',
      '[class*="adblocker"],[id*="adblocker"],',
      '[class*="detect-ad"],[id*="detect-ad"],',
      '[class*="ad_detect"],[id*="ad_detect"],',
      '.adblock-notice,.ad-block-notice,.adblock-overlay,',
      '#adblock-overlay,#adblock-notice,#ad-block-overlay,',
      '#adblock-modal,.adblock-modal,[class*="adblock-modal"],',
      '[class*="ads-detect"],[id*="ads-detect"],',
      '.avs-adblock,.avs-ad-block,#avs-adblock,',
      '.popup-adblock,.modal-adblock { display:none!important; opacity:0!important; visibility:hidden!important; pointer-events:none!important; }',
      // Fake .adsbox visible so height-check passes (offsetHeight must not be 0)
      '.adsbox,.ad,.ads,#ads,.adsbygoogle,.pub_300x250,',
      '.pub_300x250m,.pub_728x90,.text-ad,.textAd,',
      '.text_ad,.text_ads,.text-ads,.text-ad-links { display:block!important; height:1px!important; width:1px!important; overflow:hidden!important; position:absolute!important; left:-9999px!important; }'
    ].join('\n');
    (document.head || document.documentElement).appendChild(style);

    // ── 5. Fake .adsbox offsetHeight via createElement interception ────────
    // Many sites do: el = create('.adsbox'); body.append(el); if (el.offsetHeight === 0) → blocked
    const _createElement = document.createElement.bind(document);
    document.createElement = function(tag) {
      const el = _createElement(tag);
      if (tag === 'ins' || tag === 'div') {
        const _setAttr = el.setAttribute.bind(el);
        el.setAttribute = function(name, val) {
          var result = _setAttr(name, val);
          if (name === 'class' && /\badsbox\b|\bad\b|\bads\b|\badsbygoogle\b/.test(val)) {
            try {
              Object.defineProperties(el, {
                offsetHeight: { get: function() { return 1; }, configurable: true },
                offsetWidth:  { get: function() { return 1; }, configurable: true },
                clientHeight: { get: function() { return 1; }, configurable: true },
              });
            } catch(e) {}
          }
          return result;
        };
      }
      return el;
    };

    // ── 6. MutationObserver: instantly remove overlay when it appears ─────
    const ADBLOCK_TEXT = [
      'Phát hiện trình chặn quảng cáo',
      'trình chặn quảng cáo',
      'Vui lòng tắt tiện ích chặn',
      'adblock detected',
      'ad blocker detected',
      'please disable your ad blocker',
      'disable adblock',
      'turn off adblock',
      'Due to certain reasons',
      'AdBlock/Sandbox',
      'removing the Sandbox',
      'disable AdBlock'
    ];
    const ADBLOCK_CLASSES = /adblock|ad.block|adblocker|ad.detect|detect.ad/i;

    function isAdblockOverlay(el) {
      if (!(el instanceof HTMLElement)) return false;
      if (el.querySelector && el.querySelector('video')) return false;
      const cls = (el.className || '') + ' ' + (el.id || '');
      if (ADBLOCK_CLASSES.test(cls)) return true;
      const txt = (el.innerText || el.textContent || '');
      return ADBLOCK_TEXT.some(function(t) { return txt.includes(t); });
    }

    function removeAdblockOverlays() {
      try {
        document.querySelectorAll('div,section,aside,article,dialog').forEach(function(el) {
          if (isAdblockOverlay(el)) el.remove();
        });
      } catch(e) {}
    }

    removeAdblockOverlays();

    const observer = new MutationObserver(function(mutations) {
      for (let i = 0; i < mutations.length; i++) {
        const added = mutations[i].addedNodes;
        for (let j = 0; j < added.length; j++) {
          const node = added[j];
          if (node.nodeType !== 1) continue;
          if (isAdblockOverlay(node)) { node.remove(); continue; }
          if (node.querySelectorAll) {
            node.querySelectorAll('div,section,aside').forEach(function(child) {
              if (isAdblockOverlay(child)) child.remove();
            });
          }
        }
      }
    });

    function startObserver() {
      if (document.body) {
        observer.observe(document.body, { childList: true, subtree: true });
        removeAdblockOverlays();
      }
    }

    if (document.body) {
      startObserver();
    } else {
      document.addEventListener('DOMContentLoaded', startObserver, { once: true });
    }

    // ── 7. Intercept fetch/XHR for ad probe URLs ──────────────────────────
    const _fetch = window.fetch;
    window.fetch = function(input, init) {
      const url = (typeof input === 'string' ? input : (input && input.url) || '').toLowerCase();
      if (
        url.includes('doubleclick') || url.includes('googlesyndication') ||
        url.includes('adservice')   || url.includes('pagead') ||
        url.includes('/ads/')       || url.includes('adsense')
      ) {
        return Promise.resolve(new Response('', { status: 200, headers: { 'content-type': 'text/javascript' } }));
      }
      return _fetch.apply(this, arguments);
    };

    const _XHR_open = XMLHttpRequest.prototype.open;
    const _XHR_send = XMLHttpRequest.prototype.send;
    XMLHttpRequest.prototype.open = function(method, url) {
      this._neko_url = (url || '').toLowerCase();
      return _XHR_open.apply(this, arguments);
    };
    XMLHttpRequest.prototype.send = function() {
      const url = this._neko_url || '';
      if (
        url.includes('doubleclick') || url.includes('googlesyndication') ||
        url.includes('adservice')   || url.includes('pagead')
      ) {
        try {
          Object.defineProperty(this, 'status',       { get: function() { return 200; }, configurable: true });
          Object.defineProperty(this, 'responseText', { get: function() { return ''; }, configurable: true });
          Object.defineProperty(this, 'readyState',   { get: function() { return 4; }, configurable: true });
        } catch(e) {}
        const self = this;
        setTimeout(function() {
          try { if (self.onreadystatechange) self.onreadystatechange(); if (self.onload) self.onload(); } catch(e) {}
        }, 10);
        return;
      }
      return _XHR_send.apply(this, arguments);
    };

  } catch(e) {
    // Silent fail — never break the page
  }
})();

// ═══════════════════════════════════════════════════════════════════════════
// 0-B. Neutralize anti-devtools detection
// ═══════════════════════════════════════════════════════════════════════════
(function() {
  try {
    const _setInterval = window.setInterval;
    window.setInterval = function(fn, delay) {
      try {
        if (typeof fn === 'function' && fn.toString().includes('debugger')) {
          return _setInterval(function() {}, delay);
        }
      } catch(e) {}
      return _setInterval.apply(window, arguments);
    };

    const _setTimeout = window.setTimeout;
    window.setTimeout = function(fn, delay) {
      try {
        if (typeof fn === 'function' && fn.toString().includes('debugger')) {
          return _setTimeout(function() {}, delay);
        }
      } catch(e) {}
      return _setTimeout.apply(window, arguments);
    };

    const _Function = window.Function;
    window.Function = new Proxy(_Function, {
      apply: function(target, thisArg, args) {
        const src = args.join('');
        if (src.includes('debugger') || src.includes('devtools')) return function() {};
        return Reflect.apply(target, thisArg, args);
      },
      construct: function(target, args) {
        const src = args.join('');
        if (src.includes('debugger') || src.includes('devtools')) return function() {};
        return Reflect.construct(target, args);
      }
    });
  } catch(e) {}
})();


// 1. Mock History API to prevent cross-origin SecurityError in guest frames
(function() {
  const originalReplaceState = window.history.replaceState;
  const originalPushState = window.history.pushState;
  
  const sanitizeUrl = function(url) {
    if (!url) return url;
    try {
      const parsed = new URL(url, window.location.origin);
      return window.location.origin + parsed.pathname + parsed.search + parsed.hash;
    } catch (e) {
      return '/';
    }
  };
  
  window.history.replaceState = function(state, title, url) {
    try { return originalReplaceState.call(window.history, state, title, sanitizeUrl(url)); }
    catch (e) {}
  };
  
  window.history.pushState = function(state, title, url) {
    try { return originalPushState.call(window.history, state, title, sanitizeUrl(url)); }
    catch (e) {}
  };
})();

// 2. Active ad-blocking CSS injection for all frames
window.addEventListener('DOMContentLoaded', function() {
  try {
    if (nekoIsProviderHost(nekoHost, 'animevietsub')) return;
    const style = document.createElement('style');
    style.textContent = [
      // Brand-specific fragments only. This list used to include the bare
      // tokens "bet" and "game", which matched substrings inside legitimate
      // player URLs and hid the controls along with the ads.
      'iframe[src*="in88"],iframe[src*="188bet"],iframe[src*="kubet"],iframe[src*="nohu"],iframe[src*="quayhu"],',
      'a[href*="in88"],a[href*="188bet"],a[href*="kubet"],a[href*="nohu"],a[href*="quayhu"],',
      'img[src*="in88"],img[src*="188bet"],img[src*="kubet"],',
      'div[id*="avs-pause" i],div[class*="avs-pause" i],',
      '#avs-pause-ad,.avs-pause-ad,.avs-pause-ad-box{',
      'display:none!important;visibility:hidden!important;',
      'opacity:0!important;pointer-events:none!important;width:0!important;height:0!important;}'
    ].join('');
    document.documentElement.appendChild(style);
  } catch (e) {}
});

// Passive and active ad removal loop
// A provider can recreate #overlay on pause. Remember real playback so the
// cosmetic cleanup never turns that intentional pause into another play request.
var nekoPlaybackStarted = false;
document.addEventListener('playing', function() { nekoPlaybackStarted = true; }, true);
var cleanDOM = function() {
  try {
    if (nekoIsProviderHost(nekoHost, 'animevietsub')) return;
    var doc = document;
    if (!doc || !doc.body) return;

    doc.querySelectorAll('button,a,div,span,img').forEach(function(el) {
      var text = (el.textContent || '').trim();
      var src = el.src || el.getAttribute('src') || '';
      var href = el.getAttribute('href') || '';
      
      if (
        text === 'Đóng quảng cáo' || text === 'Đóng và xem tiếp' ||
        text === 'Quảng cáo' || text === 'Close X' ||
        text.includes('Nếu bạn không thể truy cập AnimeVietsub') ||
        src.includes('in88') ||
        href.includes('in88') || href.includes('188bet') ||
        href.includes('kubet') || href.includes('quayhu') || href.includes('nohu') ||
        (el.tagName === 'IMG' && el.style.position === 'absolute' && parseInt(el.style.zIndex) > 100)
      ) {
        var parent = el.parentElement;
        var removed = false;
        for (var i = 0; i < 4; i++) {
          if (!parent || parent === doc.body || parent === doc.documentElement) break;
          if (parent.querySelector('video') || parent.querySelector('canvas') || parent.id === 'player') break;
          var cs = window.getComputedStyle(parent);
          if (cs.position === 'absolute' || cs.position === 'fixed') {
            parent.remove(); removed = true; break;
          }
          parent = parent.parentElement;
        }
        if (!removed) el.remove();
      }
    });

    doc.querySelectorAll('a[href]').forEach(function(a) {
      var href = a.getAttribute('href') || '';
      if (href.includes('in88') || href.includes('quayhu') ||
          href.includes('nohu') || href.includes('188bet') ||
          href.includes('kubet') || href.includes('w88')) {
        var parent = a.parentElement;
        for (var i = 0; i < 4; i++) {
          if (!parent || parent === doc.body || parent === doc.documentElement) break;
          if (parent.querySelector('video') || parent.querySelector('canvas') || parent.id === 'player') break;
          var cur = parent;
          parent = parent.parentElement;
          cur.remove();
        }
        a.remove();
      }
    });

    // Neutralize Abyss/Hydrax popup overlay
    var overlay = doc.getElementById('overlay');
    if (overlay) {
      overlay.onclick = function(e) {
        if (e) {
          e.stopPropagation();
          e.preventDefault();
        }
        try {
          if (window.jwplayer && typeof window.jwplayer === 'function') {
            window.jwplayer().play();
          }
        } catch(err) {}
        overlay.remove();
      };
      overlay.ontouchend = overlay.onclick;

      if (doc.querySelector('video') || (window.jwplayer && typeof window.jwplayer === 'function')) {
        if (!nekoPlaybackStarted) {
          try {
            window.jwplayer().play();
          } catch(e) {}
        }
        overlay.remove();
      }
    }
    
    // Meta-CSP removal is limited to the stream player hosts, whose pages we
    // rewrite into a bare fullscreen iframe. Stripping it everywhere removed a
    // real defence from every other origin the webview happened to visit.
    if (/(^|\.)googleapiscdn\.com$|(^|\.)googleapis\.com$|(^|\.)abyss\.to$|(^|\.)abyssplayer\.com$|(^|\.)abysshost\.com$|(^|\.)abysscss\.com$|(^|\.)hydrax\.net$|(^|\.)playhydrax\.com$/.test(nekoHost)) {
      doc.querySelectorAll('meta[http-equiv="content-security-policy" i]').forEach(function(m) { m.remove(); });
    }

  } catch (e) {}
};

setInterval(cleanDOM, 300);

// 3. Eruda developer console — debug builds only.
//
// This used to run on every playback and pulled the console straight off a
// public CDN into the stream page. That made a third-party host able to run
// arbitrary code inside a frame that carries the user's provider cookies, on a
// normal user's machine, with no way to turn it off. It is now opt-in and
// served from the copy bundled in node_modules: no network fetch, and nothing
// happens at all unless NEKOSTREAM_CLI_DEBUG=1 was set when the player started.
var nekoDebug =
  typeof __streamInfo !== 'undefined' && __streamInfo && __streamInfo.__nekoDebug === true;
var nekoErudaSource =
  typeof __streamInfo !== 'undefined' && __streamInfo ? __streamInfo.__nekoErudaSource : '';
var isPlayerPage = /(^|\.)googleapiscdn\.com$|(^|\.)googleapis\.com$/.test(nekoHost);

if (nekoDebug && nekoErudaSource && isPlayerPage) {
  var initEruda = function() {
    try {
      if (window.eruda) return;
      var script = document.createElement('script');
      script.textContent = nekoErudaSource;
      document.documentElement.appendChild(script);
      if (window.eruda) {
        window.eruda.init({ theme: 'dark', tool: ['console', 'elements', 'network', 'resources'] });
      }
    } catch (err) {
      console.error('[Preload] Eruda init failed:', err);
    }
  };

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', initEruda);
  } else {
    initEruda();
  }
}
