# Handoff Report: Technical Implementation Strategy for Modal Enter & Exit Transitions

**Agent**: `teamwork_explorer_m1_2`  
**Milestone**: Milestone 1 (Modals & Dialogs)  
**Date**: 2026-10-30  
**Target Recipient**: Milestone 1 Worker (`teamwork_worker_m1`) / Orchestrator  

---

## 1. Observation

### 1.1 Direct Codebase Observations

#### Observation 1: DetailModal Unmounting in `web/src/App.vue:903-914` & `web/src/components/DetailModal.vue:81-89`
In `App.vue`:
```vue
903:     <!-- Detail Modal (Stremio / Netflix style) -->
904:     <DetailModal
905:       v-if="selectedAnime"
906:       :detail="animeDetail"
907:       :episodes="animeEpisodes"
908:       :selected-episode="selectedEpisode"
909:       :servers="episodeServers"
910:       :is-loading-servers="isLoadingServers"
911:       :is-loading="isLoadingDetail"
912:       @close="selectedAnime = null"
913:       @select-episode="selectEpisode"
914:       @play-server="playServer"
915:     />
```
In `DetailModal.vue`:
```vue
81: <template>
82:   <div
83:     v-if="detail"
84:     class="fixed inset-0 z-50 flex items-center justify-center p-2 sm:p-6 overflow-y-auto bg-md-surface/85 backdrop-blur-2xl animate-fade-in select-none"
85:   >
86:     <div
87:       @click.stop
88:       class="relative w-full max-w-5xl rounded-modal bg-md-surface-container border border-md-outline-variant/30 overflow-hidden shadow-elevation-5 my-auto transition-transform duration-300 max-h-[92vh] overflow-y-auto custom-scrollbar animate-scale-up"
89:     >
```
- `<DetailModal>` is directly conditioned on `v-if="selectedAnime"` in `App.vue` with no `<Transition>` wrapper.
- Inside `DetailModal.vue:83`, the root `<div>` has another `v-if="detail"` and static one-way keyframe class `animate-fade-in`.
- The inner surface (`line 88`) contains conflicting `transition-transform duration-300` and `animate-scale-up`.

#### Observation 2: GenrePickerModal in `web/src/components/GenrePickerModal.vue:61-71` & Undefined Class
In `TopAppBar.vue:305-310`:
```vue
305:   <GenrePickerModal
306:     :is-open="showGenreModal"
307:     :selected-genre="selectedGenre"
308:     @select="emit('selectGenre', $event)"
309:     @close="showGenreModal = false"
310:   />
```
In `GenrePickerModal.vue:61-71`:
```vue
61: <template>
62:   <div
63:     v-if="isOpen"
64:     class="fixed inset-0 z-50 flex items-center justify-center p-3 sm:p-6 bg-md-surface/85 backdrop-blur-2xl animate-fade-in select-none"
65:     @click="emit('close')"
66:   >
67:     <!-- Modal Container -->
68:     <div
69:       @click.stop
70:       class="relative w-full max-w-3xl rounded-modal bg-md-surface-container border border-md-outline-variant/30 shadow-elevation-5 overflow-hidden flex flex-col max-h-[85vh] my-auto animate-scale-in"
71:     >
```
- Line 63: `v-if="isOpen"` is placed on the outer `div` without any `<Transition>` component.
- Line 70: Uses `class="... animate-scale-in"`. A comprehensive regex grep across the entire codebase (`web/`) reveals **0 occurrences/definitions** of `animate-scale-in`.
- Result: The modal container never experienced any scale animation on enter, and vanishes in 0ms on exit.

#### Observation 3: LoginModal in `web/src/components/LoginModal.vue:82-90`
In `App.vue:932-936`:
```vue
932:     <!-- Login Modal (AnimeVietsub Auth) -->
933:     <LoginModal
934:       :is-open="showLoginModal"
935:       @close="showLoginModal = false"
936:       @success="handleLoginSuccess"
937:     />
```
In `LoginModal.vue:82-90`:
```vue
82: <template>
83:   <div
84:     v-if="isOpen"
85:     class="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/80 backdrop-blur-md animate-fade-in"
86:     @click.self="emit('close')"
87:   >
88:     <div
89:       class="relative w-full max-w-md rounded-[28px] bg-md-surface-container-high border border-md-outline-variant/30 p-6 sm:p-8 shadow-elevation-4 overflow-hidden flex flex-col gap-6 animate-scale-up"
90:     >
```
- Line 84: `v-if="isOpen"` directly on root `div` with no `<Transition>` wrapper.
- Mount animations rely solely on static CSS keyframes (`animate-fade-in` and `animate-scale-up`).

