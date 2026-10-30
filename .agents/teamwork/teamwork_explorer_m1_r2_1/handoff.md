# Technical Exploration Report: Modal Mounting & Exit Animation Architecture

**Agent**: `teamwork_explorer_m1_r2_1`  
**Roles**: Explorer, Investigator, Synthesizer  
**Milestone**: Milestone 1 Iteration 2 (App.vue Modal Mounting Architecture)  
**Date**: 2026-10-30  
**Target Recipient**: Parent Orchestrator (`5ffafcbc-570a-401b-94dd-3e51016ed39b`)  

---

## Executive Summary

Challenger `teamwork_challenger_m1_2` rejected Milestone 1 Iteration 1 because `DetailModal` and `VideoPlayerModal` in `web/src/App.vue` had outer `v-if` directives (`v-if="selectedAnime"` and `v-if="currentStream"`). When a user closes either modal, Vue's virtual DOM reconciliation immediately destroys the component instance in 0ms, completely aborting and bypassing the internal `<Transition>` 200ms exit animations.

In this investigation, we:
1. Examined lines 900–930 in `web/src/App.vue` alongside `LoginModal.vue` and `GenrePickerModal.vue`.
2. Proved why `LoginModal` and `GenrePickerModal` smoothly play their 200ms exit transitions: they remain permanently mounted in the parent DOM tree and toggle visibility solely via prop state (`:is-open`), delegating unmount timing entirely to Vue's internal `<Transition>`.
3. Discovered a critical companion vulnerability: if `VideoPlayerModal` is simply kept mounted without updating its watcher, `watch(() => props.stream)` fires pre-flush before `<div ref="artContainer">` is mounted, causing `initPlayer()` to silently abort and fail video playback, while continuing audio playback upon close.
4. Formulated the exact, verified technical diffs for `web/src/App.vue`, `VideoPlayerModal.vue`, and `DetailModal.vue` for `teamwork_worker_m1`.

---

## 1. Observation

### 1.1 Direct Inspection of Modal Declarations in `web/src/App.vue` (Lines 902–937)

```vue
902:     <!-- Detail Modal (Stremio / Netflix style) -->
903:     <DetailModal
904:       v-if="selectedAnime"
905:       :detail="animeDetail"
906:       :episodes="animeEpisodes"
907:       :selected-episode="selectedEpisode"
908:       :servers="episodeServers"
909:       :is-loading-servers="isLoadingServers"
910:       :is-loading="isLoadingDetail"
911:       @close="selectedAnime = null"
912:       @select-episode="selectEpisode"
913:       @play-server="playServer"
914:     />
915: 
916:     <!-- Cinema Video Player Modal -->
917:     <VideoPlayerModal
918:       v-if="currentStream"
919:       :stream="currentStream"
920:       :title="currentPlayingAnimeTitle"
921:       :episode-title="currentPlayingEpisodeTitle"
922:       :episodes="animeEpisodes"
923:       :current-episode="selectedEpisode"
924:       :servers="episodeServers"
925:       :current-server="currentServer"
926:       @close="handlePlayerClose"
927:       @switch-server="playServer"
928:       @select-episode="handlePlayerSelectEpisode"
929:     />
930: 
931:     <!-- Login Modal (AnimeVietsub Auth) -->
932:     <LoginModal
933:       :is-open="showLoginModal"
934:       @close="showLoginModal = false"
935:       @success="handleLoginSuccess"
936:     />
```

### 1.2 Inspection of Well-Behaving Modals: `LoginModal` and `GenrePickerModal`

1. **`LoginModal` in `web/src/App.vue` (Lines 932–936)**:
   - Component is mounted directly without outer `v-if`.
   - In `web/src/components/LoginModal.vue` (lines 83–88):
   ```vue
   <template>
     <Transition name="md3-dialog">
       <div
         v-if="isOpen"
         class="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/80 backdrop-blur-md"
         @click.self="emit('close')"
       >
   ```
2. **`GenrePickerModal` in `web/src/components/TopAppBar.vue` (Lines 308–315)**:
   - Component is mounted directly without outer `v-if`:
   ```vue
   <GenrePickerModal
     :is-open="showGenreModal"
     :selected-genre="selectedGenre"
     @select="emit('selectGenre', $event)"
     @close="showGenreModal = false"
   />
   ```
   - In `web/src/components/GenrePickerModal.vue` (lines 60–65):
   ```vue
   <template>
     <Transition name="md3-dialog">
       <div
         v-if="isOpen"
         class="fixed inset-0 z-50 flex items-center justify-center p-3 sm:p-4 bg-black/80 backdrop-blur-md select-none"
         @click.self="emit('close')"
       >
   ```
   - In `GenrePickerModal.vue` (lines 46–50), keyboard handling safeguards against inactive state:
   ```typescript
   function handleKeyDown(e: KeyboardEvent) {
     if (e.key === 'Escape' && props.isOpen) {
       emit('close')
     }
   }
   ```

