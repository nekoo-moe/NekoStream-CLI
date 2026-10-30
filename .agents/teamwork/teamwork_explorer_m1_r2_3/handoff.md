# Technical Investigation Report: VideoPlayerModal Cleanup & Safety During Exit Transition

**Agent**: `teamwork_explorer_m1_r2_3`  
**Roles**: Explorer, Investigator, Synthesizer  
**Milestone**: Milestone 1 Iteration 2 (VideoPlayerModal Cleanup & Safety During Exit Transition)  
**Date**: 2026-10-30  
**Target Recipient**: Parent Orchestrator (`5ffafcbc-570a-401b-94dd-3e51016ed39b`) and Worker M1 (`teamwork_worker_m1`)  

---

## 1. Observation

### 1.1 Modal Transition and Mount Directives
1. **`web/src/components/VideoPlayerModal.vue` (Lines 266–271)**:
```vue
<template>
  <Transition name="md3-player-modal">
    <div
      v-if="stream"
      class="fixed inset-0 z-[60] flex items-center justify-center bg-black/95 backdrop-blur-2xl select-none"
    >
```
2. **`web/src/style.css` (Lines 349–366, 436–446)**:
```css
/* ── MD3 Fullscreen Player Modal Transition (Vue <Transition name="md3-player-modal">) ── */
.md3-player-modal-enter-active {
  transition: opacity var(--md-sys-motion-duration-medium4) var(--md-sys-motion-easing-emphasized-decelerate);
}

.md3-player-modal-leave-active {
  transition: opacity var(--md-sys-motion-duration-short4) var(--md-sys-motion-easing-emphasized-accelerate);
}

.md3-player-modal-enter-from,
.md3-player-modal-leave-to {
  opacity: 0;
}

.md3-player-modal-enter-to,
.md3-player-modal-leave-from {
  opacity: 1;
}
```
Under reduced motion (`@media (prefers-reduced-motion: reduce)` line 443):
`transition-duration: 150ms !important; transition-property: opacity !important;`

### 1.2 Artplayer Lifecycle & Watcher Behavior
1. **`web/src/components/VideoPlayerModal.vue` (Lines 153–165)**:
```typescript
function initPlayer() {
  if (!props.stream || !artContainer.value) return

  if (props.stream.type === 'iframe') {
    return
  }

  if (playerInstance) {
    playerInstance.destroy(false)
    playerInstance = null
  }
...
```
2. **`web/src/components/VideoPlayerModal.vue` (Lines 207–213)**:
```typescript
watch(
  () => props.stream,
  () => {
    cancelAutoNext()
    initPlayer()
  }
)
```
3. **`web/src/components/VideoPlayerModal.vue` (Lines 251–263)**:
```typescript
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
})
```

### 1.3 Global Window Event Listeners
1. **`web/src/components/VideoPlayerModal.vue` (Lines 58–62, 224–234, 244–250)**:
```typescript
function handleGlobalMouseMove(e: MouseEvent) {
  if (e.clientY <= 90) {
    showControls()
  }
}

function handleKeyDown(e: KeyboardEvent) {
  // Only when Artplayer has not already consumed the key.
  if ((e.target as HTMLElement)?.tagName === 'INPUT') return
  if (e.key.toLowerCase() === 'n') {
    goNextEpisode()
  } else if (e.key.toLowerCase() === 'p') {
    goPrevEpisode()
  } else if (e.key.toLowerCase() === 'e') {
    showEpisodeDrawer.value = !showEpisodeDrawer.value
  }
}

onMounted(() => {
  initPlayer()
  showControls()
  window.addEventListener('mousemove', handleGlobalMouseMove)
  window.addEventListener('keydown', handleKeyDown)
})
```

### 1.4 Empirical Test Results (Isolated Harnesses)
1. **Transition Exit Verification (`test_transition.cjs`)**:
   - Setting `streamRef.value = null` triggers `onLeave` on `<Transition name="md3-player-modal">`.
   - The outer `div` element is kept in the DOM by Vue during the 200ms exit fade.
   - Child elements within the leaving branch are not re-executed because the root `v-if="stream"` branch evaluates to a comment node in the VDOM diff.