#### Observation 4: VideoPlayerModal in `web/src/components/VideoPlayerModal.vue`
In `App.vue:916-929`:
```vue
916:     <!-- Cinema Video Player Modal -->
917:     <VideoPlayerModal
918:       v-if="currentStream"
919:       :stream="currentStream"
920:       ...
921:       @close="handlePlayerClose"
922:     />
```
In `VideoPlayerModal.vue`:
1. Fullscreen modal root (lines 267-270):
   ```html
   <div v-if="stream" class="fixed inset-0 z-[60] flex items-center justify-center bg-black/95 backdrop-blur-2xl animate-fade-in select-none">
   ```
2. Top Bar Auto-hide (lines 296-303):
   ```html
   <header
     :class="[
       'absolute top-0 left-0 right-0 z-40 flex items-center justify-between p-4 sm:p-6 bg-gradient-to-b from-black/95 via-black/50 to-transparent transition-all duration-300 ease-out',
       isControlsVisible ? 'opacity-100 translate-y-0 pointer-events-auto' : 'opacity-0 -translate-y-6 pointer-events-none'
     ]"
   >
   ```
   Uses `transition-all duration-300 ease-out` (non-compositor property scope, symmetric non-MD3 duration).
3. Server selector popover menu (line 378):
   ```html
   <div v-if="showServerMenu" class="absolute right-0 mt-2 w-56 rounded-2xl bg-md-surface-container-high border border-white/15 p-2 shadow-2xl flex flex-col gap-1 z-50 backdrop-blur-2xl">
   ```
   Lacks `<Transition>` wrapper (pops in/out in 0ms).
4. Autoplay next countdown (lines 459-495 and 552-564):
   - `.auto-next-enter-active` and `.auto-next-leave-active` use `transition: all`.
   - Line 490:
     ```html
     <div
       class="h-full bg-md-primary transition-[width] duration-1000 ease-linear"
       :style="{ width: `${(autoNextCountdown / 10) * 100}%` }"
     />
     ```
     `transition-[width]` triggers continuous layout reflow every second.
5. Side sheet episode drawer (lines 499-504 and 566-575):
   - Scoped style uses `transition: all 0.35s` (non-standard 350ms duration; `PROJECT.md:138` specifies 400ms enter / 200ms exit).
   - Missing `@media (prefers-reduced-motion: reduce)`.

---

## 2. Logic Chain

1. **Why Modals Vanish in 0ms**:
   - In Vue 3, `v-if` toggling evaluates in the current reactivity tick. Unless wrapped by a `<Transition>` or `<TransitionGroup>` component, Vue synchronously unbinds and removes the target VNode and its associated DOM tree.
   - For `DetailModal` and `VideoPlayerModal`, the unmount trigger is in `App.vue` (`selectedAnime = null` or `currentStream = null`). Because `App.vue` lacks a `<Transition>` boundary around them, Vue tears down the component instances before any child transition could ever execute.
   - For `GenrePickerModal` and `LoginModal`, although their components remain mounted in their respective parents, their root DOM elements have `v-if="isOpen"` without a `<Transition>` wrapper. When `isOpen` becomes `false`, Vue immediately executes DOM removal.
   - The presence of `animate-fade-in` and `animate-scale-up` in CSS does NOT defer unmounting. Pure CSS `@keyframes` only execute when a class is attached or on mount; they possess no API to halt Vue's DOM tree disposal.

