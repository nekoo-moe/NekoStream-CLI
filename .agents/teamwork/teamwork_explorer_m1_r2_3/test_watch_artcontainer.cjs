const { ref, watch, nextTick } = require('../../../web/node_modules/vue');

let artContainer = null;
const stream = ref(null);
let initialized = false;

function initPlayer() {
  if (!stream.value || !artContainer) {
    console.log('initPlayer skipped! stream:', !!stream.value, 'artContainer:', !!artContainer);
    return;
  }
  initialized = true;
  console.log('initPlayer SUCCESS! Player initialized');
}

watch(
  () => stream.value,
  async (newStream) => {
    console.log('watch(stream) triggered with:', !!newStream);
    if (newStream) {
      await nextTick();
      initPlayer();
    } else {
      console.log('Stream is null, cleanup should happen here');
    }
  }
);

// Initially stream is null
initPlayer();

// Stream becomes truthy
stream.value = { type: 'mp4', url: 'https://video.mp4' };

// Simulate DOM update during microtask
nextTick(() => {
  artContainer = { tagName: 'DIV' };
}).then(async () => {
  await nextTick();
  console.log('Final check: was player initialized with nextTick?', initialized);
});
