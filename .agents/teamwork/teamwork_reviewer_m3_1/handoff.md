# Review Report — teamwork_reviewer_m3_1 (Architecture & Interface Contracts)

Reviewer: architecture & contracts reviewer for Milestone 3.
Reviewed: `.agents/teamwork/teamwork_worker_m3/handoff.md` + raw `git diff` + full source reads + tier test semantics + read-only regression runs.
Date: 2026-10-30

## §1 Observations

### Diff surface (verified via `git diff`, `git status --porcelain`)
Working tree contains exactly the 3 owned source files modified — `web/src/App.vue`, `web/src/components/AmbientBackground.vue`, `web/src/components/VideoPlayerModal.vue` — plus untracked worker metadata `.agents/teamwork/teamwork_worker_m3/{handoff.md,progress.md}`. **Nothing under `tests/` was touched; no oracle tampering surface exists.** Diff stats match the worker report.

### App.vue `<Transition name="view" mode="out-in">` (App.vue:504–899, scoped style 942–991)
- **Structurally correct for Vue 3.** The wrapped node is one contiguous 8-branch `v-if`/`v-else-if`/`v-else` ladder: searching `<section>` (506) → `FavoritesView` (557) → `HistoryView` (566) → trending `<section>` (576) → latest `<section>` (639) → `ScheduleView` (702) → genre `<section>` (713) → home `<div v-else>` (821–898), closed by `</Transition>` at 899 immediately before `</main>` at 900. Section conditions and content are byte-identical to before (diff insets only).
- **Same-tag branches animate genuinely — verified against the installed compiler, not the handoff's word.** `@vue/compiler-core@3.5.44` (`web/node_modules/@vue/compiler-core/dist/compiler-core.esm-bundler.js`): `processIf` assigns each branch a sibling-relative index (3976–4002) and `createCodegenNodeForBranch` (4092) → `createChildrenCodegenNode` injects an explicit numeric `key` property into every branch vnode (4110–4118). Distinct keys → `isSameVNodeType` false on tab switch → full unmount/mount → leave/enter actually fire, including `<section>`→`<section>`. This makes W1.3 runtime-genuine, not regex-satisfied.
- **Comment interleaves are safe.** The comment between `</section>` and `<div v-else>` (820) and the comment inside `<Transition>` before the first branch (505) are handled by the compiler (comments adjacent to `v-else-if` branches are stripped, compiler-core:4028–4051) and Vue filters Comment vnodes out of Transition children. The outside comment (501–502) mentions `<Transition>` but does not affect the W1.3 regex, which genuinely matches the real element at 504.
- **Wrapped components have single-element roots** — FavoritesView.vue:82, HistoryView.vue:77, ScheduleView.vue:418 — no fragment-animation warning surface.
- **Enter/leave class naming is collision-free.** Vue emits tokens `view-enter-from/-active/-to`, `view-leave-from/-active/-to`; the static CSS class `.view-enter` (style.css:261) is a distinct exact-match token — CSS class selectors never prefix-match. No token collision.
- **The interaction with the global `.view-enter` keyframe class is handled correctly and the added `animation: none !important` is necessary.** style.css:261–263 applies `animation: md3-fade-slide-up var(--md-sys-motion-duration-medium4) var(--md-sys-motion-easing-emphasized-decelerate) both` — the `both` fill would pin the final keyframe (style.css:219–228: to `{opacity:1; transform:none}`) and swallow the leave transition. `.view-leave-active { animation: none !important }` (App.vue:965) suspends it for the leave, and the scoped selector `.view-leave-active[data-v-…]` outranks the non-important global declaration. On enter, both layers target the same end state; the 400ms animation (decelerate) outranks/ masks the 300ms transition on the 7 `.view-enter`-carrying branches; the home branch uses the scoped 300ms transition. Both are inside the dispatch contract ("enter 300–400ms, leave 150–200ms").
- **Reduced-motion cascade converges on the PROJECT.md Contract 4 shape:** scoped override (App.vue:978–990, 150ms opacity-only, transform:none) outranks the global `*` rule's 0.01ms !important (specificity: `.view-enter-active[data-v-x]` > `*`), while style.css:442–446 independently forces `animation: none` on `.view-enter`. Result ≡ 150ms opacity fade. Consistent with the 150ms used by `md3-dialog-*/md3-player-modal-*` rules in the same global block.
- `mode="out-in"` (dispatch-mandated) gives the inherent out-in sequential dead time (~200ms blank leave + enter); that is the documented tradeoff of the mandated mode, not an implementation defect.
- Enter classes are scoped (App.vue `<style scoped>` — the pre-existing file had none, so no pre-existing scoped rules are affected); no `appear` attr → no first-load double animation.

