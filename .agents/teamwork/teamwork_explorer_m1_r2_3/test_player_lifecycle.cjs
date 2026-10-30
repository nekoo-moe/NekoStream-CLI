const { ref, watch, nextTick } = require('../../../web/node_modules/vue');

// Simulation of VideoPlayerModal lifecycle
let artContainer = null;
let iframeEl = null;
let playerDestroyCalled = false;
let playerPauseCalled = false;
let iframeBlanked = false;
let listenersAttached = false;
let logs = [];

// Mock playerInstance
let mockPlayerInstance = null;

function createMockPlayer() {
  return {
    pause: () => { playerPauseCalled = true; logs.push('playerInstance.pause() called'); },
    destroy: (removeHtml) => { playerDestroyCalled = true; logs.push('playerInstance.destroy(' + removeHtml + ') called'); }
  };
}

function destroyPlayer() {
  if (mockPlayerInstance) {
    try {
      mockPlayerInstance.pause();
      mockPlayerInstance.destroy(false);
    } catch (e) {
      logs.push('destroy error: ' + e.message);
    }
    mockPlayerInstance = null;
    logs.push('destroyPlayer: playerInstance set to null');
  }
}

function initPlayer(stream) {
  if (!stream || !artContainer) {
    logs.push('initPlayer skipped: stream=' + !!stream + ', artContainer=' + !!artContainer);
    return;
  }
  if (stream.type === 'iframe') {
    logs.push('initPlayer: iframe type, Artplayer not initialized');
    return;
  }
  destroyPlayer();
  mockPlayerInstance = createMockPlayer();
  logs.push('initPlayer: new Artplayer initialized');
}

function attachGlobalListeners() {
  listenersAttached = true;
  logs.push('attachGlobalListeners called');
}

function detachGlobalListeners() {
  listenersAttached = false;
  logs.push('detachGlobalListeners called');
}

async function runSimulation() {
  const stream = ref(null);

  // Setup watcher as proposed
  watch(
    () => stream.value,
    async (newStream) => {
      if (newStream) {
        attachGlobalListeners();
        await nextTick();
        initPlayer(newStream);
      } else {
        detachGlobalListeners();
        if (iframeEl) {
          iframeEl.src = 'about:blank';
          iframeBlanked = true;
          logs.push('iframe source set to about:blank');
        }
        destroyPlayer();
      }
    }
  );

  logs.push('=== 1. Initial State: stream is null ===');
  logs.push('Listeners attached: ' + listenersAttached);
  logs.push('Player instance: ' + !!mockPlayerInstance);

  logs.push('=== 2. Opening player (Direct stream) ===');
  stream.value = { type: 'mp4', url: 'https://video.mp4' };
  // Simulate DOM mount
  nextTick(() => {
    artContainer = { tagName: 'DIV' };
  });
  await nextTick();
  await nextTick(); // after watch nextTick

  logs.push('Listeners attached: ' + listenersAttached);
  logs.push('Player instance active: ' + !!mockPlayerInstance);

  logs.push('=== 3. Closing player (stream becomes null) ===');
  playerPauseCalled = false;
  playerDestroyCalled = false;
  stream.value = null;
  await nextTick();

  logs.push('Listeners attached: ' + listenersAttached);
  logs.push('Player pause called: ' + playerPauseCalled);
  logs.push('Player destroy called: ' + playerDestroyCalled);
  logs.push('Player instance after close: ' + !!mockPlayerInstance);

  logs.push('=== 4. Opening player with iframe stream ===');
  iframeEl = { src: 'https://embed.example.com' };
  iframeBlanked = false;
  stream.value = { type: 'iframe', url: 'https://embed.example.com' };
  await nextTick();
  await nextTick();

  logs.push('Listeners attached: ' + listenersAttached);
  logs.push('Player instance active: ' + !!mockPlayerInstance);
  logs.push('Iframe active: ' + iframeEl.src);

  logs.push('=== 5. Closing player with iframe stream ===');
  stream.value = null;
  await nextTick();

  logs.push('Listeners attached: ' + listenersAttached);
  logs.push('Iframe blanked immediately: ' + iframeBlanked);
  logs.push('Iframe src after close: ' + iframeEl.src);

  console.log(JSON.stringify(logs, null, 2));
}

runSimulation();