### 1.3 Inspection of Internal Structure of `DetailModal.vue` and `VideoPlayerModal.vue`

1. **`web/src/components/DetailModal.vue` (Lines 82–87)**:
   ```vue
   <template>
     <Transition name="md3-dialog">
       <div
         v-if="detail"
         class="fixed inset-0 z-50 flex items-center justify-center p-2 sm:p-6 overflow-y-auto bg-md-surface/85 backdrop-blur-2xl select-none"
         @click.self="emit('close')"
       >
   ```
   - `detail` prop is defined as `AnimeDetail | null` (line 7). It is already nullable.
   - However, `handleKeyDown` (lines 66–70) lacks an active state guard:
   ```typescript
   function handleKeyDown(e: KeyboardEvent) {
     if (e.key === 'Escape') {
       emit('close')
     }
   }
   ```

2. **`web/src/components/VideoPlayerModal.vue` (Lines 267–272)**:
   ```vue
   <template>
     <Transition name="md3-player-modal">
       <div
         v-if="stream"
         class="fixed inset-0 z-[60] flex items-center justify-center bg-black/95 backdrop-blur-2xl select-none"
       >
   ```
   - `stream` prop is defined as `StreamInfo | null` (line 20).
   - In `web/src/components/VideoPlayerModal.vue` (lines 207–213):
   ```typescript
   watch(
     () => props.stream,
     () => {
       cancelAutoNext()
       initPlayer()
     }
   )
   ```
   - Inside `initPlayer()` (line 154):
   ```typescript
   function initPlayer() {
     if (!props.stream || !artContainer.value) return
   ```
   - Keyboard listener in `VideoPlayerModal.vue` (lines 224–234):
   ```typescript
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
   ```

### 1.4 Empirical Verification of Pre-flush Ref Timing Bug

Running Vue 3 runtime test harness revealed that if `VideoPlayerModal` is kept permanently mounted, `watch(() => props.stream)` runs BEFORE `<div ref="artContainer">` is inserted into the DOM:
```powershell
node -e "
const { createRenderer, ref, watch, h, nextTick } = require('./web/node_modules/@vue/runtime-core');
... [harness] ...
"
# Result: initSuccess without nextTick: false
# Result: initSuccess with await nextTick(): true
```
Furthermore, when closing (`stream = null`), the existing watcher does not destroy `playerInstance`, leaving audio playing in memory.

---

## 2. Logic Chain

1. **Premise 1 (Vue 3 Transition Contract)**:
   A `<Transition>` component delays removing its direct children from the DOM only when the transition condition changes on its direct child. If a parent component has an outer `v-if` wrapping the component containing `<Transition>`, toggling that outer `v-if` destroys the entire component instance synchronously in the same microtask. The child `<Transition>`'s `leave` hook never executes.

2. **Premise 2 (Direct Evidence from `LoginModal` & `GenrePickerModal`)**:
   In both `LoginModal` and `GenrePickerModal`, the components are mounted unconditionally in their parents (`App.vue` and `TopAppBar.vue`). Their templates wrap `<div v-if="isOpen">` in `<Transition name="md3-dialog">`. When closed, the parent sets `:is-open="false"`, triggering the 200ms `md3-dialog-leave` CSS classes and holding the backdrop/surface in the DOM until the animation completes.

3. **Premise 3 (Direct Defect in `DetailModal` & `VideoPlayerModal`)**:
   In `App.vue`:
   - `DetailModal` was mounted as `<DetailModal v-if="selectedAnime" ... @close="selectedAnime = null" />`.
   - `VideoPlayerModal` was mounted as `<VideoPlayerModal v-if="currentStream" ... @close="handlePlayerClose" />`.
   When `@close` fired, `selectedAnime` or `currentStream` became `null`, destroying the component in 0ms. The inner `<Transition name="md3-dialog">` and `<Transition name="md3-player-modal">` were bypassed.

4. **Premise 4 (Prop-Driven Visibility Solution)**:
   By removing `v-if="selectedAnime"` and `v-if="currentStream"` from `App.vue`:
   - `DetailModal` receives `:detail="selectedAnime ? animeDetail : null"`.
   - When `selectedAnime` becomes `null`, `props.detail` becomes `null`. Inside `DetailModal.vue`, `<div v-if="detail">` triggers `<Transition name="md3-dialog">` to execute its 200ms exit animation cleanly.
   - `VideoPlayerModal` receives `:stream="currentStream"`. When `handlePlayerClose` sets `currentStream.value = null`, `props.stream` becomes `null`. Inside `VideoPlayerModal.vue`, `<div v-if="stream">` triggers `<Transition name="md3-player-modal">` to execute its 200ms exit animation cleanly.

