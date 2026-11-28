/* Browser DOM/media adapter; all privileged commands are validated by Rust. */
(() => {
  'use strict';
  const config = window.__nekoConfig || {};
  const source = config.stream || {};
  const find = (id) => document.getElementById(id);
  const feedback = find('feedback');
  const viewport = find('viewport');
  let hls = null;
  let slowTimer;
  let media;
  let networkRetries = 0;
  let mediaRetries = 0;
  const send = (packet) => {
    if (typeof window.__nekoSend === 'function') window.__nekoSend(JSON.stringify(packet));
  };
  const command = (value) => send({command: value});
  document.querySelectorAll('[data-command]').forEach((button) => button.addEventListener('click', () => command(button.dataset.command)));
  document.addEventListener('keydown', (event) => {
    if (event.key === 'Escape') command('close');
  });
  const showState = (state) => {
    if (state.kind === 'playing') {
      clearTimeout(slowTimer);
      feedback.hidden = true;
      return;
    }
    feedback.hidden = false;
    feedback.dataset.kind = state.kind;
    find('feedback-title').textContent = state.kind === 'error' ? 'Không phát được video' : 'Đang tải video';
    find('feedback-detail').textContent = state.kind === 'error' ? 'Nguồn phát gặp lỗi. Thử kết nối lại hoặc chọn server khác trong CLI.' : 'Đang kết nối nguồn phát.';
    find('recovery').hidden = state.kind !== 'error';
  };
  window.__nekoSetState = showState;
  window.__nekoSetWindowState = (state) => document.body.classList.toggle('is-fullscreen', Boolean(state.fullscreen));
  find('reveal').addEventListener('click', () => { feedback.hidden = true; });
  const startLoading = () => {
    showState({kind: 'loading'});
    clearTimeout(slowTimer);
    slowTimer = setTimeout(() => {
      find('feedback-title').textContent = 'Nguồn phát phản hồi chậm';
      find('feedback-detail').textContent = 'Bạn có thể thử lại hoặc hiện trình phát để thao tác.';
      find('recovery').hidden = false;
    }, 15000);
  };
  const report = () => {
    if (!media) return;
    const quality = media.getVideoPlaybackQuality?.();
    send({event: 'media', time: media.currentTime, width: media.videoWidth, height: media.videoHeight,
      readyState: media.readyState, frames: quality?.totalVideoFrames ?? media.webkitDecodedFrameCount ?? 0,
      audioBytes: media.webkitAudioDecodedByteCount ?? 0, paused: media.paused,
      error: media.error?.code ?? null});
  };
  const fillSelect = (id, choices, selected, onChange) => {
    const select = find(id);
    select.replaceChildren(...choices.map(({label, value}) => {
      const option = document.createElement('option');
      option.textContent = label;
      option.value = String(value);
      return option;
    }));
    select.value = String(selected);
    select.onchange = () => onChange(select.value);
    find(`${id === 'subtitles' ? 'subtitle' : id}-label`).hidden = choices.length < 2;
  };
  const initDirect = () => {
    media = document.createElement('video');
    media.controls = true;
    media.autoplay = true;
    media.playsInline = true;
    media.volume = .5;
    media.addEventListener('loadeddata', () => { showState({kind: 'playing'}); report(); });
    media.addEventListener('playing', () => { showState({kind: 'playing'}); report(); });
    media.addEventListener('error', () => { showState({kind: 'error'}); report(); });
    media.addEventListener('timeupdate', report);
    media.addEventListener('ended', () => send({event: 'ended'}));
    const tracks = Array.isArray(source.subtitles) ? source.subtitles.filter((track) => typeof track.file === 'string' && track.file) : [];
    // External text tracks require a CORS-enabled media element. The Rust media
    // proxy supplies the matching CORS headers without forwarding account tokens.
    if (tracks.length) media.crossOrigin = 'anonymous';
    const preferred = Math.max(0, tracks.findIndex((track) => track.default));
    tracks.forEach((track, index) => {
      const element = document.createElement('track');
      element.kind = 'subtitles';
      element.label = track.label || `Phụ đề ${index + 1}`;
      element.srclang = track.language || track.lang || 'vi';
      element.src = track.file;
      element.default = index === preferred;
      media.appendChild(element);
    });
    fillSelect('subtitles', [{label: 'Tắt', value: -1}, ...tracks.map((track, index) => ({label: track.label || `Phụ đề ${index + 1}`, value: index}))], tracks.length ? preferred : -1, (value) => {
      [...media.textTracks].forEach((track, index) => { track.mode = index === Number(value) ? 'showing' : 'disabled'; });
    });
    find('settings').hidden = false;
    viewport.appendChild(media);
    if (source.type === 'hls' && window.Hls?.isSupported()) {
      hls = new window.Hls();
      hls.on(window.Hls.Events.MANIFEST_PARSED, () => {
        fillSelect('quality', [{label: 'Tự động', value: -1}, ...hls.levels.map((level, index) => ({label: `${level.height || index + 1}p`, value: index}))], -1, (value) => { hls.currentLevel = Number(value); });
        fillSelect('audio', hls.audioTracks.map((track, index) => ({label: track.name || track.lang || `Track ${index + 1}`, value: index})), hls.audioTrack, (value) => { hls.audioTrack = Number(value); });
        media.play().catch(() => {});
      });
      hls.on(window.Hls.Events.ERROR, (_event, error) => {
        if (!error.fatal) return;
        if (error.type === window.Hls.ErrorTypes.NETWORK_ERROR && networkRetries++ < 1) hls.startLoad();
        else if (error.type === window.Hls.ErrorTypes.MEDIA_ERROR && mediaRetries++ < 1) hls.recoverMediaError();
        else { showState({kind: 'error'}); hls.destroy(); }
      });
      hls.loadSource(source.url);
      hls.attachMedia(media);
    } else {
      media.src = source.url;
      media.play().catch(() => {});
    }
  };
  const init = () => {
    hls?.destroy();
    hls = null;
    if (media) { media.pause(); media.removeAttribute('src'); media.load(); }
    media = null;
    viewport.replaceChildren();
    networkRetries = mediaRetries = 0;
    startLoading();
    if (source.type === 'iframe') {
      const iframe = document.createElement('iframe');
      iframe.allow = 'autoplay; encrypted-media; fullscreen; picture-in-picture';
      iframe.allowFullscreen = true;
      iframe.referrerPolicy = 'unsafe-url';
      iframe.src = config.embedUrl || source.url;
      viewport.appendChild(iframe);
    } else initDirect();
  };
  const provider = source.provider === 'anime47' ? 'Anime47' : 'AnimeVietsub';
  const episode = source.episodeTitle || (source.episodeNumber ? `Tập ${source.episodeNumber}` : 'Trình phát anime');
  find('title').textContent = source.title || 'NekoStream';
  find('subtitle').textContent = `${episode} · ${provider}`;
  find('source').textContent = source.serverName || source.quality || '';
  document.title = `${source.title || 'NekoStream'} · ${episode}`;
  find('retry').addEventListener('click', () => { startLoading(); command('retry'); });
  window.addEventListener('unload', () => { clearTimeout(slowTimer); hls?.destroy(); });
  init();
})();