2. **Unified MD3 Dialog Architecture (`md3-dialog` & `.md3-dialog-surface`)**:
   - A modal dialog consists of two visual layers:
     1. The **Scrim / Backdrop**: A full-viewport fixed overlay (`opacity: 0 -> 1` on enter, `1 -> 0` on exit).
     2. The **Dialog Surface**: A centered elevated container (`scale: 0.92 -> 1, translateY(16px) -> 0` on enter; `scale: 1 -> 0.95, translateY(0) -> translateY(12px)` on exit).
   - In Vue `<Transition name="md3-dialog">`, when wrapped around the backdrop element, Vue attaches `.md3-dialog-enter-active` and `.md3-dialog-leave-active` to the root backdrop element.
   - By structuring the CSS so that:
     - `.md3-dialog-enter-active` / `.md3-dialog-leave-active` transitions the backdrop's `opacity`.
     - `.md3-dialog-enter-active .md3-dialog-surface` / `.md3-dialog-leave-active .md3-dialog-surface` transitions the surface's `transform`.
   - Both layers animate simultaneously and in lockstep:
     - **Enter**: 400ms (`--md-sys-motion-duration-medium4`), `cubic-bezier(0.05, 0.7, 0.1, 1)` (MD3 Emphasized Decelerate).
     - **Exit**: 200ms (`--md-sys-motion-duration-short4`), `cubic-bezier(0.3, 0, 0.8, 0.15)` (MD3 Emphasized Accelerate).
   - This eliminates code duplication across all three dialogs (`DetailModal`, `GenrePickerModal`, `LoginModal`).

3. **Fullscreen Player Modal Architecture (`md3-player-modal`)**:
   - Unlike a floating dialog, `VideoPlayerModal` is an edge-to-edge cinema surface (100vw × 100vh). Scaling it down would expose raw black gutters or cause video rendering jitter.
   - Therefore, `VideoPlayerModal` requires a cinema fade:
     - **Enter**: 400ms `ease-md-emphasized-decelerate`, `opacity: 0 -> 1`.
     - **Exit**: 200ms `ease-md-emphasized-accelerate`, `opacity: 1 -> 0`.
   - Wrapping `<VideoPlayerModal>` in `App.vue` with `<Transition name="md3-player-modal">` keeps the player mounted and visible during the 200ms fade-out. When the fade completes, Vue calls `onUnmounted`, cleanly destroying Artplayer, HLS.js, and removing mouse/keyboard event listeners without any jarring blackout.

4. **Compositor-Only 60fps Optimization & Reflow Elimination**:
   - In `VideoPlayerModal.vue:490`, animating `width` forces browser layout reflows on the main thread during every frame/second of the 10s countdown.
   - Replacing `width` with `transform: scaleX(...)` and `origin-left` moves this calculation entirely to the GPU compositor thread, yielding zero layout thrashing.
   - Updating `transition-all` on the top bar and side sheet drawer to explicit compositor properties (`transform`, `opacity`) prevents unintended repaints.

---

## 3. Recommended Code Changes & Diffs for Worker

### Change 1: Global Motion Classes in `web/src/style.css`

Add the canonical MD3 dialog and player modal transitions, and update the reduced-motion block:

```css
/* ── MD3 Modal & Dialog Transitions ──────────────────────────────────── */

/* Fullscreen Video Player Modal (Cinema fade) */
.md3-player-modal-enter-active {
  transition: opacity 400ms var(--md-sys-motion-easing-emphasized-decelerate, cubic-bezier(0.05, 0.7, 0.1, 1));
}

.md3-player-modal-leave-active {
  transition: opacity 200ms var(--md-sys-motion-easing-emphasized-accelerate, cubic-bezier(0.3, 0, 0.8, 0.15));
}

.md3-player-modal-enter-from,
.md3-player-modal-leave-to {
  opacity: 0;
}

/* Dialog Scrim / Backdrop */
.md3-dialog-enter-active {
  transition: opacity 400ms var(--md-sys-motion-easing-emphasized-decelerate, cubic-bezier(0.05, 0.7, 0.1, 1));
}

.md3-dialog-leave-active {
  transition: opacity 200ms var(--md-sys-motion-easing-emphasized-accelerate, cubic-bezier(0.3, 0, 0.8, 0.15));
}

.md3-dialog-enter-from,
.md3-dialog-leave-to {
  opacity: 0;
}

/* Dialog Surface (Asymmetric MD3 Scale & Translate) */
.md3-dialog-enter-active .md3-dialog-surface {
  transition: transform 400ms var(--md-sys-motion-easing-emphasized-decelerate, cubic-bezier(0.05, 0.7, 0.1, 1));
  will-change: transform;
}

.md3-dialog-leave-active .md3-dialog-surface {
  transition: transform 200ms var(--md-sys-motion-easing-emphasized-accelerate, cubic-bezier(0.3, 0, 0.8, 0.15));
  will-change: transform;
}

.md3-dialog-enter-from .md3-dialog-surface {
  transform: scale(0.92) translateY(16px);
}

.md3-dialog-leave-to .md3-dialog-surface {
  transform: scale(0.95) translateY(12px);
}

/* Reduced Motion Overrides */
@media (prefers-reduced-motion: reduce) {
  .md3-dialog-enter-active,
  .md3-dialog-leave-active,
  .md3-player-modal-enter-active,
  .md3-player-modal-leave-active {
    transition-duration: 150ms !important;
    transition-timing-function: linear !important;
  }

  .md3-dialog-enter-active .md3-dialog-surface,
  .md3-dialog-leave-active .md3-dialog-surface,
  .md3-dialog-enter-from .md3-dialog-surface,
  .md3-dialog-leave-to .md3-dialog-surface {
    transform: none !important;
    transition-duration: 0.01ms !important;
  }
}
```