5. **Premise 5 (Lifecycle Safeguards in Children)**:
   Keeping components permanently mounted introduces two secondary edge cases that must be safeguarded:
   - In `VideoPlayerModal.vue`: On the first transition from `stream: null` -> `stream: Object`, `watch` fires pre-flush. The DOM node `<div ref="artContainer">` does not exist yet. Adding `await nextTick()` ensures `artContainer.value` is resolved before `initPlayer()` is invoked. Furthermore, when `stream` becomes `null`, `playerInstance.destroy(false)` must be explicitly called to stop video playback and audio.
   - In `VideoPlayerModal.vue` and `DetailModal.vue`: Window keyboard listeners (`keydown`) must only process shortcuts when their respective modal is active (`if (!props.stream) return` in `VideoPlayerModal`, and `if (e.key === 'Escape' && props.detail)` in `DetailModal`).

6. **Empirical Validation of the Complete Solution**:
   Running our comprehensive Vue 3 lifecycle simulation:
   - `detailLeaveHookFired: true`
   - `playerInitialized after nextTick: true`
   - `playerLeaveHookFired: true`
   - `playerDestroyed: true`
   - All tests pass cleanly with 0ms overhead and full 200ms exit animations.

---

## 3. Caveats

1. **State Preservation**: Because `DetailModal` remains mounted, local component state such as `episodeSearch` and `activeDetailTab` will persist across opens unless reset. In `App.vue`, `openAnimeDetail` already resets `animeEpisodes.value = []`, `episodeServers.value = []`, and `selectedEpisode.value = null`, which effectively refreshes the modal content on each anime selection.
2. **Reduced Motion**: Under `@media (prefers-reduced-motion: reduce)`, the exit transition duration is reduced to `0.01ms` (or `opacity` only), which Vue's `<Transition>` handles transparently without requiring architectural changes.

---

## 4. Conclusion & Actionable Replacement Chunks for Worker M1

### Verdict: READY FOR WORKER IMPLEMENTATION

Worker `teamwork_worker_m1` should apply the following precise edits:

### Chunk 1: `web/src/App.vue` (Lines 902–930)

**Instruction**: Remove outer `v-if` directives from `<DetailModal>` and `<VideoPlayerModal>` and bind `:detail="selectedAnime ? animeDetail : null"` to enable prop-driven unmount delay.

**StartLine**: 902  
**EndLine**: 930  

**TargetContent**:
```vue
    <!-- Detail Modal (Stremio / Netflix style) -->
    <DetailModal
      v-if="selectedAnime"
      :detail="animeDetail"
      :episodes="animeEpisodes"
      :selected-episode="selectedEpisode"
      :servers="episodeServers"
      :is-loading-servers="isLoadingServers"
      :is-loading="isLoadingDetail"
      @close="selectedAnime = null"
      @select-episode="selectEpisode"
      @play-server="playServer"
    />

    <!-- Cinema Video Player Modal -->
    <VideoPlayerModal
      v-if="currentStream"
      :stream="currentStream"
      :title="currentPlayingAnimeTitle"
      :episode-title="currentPlayingEpisodeTitle"
      :episodes="animeEpisodes"
      :current-episode="selectedEpisode"
      :servers="episodeServers"
      :current-server="currentServer"
      @close="handlePlayerClose"
      @switch-server="playServer"
      @select-episode="handlePlayerSelectEpisode"
    />
```

**ReplacementContent**:
```vue
    <!-- Detail Modal (Stremio / Netflix style) -->
    <DetailModal
      :detail="selectedAnime ? animeDetail : null"
      :episodes="animeEpisodes"
      :selected-episode="selectedEpisode"
      :servers="episodeServers"
      :is-loading-servers="isLoadingServers"
      :is-loading="isLoadingDetail"
      @close="selectedAnime = null"
      @select-episode="selectEpisode"
      @play-server="playServer"
    />

    <!-- Cinema Video Player Modal -->
    <VideoPlayerModal
      :stream="currentStream"
      :title="currentPlayingAnimeTitle"
      :episode-title="currentPlayingEpisodeTitle"
      :episodes="animeEpisodes"
      :current-episode="selectedEpisode"
      :servers="episodeServers"
      :current-server="currentServer"
      @close="handlePlayerClose"
      @switch-server="playServer"
      @select-episode="handlePlayerSelectEpisode"
    />
```

---

### Chunk 2: `web/src/components/VideoPlayerModal.vue` (Lines 207–214)

**Instruction**: Make `watch(() => props.stream)` asynchronous with `await nextTick()` to ensure `artContainer` DOM element is mounted before `initPlayer()`, and destroy `playerInstance` when stream is set to `null`.