2. **DOM Timing on Open Verification (`test_watch_artcontainer.cjs`)**:
   - When outer `v-if` is removed from `<VideoPlayerModal>` in `App.vue`, the component is mounted at page load with `props.stream = null`.
   - When opening a stream, `watch(() => props.stream)` fires pre-flush synchronously.
   - At that instant, `artContainer.value` is still `null` because `<div v-if="stream">` has not yet completed its DOM insertion.
   - Without `await nextTick()`, `initPlayer()` triggers `if (!props.stream || !artContainer.value) return` and aborts silently. The player never renders!
3. **Audio Cutoff and Lifecycle Simulation (`test_player_lifecycle.cjs`)**:
   - Verified that calling `playerInstance.pause()` and `playerInstance.destroy(false)` synchronously upon `stream = null` immediately stops audio in 0ms.
   - Verified that setting `iframeEl.src = 'about:blank'` synchronously stops third-party iframe audio in 0ms.

---

## 2. Logic Chain

1. **Premise 1 (Component Longevity when outer `v-if` is removed in `App.vue`)**:
   In Milestone 1 Iteration 2, `App.vue` keeps `<VideoPlayerModal>` mounted permanently and passes `:stream="currentStream"`. Consequently, `VideoPlayerModal.vue`'s `onUnmounted()` hook **never fires** when the modal closes (`currentStream.value = null`).

2. **Premise 2 (Flaw in `initPlayer()` and Current Watcher)**:
   When `props.stream` transitions from a stream object to `null`, `watch(() => props.stream)` invokes `initPlayer()`.
   `initPlayer()` starts with line 154: `if (!props.stream || !artContainer.value) return`.
   Because `props.stream` is `null`, it returns immediately.
   Lines 160–163 (`playerInstance.destroy(false)`) are never reached.
   Because `onUnmounted()` does not run, `playerInstance` is **never destroyed and never paused**.
   Artplayer's underlying HTMLVideoElement and HLS worker continue to stream and decode audio in the background indefinitely while the user browses other parts of the site.

3. **Premise 3 (Timing Race on Modal Open)**:
   When `stream` changes from `null` to a stream object, `watch(() => props.stream)` fires immediately.
   Because `<div v-if="stream">` was not in the DOM, Vue must patch the DOM to mount `artContainer`.
   In current code, `watch` runs without `await nextTick()`. `artContainer.value` is `null`, causing `initPlayer()` to exit at line 154 without instantiating Artplayer.
   Therefore, awaiting `nextTick()` before calling `initPlayer()` is strictly mandatory.

4. **Premise 4 (Audio Leak in Iframe Players)**:
   For `iframe` streams (DU server / external embeds), during the 200ms `<Transition name="md3-player-modal">` leave transition, the `<iframe>` element remains in the DOM as part of the leaving container. If not blanked out, its audio will continue to play for 200ms. Blanking `iframe.src = 'about:blank'` when `props.stream` becomes `null` stops iframe audio in 0ms.

5. **Premise 5 (Window Listener Pollution)**:
   `onMounted` attaches `mousemove` and `keydown` listeners to `window`. Because the component remains mounted permanently, these listeners remain globally active even when the modal is closed (`stream = null`).
   Moving the mouse in the top 90px triggers `showControls()` and sets unnecessary timers.
   Pressing keys 'N', 'P', or 'E' anywhere in the application invokes episode actions or toggles drawer state.
   Dynamically attaching listeners when `stream` is truthy and detaching them when `stream` is `null`, paired with early guards `if (!props.stream) return`, completely eliminates event pollution.

---

## 3. Caveats

1. **Scope Boundary**:
   This investigation is strictly scoped to `web/src/components/VideoPlayerModal.vue`. The removal of `v-if="currentStream"` in `web/src/App.vue` is coordinated by Explorer `teamwork_explorer_m1_r2_1`.
2. **Third-party Iframe Security Restrictions**:
   Cross-origin iframes cannot be paused via `postMessage` without knowing their proprietary messaging protocol. Blanking `iframeEl.src = 'about:blank'` upon modal close is the universal browser-standard mechanism to kill audio and script execution synchronously.
3. **Explorer Read-Only Constraint**:
   Per project rules, no modifications have been made directly to `web/src/components/VideoPlayerModal.vue`. All modifications are provided as a unified patch and replacement file in this agent's directory.

---

## 4. Conclusion & Recommendations

