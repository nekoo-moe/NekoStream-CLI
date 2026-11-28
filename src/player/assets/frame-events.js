// Runs inside each allowed frame. It has no filesystem or window-command API.
(() => {
  'use strict';
  if (window.__nekoFrameEvents) return;
  window.__nekoFrameEvents = true;
  // Storage has already been scoped to this origin by Rust before this script
  // was generated. Restore AVS as well as Anime47 before the SPA starts.
  for (const [namespace, name] of [['localStorageState', 'localStorage'], ['sessionStorageState', 'sessionStorage']]) {
    try {
      const storage = window[name];
      for (const [key, value] of Object.entries(__streamInfo[namespace] || {})) {
        if (typeof value === 'string') storage.setItem(key, value);
      }
    } catch {}
  }
  const report = () => {
    const video = document.querySelector('video');
    if (!video || typeof window.__nekoSend !== 'function') return;
    const quality = video.getVideoPlaybackQuality?.();
    window.__nekoSend(JSON.stringify({event: 'media', readyState: video.readyState,
      width: video.videoWidth, height: video.videoHeight, time: video.currentTime,
      frames: quality?.totalVideoFrames ?? video.webkitDecodedFrameCount ?? 0,
      audioBytes: video.webkitAudioDecodedByteCount ?? 0, paused: video.paused,
      error: video.error?.code ?? null}));
  };
  const ready = () => {
    if (__nekoBootstrap && !document.getElementById('__neko_player__')) {
      window.stop();
      const style = document.createElement('style');
      style.textContent = 'html,body{margin:0!important;width:100%!important;height:100%!important;overflow:hidden!important;background:#000!important}body>*:not(#__neko_player__){display:none!important}#__neko_player__{position:fixed!important;inset:0!important;width:100vw!important;height:100vh!important;border:0!important;z-index:2147483647!important}';
      (document.head || document.documentElement).appendChild(style);
      const iframe = document.createElement('iframe');
      iframe.id = '__neko_player__';
      iframe.allow = 'autoplay; encrypted-media; fullscreen; picture-in-picture';
      iframe.allowFullscreen = true;
      iframe.referrerPolicy = 'unsafe-url';
      iframe.src = __streamInfo.url;
      document.body.appendChild(iframe);
    }
    document.addEventListener('playing', report, true);
    document.addEventListener('error', report, true);
    document.addEventListener('timeupdate', report, true);
    document.addEventListener('ended', () => {
      if (typeof window.__nekoSend === 'function') window.__nekoSend(JSON.stringify({event: 'ended'}));
    }, true);
    report();
  };
  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', ready, {once: true});
  else ready();
})();