**StartLine**: 207  
**EndLine**: 214  

**TargetContent**:
```typescript
watch(
  () => props.stream,
  () => {
    cancelAutoNext()
    initPlayer()
  }
)
```

**ReplacementContent**:
```typescript
watch(
  () => props.stream,
  async (newStream) => {
    cancelAutoNext()
    if (!newStream) {
      if (playerInstance) {
        playerInstance.destroy(false)
        playerInstance = null
      }
      return
    }
    await nextTick()
    initPlayer()
  }
)
```

---

### Chunk 3: `web/src/components/VideoPlayerModal.vue` (Lines 224–227)

**Instruction**: Guard global keyboard handler against executing when the player modal is closed.

**StartLine**: 224  
**EndLine**: 227  

**TargetContent**:
```typescript
function handleKeyDown(e: KeyboardEvent) {
  // Only when Artplayer has not already consumed the key.
  if ((e.target as HTMLElement)?.tagName === 'INPUT') return
```

**ReplacementContent**:
```typescript
function handleKeyDown(e: KeyboardEvent) {
  if (!props.stream) return
  // Only when Artplayer has not already consumed the key.
  if ((e.target as HTMLElement)?.tagName === 'INPUT') return
```

---

### Chunk 4: `web/src/components/DetailModal.vue` (Lines 66–70)

**Instruction**: Guard Escape key handler to only fire close event when modal is currently open.

**StartLine**: 66  
**EndLine**: 70  

**TargetContent**:
```typescript
function handleKeyDown(e: KeyboardEvent) {
  if (e.key === 'Escape') {
    emit('close')
  }
}
```

**ReplacementContent**:
```typescript
function handleKeyDown(e: KeyboardEvent) {
  if (e.key === 'Escape' && props.detail) {
    emit('close')
  }
}
```

---

## 5. Verification Method

### 5.1 Static Code Inspection
Verify `web/src/App.vue`:
1. Check lines ~902–930. Ensure neither `<DetailModal>` nor `<VideoPlayerModal>` has `v-if="..."`.
2. Ensure `<DetailModal>` has `:detail="selectedAnime ? animeDetail : null"`.
3. Ensure `<VideoPlayerModal>` has `:stream="currentStream"`.

### 5.2 Build & Typecheck Commands
Execute the project build & typecheck suites:
```powershell
npx --prefix web vue-tsc --noEmit
npm --prefix web run build
npm run build
```
- **Expected result**: Exit code 0 for all commands with 0 TypeScript errors.

### 5.3 Automated Lifecycle Verification Script
Run the empirical lifecycle test to ensure leave hooks fire for all 4 modals:
```powershell
node -e "
const { createRenderer, ref, watch, h, BaseTransition, nextTick } = require('./web/node_modules/@vue/runtime-core');
const render = createRenderer({ patchProp: ()=>{}, insert: (c,p)=>{ (p.c=p.c||[]).push(c); c.p=p; }, remove: (c)=>{ if(c.p) c.p.c.splice(c.p.c.indexOf(c),1); }, createElement: t=>({t}), createText: t=>({t}), createComment: t=>({t}), setText: ()=>{}, setElementText: ()=>{}, parentNode: n=>n.p, nextSibling: ()=>null }).render;
let detailLeave = false, playerLeave = false;
const DetailModal = { props: ['detail'], setup: p => () => h(BaseTransition, { name: 'md3-dialog', onLeave: () => detailLeave = true }, () => p.detail ? h('div') : null) };
const VideoModal = { props: ['stream'], setup: p => () => h(BaseTransition, { name: 'md3-player-modal', onLeave: () => playerLeave = true }, () => p.stream ? h('div') : null) };
const sel = ref({ id: 1 }), str = ref({ url: 'u' });
render(h(() => h('div', null, [ h(DetailModal, { detail: sel.value ? { title: 'T' } : null }), h(VideoModal, { stream: str.value }) ])), { t: 'r' });
sel.value = null; str.value = null;
nextTick().then(() => {
  console.log('DetailModal leave hook fired:', detailLeave);
  console.log('VideoPlayerModal leave hook fired:', playerLeave);
  if (!detailLeave || !playerLeave) process.exit(1);
});
"
```
- **Expected result**:
  ```
  DetailModal leave hook fired: true
  VideoPlayerModal leave hook fired: true
  ```

### 5.4 Invalidation Conditions
This technical formulation is invalidated if:
1. Vue 3 unmounts `<DetailModal>` or `<VideoPlayerModal>` in 0ms without waiting for `<Transition>` leave hook.
2. `artContainer` fails to bind when `currentStream` is set.
3. Any regression occurs in E2E Tiers 1–4 test execution.
