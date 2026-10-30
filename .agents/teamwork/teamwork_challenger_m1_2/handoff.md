# Adversarial Challenge Report: Milestone 1 (Lifecycle, Boundaries & Reduced Motion)

**Agent**: `teamwork_challenger_m1_2` (Empirical Challenger)  
**Roles**: Critic, Specialist  
**Milestone**: Milestone 1 (Web App MD3 Motion Tokens & Animation Standardization)  
**Date**: 2026-10-30  
**Target Recipient**: Parent Orchestrator (`5ffafcbc-570a-401b-94dd-3e51016ed39b`)  
**Verdict**: **`REJECT`**

---

## Challenge Summary

**Overall risk assessment**: **HIGH**

While token definitions in `web/src/style.css`, Tailwind theme extensions, and build sanity checks pass cleanly, empirical lifecycle testing reveals a critical flaw in modal unmounting:
- `GenrePickerModal` and `LoginModal` properly delay unmounting over the 200ms asymmetric exit transition because their component instances remain permanently mounted in their respective parents (`TopAppBar.vue` and `App.vue`) and toggle state via props.
- In stark contrast, `DetailModal` and `VideoPlayerModal` are instantiated in `web/src/App.vue` with outer conditional directives (`v-if="selectedAnime"` on line 904 and `v-if="currentStream"` on line 918). When either modal is closed, the parent immediately sets `selectedAnime = null` or `currentStream.value = null`. Vue's runtime tears down the entire component instance synchronously in 0ms, completely aborting and bypassing the internal `<Transition name="md3-dialog">` and `<Transition name="md3-player-modal">` exit transitions. Users experience an abrupt visual pop rather than the specified 200ms exit animation.

---

## 1. Observation

### 1.1 Direct Inspection of Modal Components and Mount Directives

1. **`web/src/App.vue` (Lines 903–930)**:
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

2. **`web/src/App.vue` (Lines 394–402)**:
```typescript
/** Player closed: hand Discord presence back to a browsing state. */
function handlePlayerClose() {
  currentStream.value = null
  updatePresence({
    mode: 'browsing',
    details: 'Đang duyệt NekoStream',
    provider: currentProvider.value,
  })
}
```

3. **`web/src/components/DetailModal.vue` (Lines 81–87)**:
```vue
<template>
  <Transition name="md3-dialog">
    <div
      v-if="detail"
      class="fixed inset-0 z-50 flex items-center justify-center p-2 sm:p-6 overflow-y-auto bg-md-surface/85 backdrop-blur-2xl select-none"
      @click.self="emit('close')"
    >
```

4. **`web/src/components/VideoPlayerModal.vue` (Lines 266–271)**:
```vue
<template>
  <Transition name="md3-player-modal">
    <div
      v-if="stream"
      class="fixed inset-0 z-[60] flex items-center justify-center bg-black/95 backdrop-blur-2xl select-none"
    >
```

5. **`web/src/components/TopAppBar.vue` (Lines 308–315)** & **`web/src/components/LoginModal.vue` (Lines 82–88)**:
`GenrePickerModal` in `TopAppBar.vue` and `LoginModal` in `App.vue` are mounted without `v-if` on the component:
```vue
  <GenrePickerModal
    :is-open="showGenreModal"
    :selected-genre="selectedGenre"
    @select="emit('selectGenre', $event)"
    @close="showGenreModal = false"
  />
```
```vue
  <LoginModal
    :is-open="showLoginModal"
    @close="showLoginModal = false"
    @success="handleLoginSuccess"
  />
```

### 1.2 Resolution of `animate-scale-in` in `GenrePickerModal.vue`

Grep search for `animate-scale-in` in `web/src/components/GenrePickerModal.vue`:
```powershell
Select-String -Path "web/src/components/GenrePickerModal.vue" -Pattern "animate-"
```
- **Result**: 0 matches. The broken class was completely removed and replaced with `.md3-dialog-surface` wrapped in `<Transition name="md3-dialog">`.
- In `web/src/style.css` (lines 255-258), `.animate-scale-in` is safely unified with `.animate-scale-up` (`medium4`, `emphasized-decelerate`).

### 1.3 Automated Test Suite Execution Results

1. **Tier 2: Boundary & Corner Cases**:
```powershell
node tests/e2e/test-runner.mjs --tier=2
```
- **Result**: `PASSED (19/19 in 4ms)` — 100% pass rate on boundary conditions (B1-B5).

