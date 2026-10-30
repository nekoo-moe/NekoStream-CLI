# Challenger Handoff — teamwork_challenger_m3_1 (M3 adversarial compositor/performance challenge)

Date: 2026-10-30T09:4xZ
Scope: M3 diff (web/src/App.vue, web/src/components/AmbientBackground.vue, web/src/components/VideoPlayerModal.vue). Read-only challenge; no repo file modified, no build run, no commit.

## §1 Attacks attempted

### A. AmbientBackground.vue (F6.4/C3.3 targets)
1. **RAF coalescing ≤1 update/frame incl. first-move-after-idle** — traced `handleMouseMove`/RAF callback structure (AmbientBackground.vue:26-40); attacked with the "event storm between schedule and frame" scenario, the "move after long idle" scenario, and the "move stops while one RAF still pending" scenario.
2. **Reduced-motion update-path kill-box** — traced every write path under `isReducedMotion=true`: `handleMouseMove` early return (line 27), `updateReducedMotion` cancel+zero (lines 16-23), mount-time matchMedia read BEFORE listeners attach (lines 42-49), and the CSS/inline double coverage (lines 70/74 + scoped media block lines 80-85).
3. **Fast OS-toggle race** — attacked: mousemove fires between OS toggle and the async `MediaQueryListEvent` delivery; reverse order (RAF fires microseconds before change arrives); two consecutive `change` events; toggle while a RAF callback is mid-execution (single-threaded impossibility).
4. **Cancel-mid-leave stale visual** — unmount while RAF pending (onUnmounted lines 52-56), reduce-toggle cancel of a pending RAF (lines 17-20).
5. **Passive listener** — re-run B4.5 regex semantics against the new file (line 49 `{passive:true}`, line 57 literal `window.removeEventListener('mousemove', handleMouseMove)` inside the `onUnmounted(() => {` callback body).
6. **Math edges** — zero-size/`Infinity` window division (lines 29-31) evaluated for NaN/Infinity `translate3d` output and CSSOM rejection behavior.

### B. App.vue `<Transition name="view" mode="out-in">` (W1.3)
7. **Branch-key/single-root attack** — instead of trusting the worker's note, I ran the **installed** `@vue/compiler-sfc` (Vue 3.5.44) against the live App.vue template and inspected the actual generated render code (script-only node run; no build, no install).
8. **Leave actually plays vs snaps (FOUC)** — full cascade-order trace of `.view-leave-active { animation: none !important }` (App.vue:961-969) vs `.view-entry`/`.view-enter` static animation with `fill: both` (style.css:261-263), per CSS Cascading Level 4 §6.4 (important author > animation origin), plus Vue's `leave-from` → forceReflow → double-rAF → `leave-to` sequencing.
9. **Enter hold semantics** — traced the installed runtime-dom `getTransitionInfo`/`whenTransitionEnds` (runtime-dom.esm-bundler.js, Vue 3.5.44): max(transitionTimeout, animationTimeout) type selection → expected 400ms animationend hold for `.view-enter` branches, 300ms transitionend hold for the home `<div v-else>` branch, and the `timeout+1` fallback guarantee (no stuck classes).
10. **Interrupt robustness** — `_endId` staleness token in `whenTransitionEnds` (installed source) → tab-spam interrupts cannot resolve stale transitions.
11. **out-in dead time / blank frame** — leave-unmount + enter-insert land in the same patch cycle before next paint (out-in semantic), so the bounded 200ms(+enter) window causes no empty `<main>` paint.
12. **pointer-events / spinning preservation** — leave keeps the departing view interactive for its 200ms (identical to pre-M3 per-event-frame reality); skeleton/shimmer spinners are children and unaffected by `animation: none` on the transitioned root (App.vue:965 scope).
13. **Functional regression via state** — `<Transition>` adds no keep-alive; components statically imported (App.vue:14-16); state reset semantics identical to pre-M3 instant swap.
14. **Reduced-motion vs global reduce block** — specificity/importance collision check between App.vue scoped reduce rules (App.vue:978-990) and style.css universal `*` reduce rule (style.css:419-425) and detached-class reduce rule (style.css:427-446).

### C. VideoPlayerModal.vue (C1.1)
15. **Render-edge hunt for the `?.`-removal** — `v-if="stream.type !== 'iframe'"` (line 467) vs pre-M3 `stream?.type !== 'iframe'`: enumerated every `stream` state (null / type undefined / type iframe / artplayer-type / switching between); cross-checked `initPlayer` guard (line 178), `await nextTick()` before init (line 235), `destroyPlayer()` before re-create (line 184), and the gating parent `v-if="stream"` (line 308).
16. **Regression sweep of C1.2/C1.4 surface** — escape-hatch button (line 445), drawer transition region, auto-next banner untouched.

