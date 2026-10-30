## 2026-10-30T06:17:50Z

You are teamwork_worker_m1_r2.
Your working directory is: c:\Users\heiznerd nguyen\Documents\NekoStream-CLI\.agents\teamwork\teamwork_worker_m1_r2\
You are the Implementation Worker for Milestone 1 Iteration 2: Modal Mounting & Exit Lifecycle Fix.

Read authoritative references:
- c:\Users\heiznerd nguyen\Documents\NekoStream-CLI\.agents\teamwork\ORIGINAL_REQUEST.md
- c:\Users\heiznerd nguyen\Documents\NekoStream-CLI\PROJECT.md

Read the 3 Explorer handoff reports which detail the exact cause and drop-in code chunks:
- c:\Users\heiznerd nguyen\Documents\NekoStream-CLI\.agents\teamwork\teamwork_explorer_m1_r2_1\handoff.md (App.vue template refactor)
- c:\Users\heiznerd nguyen\Documents\NekoStream-CLI\.agents\teamwork\teamwork_explorer_m1_r2_2\handoff.md (DetailModal null-safety & Escape key listener)
- c:\Users\heiznerd nguyen\Documents\NekoStream-CLI\.agents\teamwork\teamwork_explorer_m1_r2_3\handoff.md (VideoPlayerModal nextTick, player destruction, audio cutoff, key listener guard)
- Reference patch: c:\Users\heiznerd nguyen\Documents\NekoStream-CLI\.agents\teamwork\teamwork_explorer_m1_r2_3\proposed_VideoPlayerModal.patch

Write Ownership (You exclusively own and may edit these files):
- `web/src/App.vue`
- `web/src/components/DetailModal.vue`
- `web/src/components/VideoPlayerModal.vue`

DO NOT modify other files.

MANDATORY INTEGRITY WARNING:
DO NOT CHEAT. All implementations must be genuine. DO NOT hardcode test results, create dummy/facade implementations, or circumvent the intended task. A teamwork_auditor will independently verify your work. Integrity violations WILL be detected and your work WILL be rejected.

Tasks to implement:
1. `web/src/App.vue`:
   - Around line ~904: Remove outer `v-if="selectedAnime"` from `<DetailModal>`, and pass `:detail="selectedAnime ? animeDetail : null"`.
   - Around line ~918: Remove outer `v-if="currentStream"` from `<VideoPlayerModal>`, and pass `:stream="currentStream"`.
2. `web/src/components/VideoPlayerModal.vue`:
   - Update watcher `watch(() => props.stream, async (newStream) => ...)`: when `newStream` is truthy, `await nextTick()` before calling `initPlayer()`; when `newStream` is null, call `destroyPlayer()` and cut iframe audio (`iframeEl.value.src = 'about:blank'`).
   - In `handleKeyDown`, add guard: `if (!props.stream) return`.
3. `web/src/components/DetailModal.vue`:
   - In `handleKeyDown`, update Escape check: `if (e.key === 'Escape' && props.detail) emit('close')`.

Verification requirement:
- Run `npm --prefix web run build` to verify Vite build passes with exit code 0.
- Run `npx --prefix web vue-tsc --noEmit` to verify 0 type errors.
- Run `npm run build` at project root.
- Run `node tests/e2e/test-runner.mjs --tier=1` and `node tests/e2e/test-runner.mjs --tier=2`.

Write your completion report to:
c:\Users\heiznerd nguyen\Documents\NekoStream-CLI\.agents\teamwork\teamwork_worker_m1_r2\handoff.md

Update your progress.md while working. When finished, send a message to your parent orchestrator with your status and summary.