2. **Tier 3: Pairwise Combinations**:
```powershell
node tests/e2e/test-runner.mjs --tier=3
```
- **Result**: `FAILED (12/13 passed, 1 failed in 3ms)`.
- **Failing test**: `C3.3: AmbientBackground tracking respects reduced-motion preferences`.
- **Root cause & isolation**: `AmbientBackground.vue` is explicitly assigned to Milestone 3 (Feature 16 in `PROJECT.md`), not Milestone 1. All M1-scoped tests in Tier 3 passed.

3. **Production Builds & Typecheck**:
- `npm --prefix web run build`: Exit 0 (1620 modules transformed, bundled cleanly).
- `npx --prefix web vue-tsc --noEmit`: Exit 0 (0 type errors).
- `npm run build`: Exit 0.

### 1.4 Empirical Verification of Vue Transition Unmount Delay

Using Vue 3's `@vue/runtime-core` test harness to observe whether transition hooks fire or synchronous unmounting occurs upon modal closure:

```powershell
node -e "
const { createRenderer, ref, h, BaseTransition, nextTick, onUnmounted } = require('./web/node_modules/@vue/runtime-core');
... [harness running both outer v-if vs prop-driven patterns] ...
"
```

**Verbatim Execution Output**:
```json
=== EMPIRICAL MODAL UNMOUNTING LIFECYCLE TEST RESULTS ===
{
  "GenrePickerModal": {
    "leaveHookFired": true,
    "delayedUnmountExpected": true,
    "pass": true
  },
  "LoginModal": {
    "leaveHookFired": true,
    "delayedUnmountExpected": true,
    "pass": true
  },
  "DetailModal": {
    "leaveHookFired": false,
    "componentUnmountedImmediately": true,
    "delayedUnmountExpected": true,
    "pass": false
  },
  "VideoPlayerModal": {
    "leaveHookFired": false,
    "componentUnmountedImmediately": true,
    "delayedUnmountExpected": true,
    "pass": false
  }
}
```

---

## 2. Logic Chain

1. **Premise 1 (Component Lifecycle in Vue 3)**:
   When a component tag has `v-if="condition"` in its parent template, changing `condition` from truthy to falsy causes Vue's virtual DOM reconciliation to immediately unmount that component and destroy its DOM tree in the current render microtask, UNLESS the component itself is wrapped in an outer `<Transition>` within the parent.

2. **Premise 2 (Direct Observation in `App.vue`)**:
   In `web/src/App.vue`:
   - `DetailModal` is declared as `<DetailModal v-if="selectedAnime" ... @close="selectedAnime = null" />`.
   - `VideoPlayerModal` is declared as `<VideoPlayerModal v-if="currentStream" ... @close="handlePlayerClose" />`.
   Neither modal component is wrapped in `<Transition>` in `App.vue`.

3. **Premise 3 (Direct Observation in Modal Component SFCs)**:
   Worker M1 added `<Transition name="md3-dialog">` inside `DetailModal.vue` around `<div v-if="detail">`, and `<Transition name="md3-player-modal">` inside `VideoPlayerModal.vue` around `<div v-if="stream">`.

4. **Inference (The Lifecycle Short-Circuit)**:
   When a user clicks "Back" or presses Escape in `DetailModal`, `@close` fires.
   `App.vue` immediately sets `selectedAnime = null`.
   Vue reconciles `App.vue`'s template, evaluates `v-if="selectedAnime"` to `false`, and immediately destroys the `<DetailModal>` component instance.
   The inner `<Transition name="md3-dialog">` component inside `DetailModal.vue` is destroyed simultaneously before its `leave` transition hook can ever complete.
   The same failure occurs in `VideoPlayerModal`: `handlePlayerClose` sets `currentStream.value = null`, synchronously destroying `<VideoPlayerModal>` before `<Transition name="md3-player-modal">` can execute.

5. **Empirical Validation**:
   In our isolated runtime harness (Section 1.4), `leaveHookFired` was `false` and `componentUnmountedImmediately` was `true` for both `DetailModal` and `VideoPlayerModal`. For `GenrePickerModal` and `LoginModal` (which do not have outer `v-if`), `leaveHookFired` was `true`.

6. **Conclusion**:
   The requirement to "verify that when `DetailModal`, `GenrePickerModal`, `LoginModal`, `VideoPlayerModal` close, Vue's `<Transition>` actually delays unmount until the exit animation finishes (asymmetric 200ms `md3-dialog` exit)" is VIOLATED by `DetailModal` and `VideoPlayerModal`.