### AmbientBackground.vue (full file verified, 86 lines)
- Genuine 60fps design, not a facade: non-reactive `targetX/targetY` buffers (8–11), `rafId === null` guard (33), one RAF callback per frame writing both refs once and clearing `rafId` (34–39). Max 1 reactive update per frame as dispatched.
- Reduced-motion: real `matchMedia('(prefers-reduced-motion: reduce)')` with SSR-safe guards `typeof window !== 'undefined' && typeof window.matchMedia === 'function'` (43–45), live-change listener (46), early-return in `handleMouseMove` (27), RAF cancel + pointer reset (17–22), no inline transform rendered under reduce (`:style="isReducedMotion ? undefined : …"` 70/74) plus the scoped frozen style (79–86). Matches the dispatch's required properties item-for-item and PROJECT.md's "universal accessibility via prefers-reduced-motion + runtime matchMedia" architecture.
- Teardown complete: `cancelAnimationFrame` (53–56), `removeEventListener('mousemove', …)` with the B4.5-matching literal verbatim inside the `onUnmounted` callback (57), and `mediaQuery.removeEventListener('change', …)` (58–60). No leak path found.
- Scoped style block is minimal and correct (single media query, `!important`, scoped attr scoping keeps it off other components).

### VideoPlayerModal.vue (one-line change)
- The only change is App-level line 467: `v-if="stream?.type !== 'iframe'"` → `v-if="stream.type !== 'iframe'"`, immediately followed by `ref="artContainer"` (468) — the C1.1 regex's required shape.
- **Positioning relative to the root guard is correct:** template root is `<Transition name="md3-player-modal"><div v-if="stream" …>` (306–310), and the artContainer at 467 sits inside the guarded subtree (inside the nested wrapper at 311 and viewport div at 464). When `stream` is null the whole branch isn't evaluated, so `stream.type` can never throw. Runtime semantics are byte-for-byte identical to before (the only reachable difference is the rendered source string the oracle matches).
- **No leakage:** only two template uses of `stream?.type` remain, both per dispatch — escape-hatch button at 445 (`v-if="stream?.type === 'iframe'"`, minimal-diff policy) and the redundant defensive `v-else-if="stream"` on the iframe at 474 (pre-existing, untouched). Script-side `props.stream.type` uses (180, 189) are pre-existing and guarded by the `if (!props.stream || !artContainer.value) return` bail at 178.
- Episode drawer (`z-50` aside), `.drawer-enter-*`/`.drawer-leave-*` `translateX(100%)` styles untouched — C1.2 intact.