### Summary of Answers to Task Questions:
1. **Transition Exit Animation**:
   `<Transition name="md3-player-modal">` on `<div v-if="stream">` works correctly. It holds the modal in the DOM for exactly 200ms (150ms under reduced motion) with an asymmetric emphasized accelerate curve (`cubic-bezier(0.3, 0.0, 0.8, 0.15)`), fading out `opacity: 1 -> 0`.
2. **Artplayer & Iframe Cleanup**:
   - Currently, `destroyPlayer()` does **not** exist, and `playerInstance.destroy()` is skipped when `stream` becomes null.
   - Currently, playback is **not** paused, causing indefinite audio leakage in Artplayer and 200ms audio leakage in iframes.
   - Template bindings and watchers require defensive guards and `await nextTick()` to prevent initialization failures and global hotkey pollution.

### Required Adjustments for Worker M1

Worker M1 should apply the following precise changes to `web/src/components/VideoPlayerModal.vue`:

#### 1. Add `iframeEl` ref and dedicated `destroyPlayer()` function
```typescript
const artContainer = ref<HTMLDivElement | null>(null)
const iframeEl = ref<HTMLIFrameElement | null>(null)
let playerInstance: Artplayer | null = null

function destroyPlayer() {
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
```

#### 2. Manage Global Window Event Listeners Dynamically
```typescript
function attachGlobalListeners() {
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
}

function handleKeyDown(e: KeyboardEvent) {
  if (!props.stream) return
  // Only when Artplayer has not already consumed the key.
  if ((e.target as HTMLElement)?.tagName === 'INPUT') return
  if (e.key.toLowerCase() === 'n') {
    goNextEpisode()
  } else if (e.key.toLowerCase() === 'p') {
    goPrevEpisode()
  } else if (e.key.toLowerCase() === 'e') {
    showEpisodeDrawer.value = !showEpisodeDrawer.value
  }
}
```

#### 3. Update `watch(() => props.stream)`
```typescript
watch(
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
)
```

#### 4. Update Lifecycle Hooks
```typescript
onMounted(() => {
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
})
```

#### 5. Template Null-Guards and Iframe Ref
- Line 406: `v-if="stream?.type === 'iframe'"`
- Line 428: `v-if="stream?.type !== 'iframe'"`
- Line 434–441:
```vue
        <!-- Iframe Player (DU / Abyss Streams) -->
        <iframe
          v-else-if="stream"
          ref="iframeEl"
          :key="stream.url"
          :src="stream.url"
          class="w-full h-full border-0"
          allow="accelerometer; autoplay; clipboard-write; encrypted-media; gyroscope; picture-in-picture; fullscreen"
          allowfullscreen
        />
```

### Ready-to-Use Artifacts for Worker M1:
- **Unified Patch**: `c:\Users\heiznerd nguyen\Documents\NekoStream-CLI\.agents\teamwork\teamwork_explorer_m1_r2_3\proposed_VideoPlayerModal.patch`
- **Complete Replacement File**: `c:\Users\heiznerd nguyen\Documents\NekoStream-CLI\.agents\teamwork\teamwork_explorer_m1_r2_3\proposed_VideoPlayerModal.vue`

---

## 5. Verification Method

To independently verify these findings:

1. **Verify Vue SFC Compilation with proposed changes**:
```powershell
node .agents/teamwork/teamwork_explorer_m1_r2_3/test_sfc_compile.cjs
```
- **Expected Result**: `Parsed errors: []`, `Template errors: []`, exit 0.

2. **Verify Modal Lifecycle, Audio Cutoff & Listener Safety Simulation**:
```powershell
node .agents/teamwork/teamwork_explorer_m1_r2_3/test_player_lifecycle.cjs
```
- **Expected Result**:
  - `Player pause called: true`
  - `Player destroy called: true`
  - `Iframe blanked immediately: true`
  - `Listeners attached: false` when `stream` is null.

3. **Verify Full Application Build & Typecheck**:
After Worker applies the patch:
```powershell
npm --prefix web run build
npx --prefix web vue-tsc --noEmit
```
- **Expected Result**: 0 errors, exit 0.

4. **Invalidation Conditions**:
This analysis is invalidated only if:
- It can be shown that `Artplayer` automatically pauses and destroys itself when a parent component prop changes to `null` without calling `destroy()` or `pause()`. (Refuted by Artplayer API specification).
- Or `artContainer.value` is guaranteed to be non-null in a pre-flush watcher before Vue mounts the `<div v-if="stream">` element. (Refuted by `test_watch_artcontainer.cjs`).