---

### Change 2: Modal Transitions in `web/src/App.vue`

Wrap `<DetailModal>` and `<VideoPlayerModal>` with their respective Vue `<Transition>` tags:

```diff
--- a/web/src/App.vue
+++ b/web/src/App.vue
@@ -902,30 +902,34 @@
     <!-- Detail Modal (Stremio / Netflix style) -->
-    <DetailModal
-      v-if="selectedAnime"
-      :detail="animeDetail"
-      :episodes="animeEpisodes"
-      :selected-episode="selectedEpisode"
-      :servers="episodeServers"
-      :is-loading-servers="isLoadingServers"
-      :is-loading="isLoadingDetail"
-      @close="selectedAnime = null"
-      @select-episode="selectEpisode"
-      @play-server="playServer"
-    />
+    <Transition name="md3-dialog">
+      <DetailModal
+        v-if="selectedAnime && animeDetail"
+        :detail="animeDetail"
+        :episodes="animeEpisodes"
+        :selected-episode="selectedEpisode"
+        :servers="episodeServers"
+        :is-loading-servers="isLoadingServers"
+        :is-loading="isLoadingDetail"
+        @close="selectedAnime = null"
+        @select-episode="selectEpisode"
+        @play-server="playServer"
+      />
+    </Transition>

     <!-- Cinema Video Player Modal -->
-    <VideoPlayerModal
-      v-if="currentStream"
-      :stream="currentStream"
-      :title="currentPlayingAnimeTitle"
-      :episode-title="currentPlayingEpisodeTitle"
-      :episodes="animeEpisodes"
-      :current-episode="selectedEpisode"
-      :servers="episodeServers"
-      :current-server="currentServer"
-      @close="handlePlayerClose"
-      @switch-server="playServer"
-      @select-episode="handlePlayerSelectEpisode"
-    />
+    <Transition name="md3-player-modal">
+      <VideoPlayerModal
+        v-if="currentStream"
+        :stream="currentStream"
+        :title="currentPlayingAnimeTitle"
+        :episode-title="currentPlayingEpisodeTitle"
+        :episodes="animeEpisodes"
+        :current-episode="selectedEpisode"
+        :servers="episodeServers"
+        :current-server="currentServer"
+        @close="handlePlayerClose"
+        @switch-server="playServer"
+        @select-episode="handlePlayerSelectEpisode"
+      />
+    </Transition>
```

---

### Change 3: `web/src/components/DetailModal.vue`

Update template root and surface container:

```diff
--- a/web/src/components/DetailModal.vue
+++ b/web/src/components/DetailModal.vue
@@ -82,9 +82,9 @@
 <template>
   <div
-    v-if="detail"
-    class="fixed inset-0 z-50 flex items-center justify-center p-2 sm:p-6 overflow-y-auto bg-md-surface/85 backdrop-blur-2xl animate-fade-in select-none"
+    class="fixed inset-0 z-50 flex items-center justify-center p-2 sm:p-6 overflow-y-auto bg-md-surface/85 backdrop-blur-2xl select-none"
+    @click.self="emit('close')"
   >
     <div
       @click.stop
-      class="relative w-full max-w-5xl rounded-modal bg-md-surface-container border border-md-outline-variant/30 overflow-hidden shadow-elevation-5 my-auto transition-transform duration-300 max-h-[92vh] overflow-y-auto custom-scrollbar animate-scale-up"
+      class="relative w-full max-w-5xl rounded-modal bg-md-surface-container border border-md-outline-variant/30 overflow-hidden shadow-elevation-5 my-auto max-h-[92vh] overflow-y-auto custom-scrollbar md3-dialog-surface"
     >
```

---