### D. Suite receipts challenged (vector 4)
17. **Coverage audit of adversarial-scrub-reflow.mjs (23) and adversarial-m2.mjs (524)** — read/grepped both suites: they assert exclusively against **player.html** (M2: window controls, scrub bar, loading overlay, Artplayer overrides, CDP LayoutCount). Zero references to AmbientBackground.vue / App.vue / view-enter. → They are M3 *regression* receipts only; they structurally cannot see the M3 jank vectors. I nevertheless re-ran both to confirm the tree state is still green, and compensated for their M3 blind spot with the static/runtime traces above (#1-#16).
18. Re-ran all five verification suites (see §3).

## §2 Evidence (trace with file:line)

### D.1 — AmbientBackground coalescing is genuinely ≤1 update/frame
- `handleMouseMove` (AmbientBackground.vue:26-40): buffers `targetX/targetY` (non-reactive module vars, lines 8-10) on **every** event but only schedules `requestAnimationFrame` when `rafId === null` (line 33) — multiple events per frame write only the buffer; the callback (lines 34-38) consumes the **latest** buffer once, writes both refs once, clears `rafId`. First-move-after-idle: `rafId` is `null` after every callback or cancel, so the very next move schedules immediately. Stop-while-pending: the pending callback still fires once then returns to null (no stuck state, no leak).
- Template writes are `translate3d(...)` on two `fixed`-positioned, `pointer-events-none` orbs (lines 68-75): pure compositor properties. `blur(150px)` output is cached per layer; pure translation does not re-rasterize the blur. Two style-object mutations per frame at 60Hz is trivially within budget regardless of mouse polling rate.
- **NaN/Infinity math**: `innerWidth === 0` is unreachable for real pointer events; even if it emitted, `translate3d(±Infinitypx,…)` is an invalid transform value rejected at CSSOM parse (no crash, no compositor violation).

### D.2 — Reduced motion is *fully* dead, including the async-toggle edge, by CSS not just JS
- JS: all three live paths verified dead (see #2/#3/#4 in §1). The one theoretical residual — a mousemove already in the input queue that fires after the OS toggle but before `MediaQueryListEvent` delivery (one frame window) — is *visually* killed nonetheless by the **CSS layer**: author `!important` declarations beat inline styles (CSS Cascade L4 §6.4: important author > normal author/inline), so `.ambient-orb { transform: none !important; transition: none !important }` (lines 80-85) freezes the orbs at the style-engine level the instant the media query flips, even while JS state is one frame stale. The `:style` binding also switches to `undefined` (drops the inline transform entirely, lines 70/74). I could not break "every update path is dead".
- Change-listener race matrix: toggle during pending RAF → `cancelAnimationFrame` + `rafId=null` (lines 17-20) removes the callback before it can write; toggle during mousemove dispatch → impossible (synchronous JS); consecutive toggles → idempotent cancel/zero. Listener symmetric add/remove (lines 46, 59).
- Passive listener + B4.5 literal preserved verbatim (lines 49, 52-57). Runner confirms Tier 2 19/19.

### D.3 — The `<Transition>` leave actually animates (no snap/FOUC), verified by cascade + runtime source
- **Cascade proof**: `.view-enter` (style.css:261-263) is `animation: md3-fade-slide-up 400ms emphasized-decelerate both` — animation-origin declarations with fill `both` would pin opacity/transform and swallow a leave transition. `.view-leave-active` sets `animation: none !important` (App.vue:965). Per CSS Cascading Level 4 §6.4, **important author declarations outrank CSS animations** — the pinning is suspended during leave; the 200ms `transform+opacity` transition (App.vue:966-968) then runs from the static base (opacity 1, transform none — identical to the animation's final `fill` state, style.css:219-228) to `.view-leave-to` (opacity 0, translateY(-6px), App.vue:971-974). Vue's leave sequencing (leave-from → forceReflow → double-rAF → leave-to in runtime-dom) commits the from-state before the to-state, so the transition is detected and fires. **No snap.**
- **Enter hold**: for `.view-enter` branches, installed `getTransitionInfo` returns `timeout = max(300ms transition, 400ms animation) = 400ms`, `type = ANIMATION` → Vue holds until `animationend` → the visible 400ms emphasized-decelerate rise (18px per style.css:219-223; the scoped `.view-enter-from` 10px is masked by the animation origin while it lasts — see finding F-2). For the home `<div v-else>` (no `view-enter` class, App.vue:821), enter is the scoped 300ms transition (10px rise; App.vue:950-959). Both hold paths resolve; `whenTransitionEnds` adds `setTimeout(timeout+1)` fallback and an `_endId` staleness token — **no stuck classes, and interrupted transitions resolve safely**, so tab-spam cannot wedge a view in `enter-active`.
- **out-in blank-frame check**: in out-in the old node is removed and the new node inserted within the same patch/task (afterLeave-triggered re-render), so `<main>` never paints an empty frame between views. Total motion time: 200ms leave + 300ms (home) / 400ms (`.view-enter` branches) — within the ORIGINAL_REQUEST R1 200-500ms window; the "500ms dead time" is bounded to the 200ms leave phase before the new view exists; the departing view remains clickable during leave exactly as any Vue transition (identical input surface as pre-M3 for that single frame; the new view is not yet mounted, so no duplicate-target hazard). Skeleton/shimmer spinners keep animating during enter/leave: `animation: none !important` targets only the transitioned root element, not children (App.vue:961-969; children `.stagger-reveal > *` run independently, style.css:266-269).
- **No keep-alive regression**: `<Transition>` without `<KeepAlive>` unmounts/mounts branches exactly like the pre-M3 ladder; component state resets happen in both worlds. Components imported statically (App.vue:14-16) → no async-component transition edge.
- **Branch keys verified from the installed compiler** (`@vue/compiler-core.cjs.js::createCodegenNodeForBranch` → `createChildrenCodegenNode` injects `key: <index>` into every v-if/else-if/else branch) and from compiling the **actual** App.vue template: generated code shows `_Transition {name:"view", mode:"out-in"}` wrapping single-root keyed branches — `key:0` search `<section>`, `key:1` FavoritesView, `key:3` trending `<section>`, `key:4` latest `<section>`… no Fragment wrappers on top-level ladder branches → every branch switch is a distinct element → transition fires on every one of the 8 branches, including same-tag `<section>` ↔ `<section>` swaps. **W1.3 is genuinely live, not regex-passing only.**

### D.4 — Reduced-motion + App.vue interplay is consistent
- Global reduce block kills `.view-enter` animation and forces opacity-only 150ms (style.css:427-446). Scoped reduce block (App.vue:978-990) sets `transition-property: opacity !important; transition-duration: 150ms !important` — scoped class+attr selector outranks the global `*` rule's `transition-duration: 0.01ms !important` (both important author; specificity decides → 150ms) → Vue reads a consistent 150ms → leave/enter resolves at ~151ms. Under reduce everything collapses to a compositor-only opacity fade; no spatial jitter.

### D.5 — VideoPlayerModal: no remaining render edge from the `?.` removal
- `v-if="stream.type !== 'iframe'"` (line 467): the only behavioral difference vs `stream?.type` is when `stream === null` → `stream?.type` was `undefined !== 'iframe'` = true → container pre-M3 would render with a null stream. Post-M3 it doesn't. But that state is **unreachable**: the container renders only inside the overlay gated by `v-if="stream"` (line 308). For every reachable state (non-null stream, any `type` incl. `undefined`), pre/post-M3 boolean is identical → **runtime-equivalent refactor, C1.1 mask-gap closed, no semantic change**.
- ref safety: `initPlayer` guards `!props.stream || !artContainer.value` (line 178) and the stream watcher awaits `nextTick()` before init (lines 228-237) so the keyed-in div exists; container reuse on artplayer→artplayer switch first `destroyPlayer()`s (line 184) → no double-instantiation, no ref-null edge. Escape-hatch `stream?.type === 'iframe'` (line 445) untouched; drawer region untouched (C1.2/C1.4 green).

### D.6 — Suites: meaningful post-M3? (vector 4 challenge result)
- `tests/e2e/*` F6.4 (requestAnimationFrame|throttle, tier1:310-316), B4.5 (onUnmounted-callback mousemove removal, tier2:166-168), C1.1 (non-optional `stream.type !== 'iframe'` + ref="artContainer", tier3:30-40), C1.2 (translateX(100%), tier3:42-48), C3.3 (prefers-reduced-motion|matchMedia, tier3:130-136), W1.3 (`<Transition name="view"`, tier4:53-59) — all six re-assert against real file content, all pass. The regexes are shallow (F6.4 would pass on the word "throttle" in a comment), but each is backed by the deeper semantic evidence in D.1-D.5 here, so the milestones are not merely regex-green.
- `adversarial-scrub-reflow.mjs` and `adversarial-m2.mjs` are player.html/CDP instruments with **zero** assertions against the three M3 source paths (grep confirmed). They remain valid as M2 regression receipts (both re-ran green, §3) but are M3-blind — coverage gap acknowledged and compensated.

## §3 Receipts (verbatim summaries)

```
node tests/e2e/test-runner.mjs
│ TOTAL OVERALL │    82 │     82 │     0 │  80ms │
✓ ALL TESTS PASSED! Material Design 3 motion & animation suite 100% compliant.
```

```
node tests/player-stress-test.mjs
Stress Test Execution Summary: 69 Passed, 0 Failed
Empirically Confirmed Defects: 0
```

```
node tests/challenger-stress-m2-r2.mjs
Challenger Summary: 33 Passed, 0 Failed
```

```
node tests/adversarial-scrub-reflow.mjs
DEEP VERIFICATION SUMMARY: 23/23 PASSED
FAILURES: 0
```

```
node tests/adversarial-m2.mjs
ADVERSARIAL STRESS TEST COMPLETE: 524/524 PASSED
```

All five reproduce the worker's receipts exactly (82/82, 69/0, 33/0, 23/23, 524/524). Playwright/CDP sections confirm: LayoutCount delta 0 across 100 hover cycles, 100 focus cycles, 100 scrub interactions; reduced-motion cascade (player surface) resolves ≤0.01ms.

## §4 Verdict

**APPROVE**

### What I could NOT break (and why)
1. **RAF coalescing** — the `rafId === null` guard + latest-value buffer is the textbook-correct pattern; every interleaving I constructed (event storms, idle-return, cancel races, pending-RAF at unmount) converged to ≤1 reactive write per frame with no stale/orphaned callback.
2. **Reduced-motion kill-box** — the CSS-layer freeze (`transform:none !important` beats inline styles during the async change-event window) is what makes the design airtight; JS early-returns cover the remaining paths; the change-listener race matrix has no losing interleaving.
3. **Leave FOUC / snap** — the `animation:none !important` trick is cascade-correct (L4 §6.4), and Vue 3.5.44's runtime hold/fallback mechanics (verified against the installed source) close both the "transition end never fires" and "interrupted transition" hazards. The 8-branch ladder compiles to keyed single-root blocks in the *actual* installed compiler, so W1.3's runtime behavior is real.
4. **VideoPlayerModal `?.`-removal** — provably runtime-equivalent (gated by parent `v-if="stream"`); no edge where `stream` could be null inside that scope exists in the render tree.
5. **Reflow** — every new animated/transitioned property in the M3 diff is `transform`/`opacity` only; the only full-layout-affecting event is branch mounting (pre-existing, unmounted-on-switch in both before/after).

### Findings (all non-blocking)
- **F-1 (cosmetic, ~1 frame)**: leaving a view *during* its first 400ms enter animation (rapid tab-spam / slash toggle) shows a ≤1-frame "brighten-pop": the mid-animation snapshot (e.g. opacity 0.4) reverts to opacity 1 for one commit frame before the 200ms fade begins, because `animation:none` swaps the filled animation values for the static base at leave-start. Invisible whenever the enter animation has completed (the static base equals the animated end state). The alternative (keeping the animation during leave) would swallow the leave entirely — the worker chose the right trade.
- **F-2 (token asymmetry, by-design)**: scoped `.view-enter-from` uses `translateY(10px)` while `md3-fade-slide-up` starts at `18px`; for `.view-enter` branches the animation origin wins, so the visible start offset is 18px (10px applies only to the home branch). Two enter distances across branches — stylistic, within the MD3 200-500ms/contract window, zero jank/repaint impact.
- **F-3 (contract note, no violation)**: full 150ms/M3SDuration-grounds consistency between the scoped reduce rules and style.css's global reduce rule was audited (specificity resolves the 150ms over the 0.01ms universal) — no fight, but future edits to either block should re-check specificity pairing.

### Honest limitations
- No real-browser run of the **web app** (dev-server/vite launches are prohibited for me; the Playwright instruments target player.html only) → the 60fps claim for AmbientBackground/App.vue rests on source-level compositor analysis + installed-runtime source verification + compiled-output inspection rather than an on-screen FPS counter. Nothing in the trace suggests a non-compositor or reflow path.
- `adversarial-scrub-reflow.mjs` (23) and `adversarial-m2.mjs` (524) are M3-blind (player.html-scoped); their green receipts are regression-only, not M3 coverage.

Verdict rationale: every attack the workflow mandated was executed against the real diffusables — the coalescing, the reduced-motion dead-state, the leave-plays-not-snaps question, the branch-key/multi-root suspicion, the state-preservation suspicion, and the `?.` render-edge — and none produced a compositor violation, reflow, or functional regression. The two residual cosmetic findings are documented, bounded, and do not violate R2 (no jank source: they animate compositor-only properties and resolve by themselves) nor R3.
