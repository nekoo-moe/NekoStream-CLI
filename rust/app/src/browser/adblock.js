/* global window, document, location, Element, MutationObserver */
(() => {
  // Keep rules on the leaf ad elements. Removing an entire ancestor because its
  // text mentions a gambling banner can also remove the login form or player.
  const selectors = '#pc-catfixx,.pc-catfixx,.pc_catfix_adv,.notif-300,[class*="catfix"],[id*="catfix"],[class*="float-ck"],[id*="div-banner-floating"],.header-ads-pc,[class*="header-ads"],[id*="header-ads"],[class*="quangcao"],[class*="quang-cao"],[id*="quangcao"],[id*="quang-cao"],.banner-ad,.popup-ad,.ad-overlay,.sticky-ad,.fixed-ad,.float-ad';
  const gambling = /win79|win88|sun88|sunwin|nhatvip|nhat-vip|adqc|go88|b52club|tic88|haywin|bom88|bomtan|yo88|i9bet|fb88|vsbet|five88|hit\.club|hitclub|gemwin|789bet|789club|7zwin|rikvip|zowin|casino|game\s*bài|game-bai|cá\s*cược|tài\s*xỉu/i;
  const adHost = /doubleclick\.|googlesyndication\.|googleadservices\.|popads\.|popcash\.|adsterra\.|exoclick\.|hilltopads\.|trafficjunky\./i;
  const authHost = /^(accounts\.google\.com|accounts\.youtube\.com|www\.facebook\.com|m\.facebook\.com|github\.com|discord\.com|login\.live\.com|appleid\.apple\.com)$/i;
  function allowedPopup(raw) {
    try {
      const url = new URL(raw, location.href);
      return /^(https?:)$/.test(url.protocol) &&
        (authHost.test(url.hostname) || (url.origin === location.origin && !gambling.test(url.pathname)));
    } catch { return false; }
  }
  const open = window.open.bind(window);
  window.open = function (url, ...args) {
    // A same-site or trusted identity flow may use a script-triggered popup.
    // Arbitrary third-party popunders cannot acquire a new browser tab.
    return allowedPopup(url) ? open(url, ...args) : null;
  };
  document.addEventListener('click', event => {
    const link = event.target instanceof Element ? event.target.closest('a[href]') : null;
    if (link && (gambling.test(link.href) || adHost.test(link.href))) {
      event.preventDefault(); event.stopImmediatePropagation();
    }
  }, true);
  let queued = false;
  function clean() {
    queued = false;
    const root = document.head || document.documentElement;
    if (!root) return;
    if (!document.getElementById('nekostream-adblock')) {
      const style = document.createElement('style');
      style.id = 'nekostream-adblock';
      style.textContent = `${selectors}{display:none!important;visibility:hidden!important;pointer-events:none!important}`;
      root.appendChild(style);
    }
    document.querySelectorAll(selectors).forEach(node => node.remove());
    document.querySelectorAll('a[href],img[src],img[alt],img[title],iframe[src]').forEach(node => {
      const marker = ['href', 'src', 'alt', 'title'].map(key => node.getAttribute(key) || '').join(' ');
      if (gambling.test(marker) || adHost.test(marker)) node.remove();
    });
  }
  const schedule = () => {
    if (queued) return;
    queued = true;
    // Batch mutations; no 200ms polling or recursive whole-body HTML scanning.
    setTimeout(clean, 40);
  };
  const install = () => {
    if (!document.documentElement) { setTimeout(install, 10); return; }
    clean();
    new MutationObserver(schedule).observe(document.documentElement, {
      subtree: true, childList: true, attributes: true,
      attributeFilter: ['src', 'href', 'class', 'id', 'alt', 'title']
    });
  };
  install();
})();