### Change 4: `web/src/components/GenrePickerModal.vue`

Fix undefined `animate-scale-in` and add `<Transition name="md3-dialog">`:

```diff
--- a/web/src/components/GenrePickerModal.vue
+++ b/web/src/components/GenrePickerModal.vue
@@ -61,12 +61,14 @@
 <template>
+  <Transition name="md3-dialog">
   <div
     v-if="isOpen"
-    class="fixed inset-0 z-50 flex items-center justify-center p-3 sm:p-6 bg-md-surface/85 backdrop-blur-2xl animate-fade-in select-none"
+    class="fixed inset-0 z-50 flex items-center justify-center p-3 sm:p-6 bg-md-surface/85 backdrop-blur-2xl select-none"
     @click="emit('close')"
   >
     <!-- Modal Container -->
     <div
       @click.stop
-      class="relative w-full max-w-3xl rounded-modal bg-md-surface-container border border-md-outline-variant/30 shadow-elevation-5 overflow-hidden flex flex-col max-h-[85vh] my-auto animate-scale-in"
+      class="relative w-full max-w-3xl rounded-modal bg-md-surface-container border border-md-outline-variant/30 shadow-elevation-5 overflow-hidden flex flex-col max-h-[85vh] my-auto md3-dialog-surface"
     >
@@ -191,3 +193,4 @@
     </div>
   </div>
+  </Transition>
 </template>
```

---

### Change 5: `web/src/components/LoginModal.vue`

Wrap in `<Transition name="md3-dialog">` and add `md3-dialog-surface`:

```diff
--- a/web/src/components/LoginModal.vue
+++ b/web/src/components/LoginModal.vue
@@ -82,9 +82,10 @@
 <template>
+  <Transition name="md3-dialog">
   <div
     v-if="isOpen"
-    class="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/80 backdrop-blur-md animate-fade-in"
+    class="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/80 backdrop-blur-md"
     @click.self="emit('close')"
   >
     <div
-      class="relative w-full max-w-md rounded-[28px] bg-md-surface-container-high border border-md-outline-variant/30 p-6 sm:p-8 shadow-elevation-4 overflow-hidden flex flex-col gap-6 animate-scale-up"
+      class="relative w-full max-w-md rounded-[28px] bg-md-surface-container-high border border-md-outline-variant/30 p-6 sm:p-8 shadow-elevation-4 overflow-hidden flex flex-col gap-6 md3-dialog-surface"
     >
@@ -219,3 +220,4 @@
     </div>
   </div>
+  </Transition>
 </template>
```

---

### Change 6: `web/src/components/VideoPlayerModal.vue`

1. Remove redundant `v-if="stream"` and `animate-fade-in` from root `div` (outer condition in `App.vue`).
2. Update Top Bar auto-hide to use compositor-only `transition-[transform,opacity]` with MD3 curves.
3. Replace countdown `transition-[width]` with `scaleX` reflow-free animation.
4. Update drawer and countdown scoped CSS to MD3 400ms enter / 200ms exit with `@media (prefers-reduced-motion: reduce)`.
5. Wrap server dropdown in `<Transition name="md3-menu">`.