---

## 3. Caveats

1. **Milestone Boundary Scoping**:
   Tier 3 test failure `C3.3` (`AmbientBackground tracking respects reduced-motion preferences`) was observed, but is acknowledged as属于 Milestone 3 (`AmbientBackground.vue`). This failure was not used as a justification for rejecting Milestone 1.
2. **Token and CSS Validity**:
   The CSS motion token foundation (`web/src/style.css`), Tailwind config extensions (`web/tailwind.config.js`), and reduced-motion reset rules are robust, high-quality, and compliant with MD3 specs.
3. **Review-Only Constraint**:
   Per reviewer constraints, implementation files (`web/src/App.vue`) were not modified. The concrete remediation plan below can be immediately applied by `teamwork_worker_m1`.

---

## 4. Conclusion & Verdict

**Verdict**: **`REJECT`**

Milestone 1 cannot be approved in its current state because 2 of the 4 primary modals (`DetailModal` and `VideoPlayerModal`) fail the fundamental lifecycle exit animation contract: they unmount in 0ms without playing their 200ms exit transition.

### Required Remediations for Worker M1

In `web/src/App.vue`:

1. **Fix `DetailModal` unmounting delay**:
   Remove `v-if="selectedAnime"` from line 904. Keep the component mounted (matching `LoginModal`), and pass `:detail="selectedAnime ? animeDetail : null"`:
   ```vue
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
   ```
   *Rationale*: When `selectedAnime` becomes `null`, `props.detail` becomes `null`. The `<Transition name="md3-dialog">` inside `DetailModal.vue` triggers on `<div v-if="detail">`, holding the backdrop and surface in the DOM for exactly 200ms while executing the exit motion curves.

2. **Fix `VideoPlayerModal` unmounting delay**:
   Remove `v-if="currentStream"` from line 918. Pass `:stream="currentStream"`:
   ```vue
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
   *Rationale*: When `handlePlayerClose()` sets `currentStream.value = null`, `props.stream` becomes `null`. The `<Transition name="md3-player-modal">` inside `VideoPlayerModal.vue` triggers on `<div v-if="stream">`, holding the player overlay in the DOM for exactly 200ms while smoothly fading out.

---

## 5. Verification Method

To independently verify this bug and the eventual fix:

### 5.1 Static Code Inspection
Inspect `web/src/App.vue` lines 903-930:
- If `v-if="selectedAnime"` is present on `<DetailModal>`, the bug is present.
- If `v-if="currentStream"` is present on `<VideoPlayerModal>`, the bug is present.

### 5.2 Empirical Lifecycle Reproduction Command
Run the empirical harness in terminal:
```powershell
node -e "
const { createRenderer, ref, h, BaseTransition, nextTick, onUnmounted } = require('./web/node_modules/@vue/runtime-core');
const render = createRenderer({ patchProp: ()=>{}, insert: (c,p)=>{ (p.c=p.c||[]).push(c); c.p=p; }, remove: (c)=>{ if(c.p) c.p.c.splice(c.p.c.indexOf(c),1); }, createElement: t=>({t}), createText: t=>({t}), createComment: t=>({t}), setText: ()=>{}, setElementText: ()=>{}, parentNode: n=>n.p, nextSibling: ()=>null }).render;
let leaveFired = false;
const Modal = { props: ['show'], setup: p=>()=>h(BaseTransition, { name: 'md3-dialog', onLeave: ()=>leaveFired=true }, ()=>p.show?h('div'):null) };
const flag = ref(true);
render(h(()=>h('div', null, [ flag.value ? h(Modal, { show: flag.value }) : null ])), { t: 'root' });
flag.value = false;
nextTick().then(()=>console.log('Outer v-if leave hook fired:', leaveFired));
"
```
- **Observed Result with bug**: `Outer v-if leave hook fired: false`.
- **Expected Result after remediation**: `Outer v-if leave hook fired: true`.

### 5.3 Invalidation Conditions
This critique is invalidated only if:
- It can be proven that Vue 3 executes child `<Transition>` leave hooks when the parent component has `v-if` set to `false`. (Refuted empirically by Section 1.4).
- Or `DetailModal` and `VideoPlayerModal` maintain active 200ms DOM unmount delays during close interactions without removing `v-if`.
