# BRIEFING — 2026-10-30T07:36:18Z

## Mission
Fix the 4 remaining E2E failures (F6.4, C3.3, C1.1, W1.3) and deliver Milestone 3 (60fps Performance Optimization & Reduced Motion Support) with a genuine, auditor-clean implementation.

## 🔒 My Identity
- Archetype: worker
- Roles: implementer, qa, specialist
- Working directory: c:\Users\heiznerd nguyen\Documents\NekoStream-CLI\.agents\teamwork\teamwork_worker_m3\
- Original parent: 5ffafcbc-570a-401b-94dd-3e51016ed39b
- Milestone: Milestone 3

## 🔒 Key Constraints
- Write metadata to working directory only.
- Write Ownership: `web/src/components/AmbientBackground.vue`, `web/src/App.vue`, `web/src/components/VideoPlayerModal.vue` exclusively.
- DO NOT CHEAT: genuine implementations only, no hardcoding, no facades.
- The entire `tests/` tree is a READ-ONLY acceptance oracle — any modification is an INTEGRITY VIOLATION (hard binary veto by teamwork_auditor).

## Current Parent
- Conversation ID: 5ffafcbc-570a-401b-94dd-3e51016ed39b
- Updated: 2026-10-30T07:36:18Z

## Task Summary
- **What to build**:
  1. `AmbientBackground.vue` — apply the verified teamwork_explorer_m3_1 drop-in patch (handoff.md §4): RAF-coalesced mouse tracking + `prefers-reduced-motion` matchMedia bypass + live `change` listener + scoped CSS freeze. Fixes F6.4 + C3.3; MUST keep B4.5 cleanup regex passing.
  2. `App.vue` — wrap the `<main>` view ladder (sections: isSearching / trending / latest / genre / default) in `<Transition name="view" mode="out-in">` with genuine MD3 compositor-only enter/leave CSS (enter: emphasized decelerate 300-400ms; leave: emphasized accelerate 150-200ms; transform/opacity only). Fixes W1.3.
  3. `VideoPlayerModal.vue` — artContainer div (line ~467): `v-if="stream?.type !== 'iframe'"` → `v-if="stream.type !== 'iframe'"`. Null-safety confirmed: template root is `<div v-if="stream">` (~line 308). Fixes C1.1; minimal diff — do not touch line ~445, the episode drawer, or drawer transitions.
- **Success criteria**:
  - `node tests/e2e/test-runner.mjs` → **82/82, 0 failures** (HARD GATE, baseline 78/82)
  - `npm run build` → PASS
  - `npm --prefix web run build` → PASS
  - `node tests/player-stress-test.mjs` → **69/69** (regression gate)
  - `node tests/adversarial-m2.mjs` → **524/524** (regression gate)
  - `node tests/adversarial-scrub-reflow.mjs` → no regressions
  - `node tests/challenger-stress-m2-r2.mjs` → no regressions
- **Interface contracts**: PROJECT.md Interface Contracts; explorer_m3_1 handoff §4; tier4 W1.1/W1.2 (state machine + DetailModal asymmetric 400ms decel enter / 200ms accel leave contract) must remain intact.
- **Code layout**: 3 owned files as above.

## Key Decisions Made
- (Orchestrator pre-audit, 2026-10-30T07:36Z) The C1.1 fix is runtime-null-safe: VideoPlayerModal template root carries `v-if="stream"` (line ~308); the web build is plain `vite build` without a `vue-tsc` type gate, so removing the optional chaining is safe in both runtime and build.
- (Orchestrator instruction) AmbientBackground must use the explorer-verified drop-in patch (RAF coalescing + matchMedia + CSS freeze), not an ad-hoc throttle.
- (Orchestrator instruction) Minimal-diff policy: everything already passing stays untouched.

## Artifact Index
- .agents\teamwork\teamwork_worker_m3\DISPATCH.md — Dispatch instructions
- .agents\teamwork\teamwork_worker_m3\progress.md — Liveness & progress tracker (worker to write)
- .agents\teamwork\teamwork_worker_m3\handoff.md — Handoff report (worker to write)

## Change Tracker
- **Files modified**: (not started)
- **Build status**: (not started)
- **Pending issues**: Awaiting spawn authorization (orchestrator / user).

## Quality Status
- **Build/test result**: baseline 78/82 E2E (4 M3-scoped failures pending), 69/69 stress, 524/524 adversarial
- **Lint status**: n/a
- **Tests added/modified**: NONE (read-only oracle)

## Loaded Skills
- None specified in dispatch