```diff
--- a/web/src/components/VideoPlayerModal.vue
+++ b/web/src/components/VideoPlayerModal.vue
@@ -267,4 +267,3 @@
 <template>
   <div
-    v-if="stream"
-    class="fixed inset-0 z-[60] flex items-center justify-center bg-black/95 backdrop-blur-2xl animate-fade-in select-none"
+    class="fixed inset-0 z-[60] flex items-center justify-center bg-black/95 backdrop-blur-2xl select-none"
   >
@@ -299,5 +298,7 @@
         :class="[
-          'absolute top-0 left-0 right-0 z-40 flex items-center justify-between p-4 sm:p-6 bg-gradient-to-b from-black/95 via-black/50 to-transparent transition-all duration-300 ease-out',
-          isControlsVisible ? 'opacity-100 translate-y-0 pointer-events-auto' : 'opacity-0 -translate-y-6 pointer-events-none'
+          'absolute top-0 left-0 right-0 z-40 flex items-center justify-between p-4 sm:p-6 bg-gradient-to-b from-black/95 via-black/50 to-transparent transition-[transform,opacity] will-change-transform',
+          isControlsVisible
+            ? 'opacity-100 translate-y-0 pointer-events-auto duration-300 ease-md-emphasized-decelerate'
+            : 'opacity-0 -translate-y-6 pointer-events-none duration-200 ease-md-emphasized-accelerate'
         ]"
@@ -377,6 +378,7 @@
             <!-- Server dropdown -->
+            <Transition name="md3-menu">
             <div
               v-if="showServerMenu"
-              class="absolute right-0 mt-2 w-56 rounded-2xl bg-md-surface-container-high border border-white/15 p-2 shadow-2xl flex flex-col gap-1 z-50 backdrop-blur-2xl"
+              class="absolute right-0 mt-2 w-56 rounded-2xl bg-md-surface-container-high border border-white/15 p-2 shadow-2xl flex flex-col gap-1 z-50 backdrop-blur-2xl origin-top-right"
             >
@@ -396,3 +398,4 @@
             </div>
+            </Transition>
           </div>
@@ -487,7 +490,7 @@
             <!-- Countdown progress bar -->
-            <div class="h-1 bg-md-surface-container-highest">
+            <div class="h-1 bg-md-surface-container-highest overflow-hidden">
               <div
-                class="h-full bg-md-primary transition-[width] duration-1000 ease-linear"
-                :style="{ width: `${(autoNextCountdown / 10) * 100}%` }"
+                class="h-full w-full bg-md-primary origin-left transition-transform duration-1000 ease-linear"
+                :style="{ transform: `scaleX(${autoNextCountdown / 10})` }"
               />
             </div>
@@ -551,25 +554,49 @@
 <style scoped>
-/* Autoplay-next card: emphasized decelerate enter, accelerate exit */
+/* Autoplay-next card: MD3 enter/exit */
 .auto-next-enter-active {
-  transition: all 0.4s cubic-bezier(0.05, 0.7, 0.1, 1);
+  transition: transform 400ms cubic-bezier(0.05, 0.7, 0.1, 1),
+              opacity 400ms cubic-bezier(0.05, 0.7, 0.1, 1);
+  will-change: transform, opacity;
 }
 .auto-next-leave-active {
-  transition: all 0.2s cubic-bezier(0.3, 0, 0.8, 0.15);
+  transition: transform 200ms cubic-bezier(0.3, 0, 0.8, 0.15),
+              opacity 200ms cubic-bezier(0.3, 0, 0.8, 0.15);
+  will-change: transform, opacity;
 }
 .auto-next-enter-from,
 .auto-next-leave-to {
   opacity: 0;
   transform: translateY(24px) scale(0.96);
 }

-/* Side sheet: shared-axis X slide */
+/* Side sheet: shared-axis X slide (MD3 side sheet spec) */
 .drawer-enter-active {
-  transition: all 0.35s cubic-bezier(0.05, 0.7, 0.1, 1);
+  transition: transform 400ms cubic-bezier(0.05, 0.7, 0.1, 1);
+  will-change: transform;
 }
 .drawer-leave-active {
-  transition: all 0.2s cubic-bezier(0.3, 0, 0.8, 0.15);
+  transition: transform 200ms cubic-bezier(0.3, 0, 0.8, 0.15);
+  will-change: transform;
 }
 .drawer-enter-from,
 .drawer-leave-to {
   transform: translateX(100%);
 }
+
+@media (prefers-reduced-motion: reduce) {
+  .auto-next-enter-active,
+  .auto-next-leave-active {
+    transition: opacity 150ms linear !important;
+    transform: none !important;
+  }
+  .auto-next-enter-from,
+  .auto-next-leave-to {
+    transform: none !important;
+    opacity: 0 !important;
+  }
+  .drawer-enter-active,
+  .drawer-leave-active {
+    transition-duration: 0.01ms !important;
+    transform: none !important;
+  }
+  .drawer-enter-from,
+  .drawer-leave-to {
+    transform: none !important;
+  }
+}
 </style>
```

---

## 4. Caveats

1. **Root Node Requirements for Vue Transitions**:
   - In Vue 3, any component wrapped directly in `<Transition>` MUST have a single root element (cannot be a multi-root fragment).
   - In `DetailModal.vue`, removing `v-if="detail"` from the root element ensures it always exposes a single stable root DOM node (`div.fixed.inset-0`) to `<Transition name="md3-dialog">` in `App.vue`. The condition `v-if="selectedAnime && animeDetail"` in `App.vue` guarantees `detail` is non-null when mounted.