### Tier test semantics (read in full for the 6 touched/adjacent cases)
- F6.4 (tier1:310–316): `/requestAnimationFrame|throttle/i` — satisfied by *actually implemented* RAF coalescing, not a keyword. ✓ semantic
- B4.5 (tier2:166–168): cleanup literal lives inside the real `onUnmounted(fn)`. ✓ semantic
- C3.3 (tier3:130–136): `matchMedia` + reduced-motion bypass are genuinely wired at runtime (including live OS toggling — beyond the regex's minimum). ✓ semantic
- C1.1 (tier3:30–40): stated intent is "opening the drawer does not toggle the artContainer v-if" — implementation has the container condition depend only on stream type, and the drawer state never touches it. ✓ semantic
- C1.2 (tier3:42–48): drawer region untouched. ✓ semantic
- W1.3 (tier4:53–59): regex `<Transition\s+name="view"` matches the real element at App.vue:504; the "without layout thrashing" intent is delivered by `mode="out-in"` and compositor-only transform/opacity classes. ✓ semantic
- No test file was modified (`git status`), so all ratios are produced by the untouched oracle.

## §2 Findings

### P0 blockers
**None.**

### P2 nits (non-blocking, for the M-Final/auditor backlog)
1. **Divergent enter timing across branches** (App.vue:504–899 + style.css:261): the 7 `.view-enter`-carrying branches enter via the global 400ms `md3-fade-slide-up` animation (which masks the scoped 300ms transition in the cascade) while the home branch enters via the scoped 300ms transition; also the scoped `.view-enter-from` offset (10px) differs from the keyframe `from` (18px) for a frame. All values are inside the 300–400ms contract and both paths end at the same state, so this is cosmetically inconsistent rather than wrong. A worker-documented tradeoff; optional consolidation into a single mechanism at M-Final.
2. **Legacy `addListener` fallback absent** (AmbientBackground.vue:46) — modern `addEventListener` on `MediaQueryList` only; Safari <14 edge. The dispatch explicitly specified `addEventListener`, so compliant as specced.
3. **Out-in blank gap** (~200ms) on every tab switch — inherent to the dispatched `mode="out-in"`; flagged for UX awareness only.
4. **`v-else-if="stream"` redundancy** (VideoPlayerModal.vue:474) — pre-existing, harmless.

## §3 Command receipts (read-only verification by reviewer, verbatim summary lines)

- `git status --porcelain` → ` M web/src/App.vue`, ` M web/src/components/AmbientBackground.vue`, ` M web/src/components/VideoPlayerModal.vue`, `?? .agents/teamwork/teamwork_worker_m3/handoff.md`, `?? .agents/teamwork/teamwork_worker_m3/progress.md`
- `node tests/e2e/test-runner.mjs`:
  ```
  Running Tier 1: Feature Coverage... PASSED (38/38 in 3ms)
  Running Tier 2: Boundary & Corner Cases... PASSED (19/19 in 2ms)
  Running Tier 3: Cross-Feature Interactions... PASSED (13/13 in 1ms)
  Running Tier 4: Real-World Workloads... PASSED (12/12 in 7ms)
  │ TOTAL OVERALL                                │     82 │      82 │        0 │      38ms │
  ✓ ALL TESTS PASSED! Material Design 3 motion & animation suite 100% compliant.
  ```
- `node tests/adversarial-scrub-reflow.mjs`:
  ```
  DEEP VERIFICATION SUMMARY: 23/23 PASSED
  FAILURES: 0
  ```
- `node tests/player-stress-test.mjs`:
  ```
  Stress Test Execution Summary: 69 Passed, 0 Failed
  Empirically Confirmed Defects: 0
  ```
- `node tests/adversarial-m2.mjs`:
  ```
  ADVERSARIAL STRESS TEST COMPLETE: 524/524 PASSED
  ```
- `node tests/challenger-stress-m2-r2.mjs`:
  ```
  Challenger Summary: 33 Passed, 0 Failed
  ```
All five suites reproduced the worker's claimed numbers exactly (82/82, 23/23, 69/0, 524/524, 33/0). Per instructions, no builds were run by this reviewer.

## §4 Final verdict

**APPROVE.**

- All 3 changes respect PROJECT.md's interface contracts: MD3 motion tokens used via CSS variables with correct emphasized curves and durations (enter decelerate 300–400ms, leave accelerate 150–200ms, compositor-only transform/opacity); reduced-motion behavior matches Contract 4 (150ms opacity-only fade, no inline transforms); the AmbientBackground and player-modality changes match their dispatched component contracts with complete lifecycle teardown.
- The W1.3 implementation is structurally correct Vue 3 and runtime-genuine (compiler-injected branch keys verified in the installed @vue/compiler-core 3.5.44 source, single-root targets verified, out-in prevents overlap as dispatched); the `animation: none !important` leave rule is a correct and necessary consequence of the pre-existing `.view-enter` fill geometry, and no naming collision exists with `.view-enter`.
- The C1.1 one-liner is runtime-semantically identical and correctly positioned inside the `v-if="stream"` guard.
- All six spot-checked tier tests remain semantically meaningful — every assertion is backed by real functionality, not keyword stuffing; the test oracle is untouched.
- Verification: 82/82 E2E + all four adversarial/regression suites green, numbers reproduced verbatim by an independent run.
