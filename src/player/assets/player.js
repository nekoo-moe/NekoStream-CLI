/* Browser DOM/media adapter; all privileged commands are validated by Rust. */
(() => {
  'use strict';
  const config = window.__nekoConfig || {};
  const source = config.stream || {};
  const find = (id) => document.getElementById(id);
  const feedback = find('feedback');
  const viewport = find('viewport');
  const embedded = source.type === 'iframe';
  feedback.dataset.mode = embedded ? 'embedded' : 'direct';
  let hls = null;
  let slowTimer;
  let media;
  let networkRetries = 0;
  let mediaRetries = 0;
  const send = (packet) => {
    if (typeof window.__nekoSend === 'function') window.__nekoSend(JSON.stringify(packet));
  };
  const command = (value) => send({command: value});
  window.__nekoSetWindowState = (state) => {
    find("back").hidden = !state.desktop;
    const fullscreen = !!state.fullscreen;
    const button = find('fullscreen');
    const label = fullscreen ? 'Thoát toàn màn hình' : 'Toàn màn hình';
    button.setAttribute('aria-pressed', String(fullscreen));
    button.setAttribute('aria-label', label);
    button.title = `${label} (F11${fullscreen ? ' / Esc' : ''})`;
    find('fullscreen-glyph').setAttribute('d', fullscreen
      ? 'M3 8h5V3m8 0v5h5M8 21v-5H3m18 0h-5v5'
      : 'M8 3H3v5m13-5h5v5M3 16v5h5m13-5v5h-5');
  };
  window.__nekoSetWindowState(window.__nekoWindowState || {});
  // Do not wait for the main load event: an embedded provider can keep it open.
  command('window-state');
  document.querySelectorAll('[data-command]').forEach((button) => button.addEventListener('click', () => command(button.dataset.command)));
  document.addEventListener('keydown', (event) => {
    // Native F11/Esc handling also works when a cross-origin frame has focus.
    // Route shell Esc through the host so it exits fullscreen before closing.
    if (event.key === 'Escape') { event.preventDefault(); command('escape'); }
  });
  const showState = (state) => {
    if (state.kind === 'playing' || (embedded && state.kind === 'loading')) {
      hideFeedback();
      return;
    }
    if (state.kind !== 'loading') clearTimeout(slowTimer);
    feedback.hidden = false;
    feedback.dataset.kind = state.kind;
    find('feedback-title').textContent = state.kind === 'error' ? 'Không phát được video' : 'Đang tải video';
    find('feedback-detail').textContent = state.kind === 'error' ? 'Nguồn phát gặp lỗi. Thử kết nối lại hoặc chọn máy chủ khác.' : 'Đang kết nối nguồn phát.';
    find('recovery').hidden = state.kind !== 'error';
  };
  const hideFeedback = () => {
    clearTimeout(slowTimer);
    feedback.hidden = true;
  };
  window.__nekoSetState = showState;
  const startLoading = () => {
    showState({kind: 'loading'});
    clearTimeout(slowTimer);
    // The provider owns loading, autoplay and play-button UI inside its frame.
    // Its load event can wait forever on an unrelated image or nested frame;
    // neither load nor cross-origin media events may gate access to that UI.
    if (embedded) return;
    slowTimer = setTimeout(() => {
      feedback.dataset.kind = 'slow';
      find('feedback-title').textContent = 'Nguồn phát phản hồi chậm';
      find('feedback-detail').textContent = 'Bạn có thể thao tác trực tiếp trên video hoặc thử lại.';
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
    // Metadata is enough to expose native controls, including when autoplay
    // is paused by the source. Do not hide those controls behind a spinner.
    media.addEventListener('loadedmetadata', () => { hideFeedback(); report(); });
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
        // Keep adaptive playback if the manifest lacks the requested resolution.
        const selected = hls.levels.findIndex(({height}) => height > 0 && `${height}p` === source.requestedQuality);
        if (selected >= 0) hls.loadLevel = selected;
        fillSelect('quality', [{label: 'Tự động', value: -1}, ...hls.levels.map((level, index) => ({label: `${level.height || index + 1}p`, value: index}))], selected, (value) => { hls.currentLevel = Number(value); });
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
    if (embedded) {
      const iframe = document.createElement('iframe');
      iframe.allow = 'autoplay; encrypted-media; fullscreen; picture-in-picture';
      iframe.allowFullscreen = true;
      iframe.referrerPolicy = 'unsafe-url';
      // Bind before navigation; even error recovery must never cover a player
      // that has already become usable behind the shell.
      iframe.addEventListener('load', () => {
        hideFeedback();
      });
      iframe.src = config.embedUrl || source.url;
      viewport.appendChild(iframe);
    } else initDirect();
  };
  const episode = source.episodeTitle || (source.episodeNumber ? `Tập ${source.episodeNumber}` : 'Trình phát anime');
  document.title = `${source.title || 'NekoStream'} · ${episode}`;
  find('retry').addEventListener('click', () => { startLoading(); command('retry'); });
  window.addEventListener('unload', () => { clearTimeout(slowTimer); hls?.destroy(); });
  init();
})();
