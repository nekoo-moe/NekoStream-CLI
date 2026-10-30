const fs = require('fs');
const path = require('path');
const { parse, compileScript, compileTemplate } = require('../../../web/node_modules/@vue/compiler-sfc');

const originalFile = fs.readFileSync('web/src/components/VideoPlayerModal.vue', 'utf-8');

let modified = originalFile;

// 1. Add iframeEl ref
modified = modified.replace(
  "const artContainer = ref<HTMLDivElement | null>(null)\nlet playerInstance: Artplayer | null = null",
  "const artContainer = ref<HTMLDivElement | null>(null)\nconst iframeEl = ref<HTMLIFrameElement | null>(null)\nlet playerInstance: Artplayer | null = null"
);

// 2. Add listener helpers & early guards
modified = modified.replace(
  `function handleGlobalMouseMove(e: MouseEvent) {
  if (e.clientY <= 90) {
    showControls()
  }
}`,
  `function attachGlobalListeners() {
  window.addEventListener('mousemove', handleGlobalMouseMove)
  window.addEventListener('keydown', handleKeyDown)
}

function detachGlobalListeners() {
  window.removeEventListener('mousemove', handleGlobalMouseMove)
  window.removeEventListener('keydown', handleKeyDown)
}

function handleGlobalMouseMove(e: MouseEvent) {
  if (!props.stream) return
  if (e.clientY <= 90) {
    showControls()
  }
}`
);

// 3. Early guard in handleKeyDown
modified = modified.replace(
  `function handleKeyDown(e: KeyboardEvent) {
  // Only when Artplayer has not already consumed the key.`,
  `function handleKeyDown(e: KeyboardEvent) {
  if (!props.stream) return
  // Only when Artplayer has not already consumed the key.`
);

// 4. destroyPlayer function and initPlayer refactor
modified = modified.replace(
  `function initPlayer() {
  if (!props.stream || !artContainer.value) return

  if (props.stream.type === 'iframe') {
    return
  }

  if (playerInstance) {
    playerInstance.destroy(false)
    playerInstance = null
  }`,
  `function destroyPlayer() {
  if (playerInstance) {
    try {
      playerInstance.pause()
      playerInstance.destroy(false)
    } catch (err) {
      console.warn('Error destroying Artplayer instance:', err)
    }
    playerInstance = null
  }
}

function initPlayer() {
  if (!props.stream || !artContainer.value) return

  if (props.stream.type === 'iframe') {
    return
  }

  destroyPlayer()`
);

// 5. Watcher refactor
modified = modified.replace(
  `watch(
  () => props.stream,
  () => {
    cancelAutoNext()
    initPlayer()
  }
)`,
  `watch(
  () => props.stream,
  async (newStream) => {
    if (newStream) {
      cancelAutoNext()
      attachGlobalListeners()
      showControls()
      await nextTick()
      initPlayer()
    } else {
      cancelAutoNext()
      detachGlobalListeners()
      if (hideTimer) {
        clearTimeout(hideTimer)
        hideTimer = null
      }
      showServerMenu.value = false
      showEpisodeDrawer.value = false
      if (iframeEl.value) {
        iframeEl.value.src = 'about:blank'
      }
      destroyPlayer()
    }
  }
)`
);

// 6. onMounted & onUnmounted refactor
modified = modified.replace(
  `onMounted(() => {
  initPlayer()
  showControls()
  window.addEventListener('mousemove', handleGlobalMouseMove)
  window.addEventListener('keydown', handleKeyDown)
})

onUnmounted(() => {
  window.removeEventListener('mousemove', handleGlobalMouseMove)
  window.removeEventListener('keydown', handleKeyDown)
  cancelAutoNext()
  if (hideTimer) {
    clearTimeout(hideTimer)
    hideTimer = null
  }
  if (playerInstance) {
    playerInstance.destroy(false)
    playerInstance = null
  }
})`,
  `onMounted(() => {
  if (props.stream) {
    attachGlobalListeners()
    showControls()
    initPlayer()
  }
})

onUnmounted(() => {
  detachGlobalListeners()
  cancelAutoNext()
  if (hideTimer) {
    clearTimeout(hideTimer)
    hideTimer = null
  }
  destroyPlayer()
})`
);

// 7. Template guards & iframe ref
modified = modified.replace(
  `v-if="stream.type === 'iframe'"`,
  `v-if="stream?.type === 'iframe'"`
);

modified = modified.replace(
  `v-if="stream.type !== 'iframe'"`,
  `v-if="stream?.type !== 'iframe'"`
);

modified = modified.replace(
  `        <!-- Iframe Player (DU / Abyss Streams) -->
        <iframe
          v-else
          :key="stream.url"
          :src="stream.url"`,
  `        <!-- Iframe Player (DU / Abyss Streams) -->
        <iframe
          v-else-if="stream"
          ref="iframeEl"
          :key="stream.url"
          :src="stream.url"`
);

const targetPath = path.join(__dirname, 'proposed_VideoPlayerModal.vue');
fs.writeFileSync(targetPath, modified, 'utf-8');
console.log('Saved proposed_VideoPlayerModal.vue at:', targetPath);

// Validation
const parsed = parse(modified);
console.log('Parsed errors:', parsed.errors);
const script = compileScript(parsed.descriptor, { id: 'test' });
console.log('Script bindings:', Object.keys(script.bindings || {}).length);
const template = compileTemplate({
  source: parsed.descriptor.template.content,
  filename: 'VideoPlayerModal.vue',
  id: 'test',
  compilerOptions: { bindingMetadata: script.bindings }
});
console.log('Template errors:', template.errors);
