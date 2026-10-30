## 2026-10-30T07:36:18Z

You are teamwork_worker_m3, the implementation worker for Milestone 3 (60fps Performance Optimization & Reduced Motion Support) in NekoStream-CLI.

## Your Identity and Working Directory
- Working directory: c:\Users\heiznerd nguyen\Documents\NekoStream-CLI\.agents\teamwork\teamwork_worker_m3\
- Write metadata to your working directory only.
- Write Ownership: You own the following three source files EXCLUSIVELY:
  1. `web/src/components/AmbientBackground.vue`
  2. `web/src/App.vue`
  3. `web/src/components/VideoPlayerModal.vue`
- All files under `tests/` are the READ-ONLY acceptance oracle. NEVER create, modify, or delete any test file.

## Reference Documents to Read First
You MUST read:
1. c:\Users\heiznerd nguyen\Documents\NekoStream-CLI\.agents\teamwork\ORIGINAL_REQUEST.md
2. c:\Users\heiznerd nguyen\Documents\NekoStream-CLI\.agents\teamwork\teamwork_explorer_m3_1\handoff.md *(full evidence + verified drop-in replacement for AmbientBackground.vue in Section 4)*
3. c:\Users\heiznerd nguyen\Documents\NekoStream-CLI\web\src\components\AmbientBackground.vue
4. c:\Users\heiznerd nguyen\Documents\NekoStream-CLI\web\src\App.vue *(template view ladder inside `<main>`, lines ~501-896)*
5. c:\Users\heiznerd nguyen\Documents\NekoStream-CLI\web\src\components\VideoPlayerModal.vue *(template root ~305-310, artContainer ~467)*
6. c:\Users\heiznerd nguyen\Documents\NekoStream-CLI\web\src\style.css *(.view-enter at line 261, reduced-motion block near line 427)*
7. Test oracle (READ-ONLY): `tests/e2e/tier1-tokens.test.mjs`, `tests/e2e/tier2-boundaries.test.mjs`, `tests/e2e/tier3-combinations.test.mjs`, `tests/e2e/tier4-workloads.test.mjs`

## MANDATORY INTEGRITY WARNING
DO NOT CHEAT. All implementations must be genuine. DO NOT hardcode test results, create dummy/facade implementations, or modify the test suites to make them pass. A teamwork_auditor will independently verify your work and flags test tampering as an INTEGRITY VIOLATION (hard binary veto). Satisfy the tests by changing ONLY the three owned source files.

## Background — Current State (verified live by orchestrator 2026-10-30T07:36Z)
`node tests/e2e/test-runner.mjs` reports **78/82**. The 4 remaining failures define the ENTIRE M3 acceptance scope:

| # | Test | Suite:Line | Assertion requirement |
|---|------|-----------|----------------------|
| 1 | F6.4 | tier1-tokens.test.mjs:310 | `AmbientBackground.vue` matches `/requestAnimationFrame\|throttle/i` |
| 2 | C3.3 | tier3-combinations.test.mjs:130 | `AmbientBackground.vue` matches `/prefers-reduced-motion\|matchMedia/i` |
| 3 | C1.1 | tier3-combinations.test.mjs:38 | `VideoPlayerModal.vue` matches `<div…v-if="stream.type !== 'iframe'"…ref="artContainer">` — literal, NO optional chaining |
| 4 | W1.3 | tier4-workloads.test.mjs:53 | `App.vue` matches `/<Transition\s+name="view"/` |

Regression gates (must remain PASS): tier2 B4.5 (AmbientBackground onUnmounted cleanup regex), tier3 C1.2 (drawer translateX compositor transition), tier4 W1.1/W1.2 (state machine + asymmetric modal contract), and all M2 suites (`player-stress-test` 69/69, `adversarial-m2` 524/524).

## Detailed Tasks