2. **Backdrop Click Event Handling**:
   - When adding `@click.self="emit('close')"` to the backdrop `div`, ensure that all inner dialog containers retain `@click.stop` to prevent clicks inside the modal surface from inadvertently triggering modal closure.
3. **Tailwind Class Synchronization**:
   - The class `ease-md-emphasized-decelerate` and `ease-md-emphasized-accelerate` will be defined by `teamwork_explorer_m1_1` / Worker in `web/tailwind.config.js`. If applying classes before Tailwind config is updated, the CSS custom property `cubic-bezier` fallback or explicit utility should be maintained.

---

## 5. Conclusion

1. **Root Cause**: Modals vanished in 0ms because they lacked Vue `<Transition>` wrappers around their conditional DOM unmount boundaries (`v-if="selectedAnime"`, `v-if="isOpen"`, `v-if="currentStream"`). Pure CSS keyframe animations attached to the elements could only execute on mount and had no mechanism to postpone Vue's synchronous unmounting.
2. **Standardized MD3 Dialog Transition**:
   - Implemented `<Transition name="md3-dialog">` across `DetailModal.vue`, `GenrePickerModal.vue`, and `LoginModal.vue`.
   - Asymmetric motion curve: **400ms** enter (`cubic-bezier(0.05, 0.7, 0.1, 1)`) with `scale: 0.92 -> 1, translateY(16px) -> 0`; **200ms** exit (`cubic-bezier(0.3, 0, 0.8, 0.15)`) with `scale: 1 -> 0.95, translateY(0) -> translateY(12px)`.
   - Backdrop fade: 400ms enter (`0 -> 1`), 200ms exit (`1 -> 0`).
3. **Broken Class Fixed**: `animate-scale-in` in `GenrePickerModal.vue:70` was completely undefined. It is replaced with `.md3-dialog-surface` under the `<Transition name="md3-dialog">` architecture.
4. **Video Player Modal Cinema Experience**:
   - Fullscreen player wrapped with `<Transition name="md3-player-modal">` for a smooth 200ms exit fade without blackouts.
   - Reflow eliminated in autoplay next countdown progress bar by replacing `transition-[width]` with GPU compositor `scaleX(...)`.
   - Side sheet drawer standardized to 400ms enter / 200ms exit on `transform` only.
   - Reduced motion fully respected across all modal surfaces.

---

## 6. Verification Method

### 6.1 Independent Build Verification
Run the TypeScript and Vite production builds:
```bash
npm run build
npm --prefix web run build
```
*Expected*: Exit code 0, no compilation errors, no broken CSS classes.

### 6.2 Visual and Functional Verification Checklist
1. **DetailModal**:
   - Click any anime card on the Home feed.
   - Verify: Modal backdrop fades in smoothly (400ms) while surface scales up from `0.92` and rises 16px.
   - Click "Quay lại", the close (X) button, click the backdrop, or press ESC.
   - Verify: Modal surface scales down to `0.95` and drops 12px over exactly 200ms while backdrop fades out. No 0ms instantaneous vanishing.
2. **GenrePickerModal**:
   - In TopAppBar, click "Thể loại".
   - Verify: Surface scales up smoothly from 0.92. (Confirms undefined `animate-scale-in` bug is fixed).
   - Press ESC or click outside.
   - Verify: Smooth 200ms accelerated exit transition.
3. **LoginModal**:
   - Click the User icon in TopAppBar -> "Đăng nhập".
   - Verify: 400ms enter transition.
   - Click the backdrop or close button.
   - Verify: 200ms exit transition.
4. **VideoPlayerModal**:
   - Click "Xem ngay" on an episode.
   - Verify: Cinema fade enter (400ms).
   - Click the back arrow button to exit player.
   - Verify: Fullscreen player smoothly fades out over 200ms. Audio/video stops when fade finishes without stutter or instant pop.
   - Open episode drawer: slides in from right over 400ms; closes over 200ms.
   - Let an episode reach its end: auto-next card appears. Watch countdown bar; inspect in Chrome DevTools Rendering -> "Paint flashing" / "Layout Shift Regions": verify **0 layout shifts / reflows** during the progress bar animation.
5. **Reduced Motion**:
   - Enable system setting or Chrome DevTools -> Rendering -> "Emulate CSS media feature prefers-reduced-motion: reduce".
   - Open and close each modal.
   - Verify: All scale and translation transforms are suppressed (`transform: none`), replaced with instant or gentle 150ms opacity fades.