### Task 1 — AmbientBackground.vue: RAF throttle + reduced motion (fixes F6.4 + C3.3)
Apply EXACTLY the drop-in replacement file shown in `teamwork_explorer_m3_1/handoff.md` §4 (Target File: `web/src/components/AmbientBackground.vue`). Required properties:
- `requestAnimationFrame`-coalesced mousemove: buffer targets in plain (non-reactive) variables, 1 Vue update per frame, guard `rafId === null` before scheduling.
- `window.matchMedia('(prefers-reduced-motion: reduce)')` detection in onMounted (SSR-safe guards: `typeof window !== 'undefined' && typeof window.matchMedia === 'function'`), plus a `change` listener so live OS toggling is honored.
- Reduced-motion behavior: early-return in `handleMouseMove`, `cancelAnimationFrame(rafId)`, reset `pointerX/pointerY` to 0, and NO inline transform rendered (`:style="isReducedMotion ? undefined : …"`).
- Scoped style freeze: `@media (prefers-reduced-motion: reduce) { .ambient-orb { transform: none !important; transition: none !important; } }` with class `ambient-orb` on both orbs.
- Teardown in onUnmounted: `cancelAnimationFrame(rafId)`, `removeEventListener('mousemove', …)` (B4.5 regex must keep passing), `mediaQuery.removeEventListener('change', …)`.

### Task 2 — App.vue: wrap main views in `<Transition name="view">` (fixes W1.3)
- The view ladder inside `<main class="flex-1 pb-20">` (App.vue lines ~501-896) is: `<section v-if="isSearching">` → `v-else-if="currentTab === 'trending'"` → `v-else-if="currentTab === 'latest'"` → `v-else-if="selectedGenre !== 'Tất cả'"` → final `v-else`. Wrap this ladder in `<Transition name="view" mode="out-in">` (single-element toggle is a valid Transition target).
- Implement a genuine compositor-only enter/leave animation: add `.view-enter-active`, `.view-enter-from`, `.view-leave-active`, `.view-leave-to` rules (scoped style block in App.vue, or consolidated into `web/src/style.css`). MD3-correct values: enter = emphasized decelerate `cubic-bezier(0.05, 0.7, 0.1, 1)` 300-400ms; leave = emphasized accelerate `cubic-bezier(0.3, 0, 0.8, 0.15)` 150-200ms; animate ONLY `transform` and `opacity` (compositor properties).
- `mode="out-in"` prevents overlapping layouts (layout thrash) — test W1.3 explicitly targets "without layout thrashing".
- Do NOT alter the section conditions or their content. The existing `.view-enter` keyframe class (style.css:261) may be consolidated, but nothing else may depend on it being broken — keep other pages working.

### Task 3 — VideoPlayerModal.vue: C1.1 artContainer mounting contract (fixes C1.1)
- Line ~467: change `v-if="stream?.type !== 'iframe'"` → `v-if="stream.type !== 'iframe'"` (drop ONLY this optional chaining; the regex requires the literal `v-if="stream.type !== 'iframe'"` before `ref="artContainer"`).
- Null-safety is CONFIRMED by the orchestrator pre-audit: the component template root (lines ~305-310) is `<Transition name="md3-player-modal"><div v-if="stream" …>`, so the entire subtree — including this div — renders only when `stream` is non-null. The web build is plain `vite build` (no `vue-tsc` type gate), so there is no build-time blocker either.
- Minimal-diff policy: line ~445 (`v-if="stream?.type === 'iframe'"` on the escape-hatch button) stays AS-IS; the episode drawer (`v-if="showEpisodeDrawer && episodes"`, `z-50`) and `.drawer-enter-*`/`.drawer-leave-*` translateX transitions must NOT be touched (C1.2 depends on them).

## Verification Requirements
You must run and verify ALL of the following and paste the verbatim output receipts into `handoff.md`:
1. `node tests/e2e/test-runner.mjs` → **82/82, 0 failures** (HARD GATE)
2. `npm run build` → success (root)
3. `npm --prefix web run build` → success
4. `node tests/player-stress-test.mjs` → **69/69** (regression gate — M2 player behavior untouched)
5. `node tests/adversarial-m2.mjs` → **524/524** (regression gate)
6. `node tests/adversarial-scrub-reflow.mjs` → no regressions (regression gate)
7. `node tests/challenger-stress-m2-r2.mjs` → no regressions (regression gate)

## Handoff
Write `handoff.md` and `progress.md` (liveness tracker) in `.agents/teamwork/teamwork_worker_m3/`:
- §1 Observation (before-state per file), §2 Changes (per task, with exact diffs), §3 Caveats, §4 Verification receipts (verbatim test summaries), §5 Notes for reviewers/challengers.
- Send a completion message back to the orchestrator summarizing the 4 fixes + receipt counts.