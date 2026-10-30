# Reviewer Handoff — teamwork_reviewer_m3_2 (MD3 motion & a11y compliance review of teamwork_worker_m3)

Date: 2026-10-30
Scope reviewed: `web/src/App.vue`, `web/src/components/AmbientBackground.vue`, `web/src/components/VideoPlayerModal.vue` (git diff verified verbatim) against `.agents/skills/material-3/SKILL.md` motion spec (lines 137–155), `web/src/style.css` baseline (motion tokens :root lines 46–86, `.view-enter` line 261, global reduce block lines 418–446), and the Vue 3.5.44 compiler source installed in `web/node_modules/@vue/compiler-core`.

## §1 MD3 Compliance Table

| # | Element | MD3 Spec (SKILL.md) | Actual implementation | Verdict |
|---|---------|--------------------|-----------------------|---------|
| 1 | App.vue view **enter** (App.vue:950–959) | Emphasized decelerate `cubic-bezier(0.05, 0.7, 0.1, 1)`, 300–400ms | Token `--md-sys-motion-duration-medium2` (=300ms, style.css:60) + easing var fallback `cubic-bezier(0.05, 0.7, 0.1, 1)` (App.vue:952–953); easing literal is byte-equal to SKILL.md:151 and style.css:47 | ✅ PASS |
| 2 | App.vue view **enter for branches carrying `.view-enter`** (7 of 8 branches: search, Favorites, History, trending, latest, schedule, genre — App.vue:506, 557, 566, 576, 639, 702, 713) | Emphasized decelerate, 300–400ms | These branches keep style.css `.view-enter` (style.css:261–263) = `md3-fade-slide-up @ medium4 (400ms) emphasized-decelerate both` → visible enter is the spec-exact 400ms keyframe; scoped 300ms transition simultaneously targets the same compositor state and converges to the identical end keyframe (opacity 1 / translateY 0) | ✅ PASS (note P2-1) |
| 3 | App.vue view **leave** (App.vue:961–974) | Emphasized accelerate `cubic-bezier(0.3, 0, 0.8, 0.15)`, 200ms | Token `--md-sys-motion-duration-short4` (=200ms, style.css:58) + easing var fallback byte-equal to SKILL.md:152 / style.css:48; `.view-leave-to { opacity: 0; transform: translateY(-6px) }` | ✅ PASS — **perceptually real**, see finding F-A below |
| 4 | Compositor-only (R2, App.vue:947–948) | transform/opacity only | Both rules only transition `transform` + `opacity`; `mode="out-in"` keeps one viewport in flow at a time; no layout-affecting property touched | ✅ PASS |
| 5 | App.vue scoped **reduced-motion** (App.vue:978–990) | R3: complex motion collapses to simple, layout intact | 150ms `opacity`-only fade, `transform: none !important` on active/from/to for both enter and leave; cuts the global universal 0.01ms kill (style.css:420–425) via higher-specificity same-importance rule → perceptible but non-spatial fade, exactly mirroring style.css's own named-class convention (style.css:442–446) | ✅ PASS |
| 6 | AmbientBackground **reduced-motion core** (AmbientBackground.vue:13–24, 27, 42–50) | Respect `prefers-reduced-motion` incl. runtime toggling | `matchMedia('(prefers-reduced-motion: reduce)')` guarded SSR-safe (typeof window + function check, line 43); initial read (line 45) AND live `addEventListener('change', …)` (line 46); `handleMouseMove` early-returns when reduced (line 27); on toggle-on: cancels in-flight RAF, zeroes `pointerX/pointerY` (lines 16–22) | ✅ PASS |
| 7 | AmbientBackground **pointer-follow reset + freeze** (AmbientBackground.vue:68–75, 79–86) | No motion when reduced, incl. mid-flight | Inline transform binding becomes `undefined` when reduced (lines 70, 74) → no inline style rendered; scoped `@media (prefers-reduced-motion: reduce) { .ambient-orb { transform: none !important; transition: none !important } }` (lines 80–85) — author-`!important` beats inline-normal in the cascade, so even a stale frame can't leak; mid-flight race closed by RAF cancel + early-return | ✅ PASS |
| 8 | AmbientBackground **performance hygiene** (AmbientBackground.vue:29–40) | R2 60fps | Per-event reactive mutation eliminated: handler buffers into non-reactive `targetX/targetY` and coalesces to exactly one `requestAnimationFrame` per frame (`rafId === null` guard, lines 33–39) → ≤60 reactive updates/sec, `translate3d` compositor-only; `mousemove` passive (line 49); RSS of listeners: RAF cancel + both removes in `onUnmounted` (lines 52–61, B4.5 literal `window.removeEventListener('mousemove', handleMouseMove)` preserved at line 57) | ✅ PASS |
| 9 | VideoPlayerModal.vue **v-if change** (line 467) | No motion/a11y regression | One line `stream?.type` → `stream.type`, strictly inside the `v-if="stream"` guarded Transition child (line 308); iframe branch `v-else-if="stream"` (line 474) untouched; `.drawer-*` transitions and their reduced-motion block (lines 616–646) untouched; leaving subtree is retained by the Transition and not re-evaluated, so no null deref path exists | ✅ PASS |
| 10 | **Token hygiene** | No non-token timings contradicting the MD3 system | New rules reference real tokens defined at style.css `:root` (`short4`=200ms line 58, `medium2`=300ms line 60, accelerated/decelerated beziers lines 47–48) with correct literal fallbacks; the bare `150ms` reduced-motion duration reproduces the existing house convention (style.css:444); `translateY(10px/−6px)` are geometry (no token class exists for distances) | ✅ PASS |

### F-A — Is the leave transition actually perceptually present? (the review-focus question)

**Yes — genuinely animating, and provably so.** The reasoning chain, all verified in source:

1. Leaving sections permanently carry the global `.view-enter` class (style.css:261–263): `animation: md3-fade-slide-up 400ms emphasized-decelerate both`. The `both` fill keeps the completed animation "applied" indefinitely, holding opacity=1 / translateY(0) (style.css:219–228) above normal author values. Without intervention, a leave transition's computed values would never visually manifest — the element disappears at Vue's post-wait moment with no visible fade.
2. `.view-leave-active { animation: none !important }` (App.vue:965) removes that animation **for exactly the leave window**. With the animation suspended, `opacity` interpolates 1→0 and `transform` none→translateY(-6px) over 200ms with emphasized-accelerate — a real, visible fade.
3. Vue's end detection reads the computed `transition-duration` (200ms) from the same rule — no double-wait, no timeout hacking.
4. Branch change really fires the transition: same-tag `<section>`/`<div>` switches are forced to unmount/mount because the installed Vue compiler (verified, `compiler-core.esm-bundler.js:3979–3999` processIf assigns sequential branch indices; `:4108–4118` `createChildrenCodegenNode` injects `key: keyIndex` into every v-if/else-if/else branch) gives each branch a unique numeric key → no in-place patching, leave/enter genuinely run at runtime.
5. All Transition children are single-rooted (FavoritesView.vue:81, HistoryView.vue:76, ScheduleView.vue:417) → no silent transition skip.

Conclusion: the leave is **not** "disabled-but-documented"; `animation: none !important` is the load-bearing line that *enables* the 200ms fade. (P2-4 flags that anyone removing it would silently restore the hard-cut.)

## §2 Findings

### P0 — none.

### P2 (non-blocking)

- **P2-1 — Enter duration non-uniformity across branches.** The 7 `.view-enter` branches visually enter via the 400ms `md3-fade-slide-up` animation (style.css:262), while the home `<div v-else>` (App.vue:821, no `view-enter` class) enters via the scoped 300ms transition. Both sit inside MD3's sanctioned 300–400ms emphasized-decelerate window and both end at opacity 1 / translateY 0, so no visual glitch at the handover (~0.2px residual at the 300/400ms seam of a decelerate curve — imperceptible). Cosmetic future unification only.
- **P2-2 — Ambient orbs retain the pre-existing non-token Tailwind `transition-transform duration-700 ease-out`** (AmbientBackground.vue:69, 73 — present in the before-state byte-for-byte, only `ambient-orb` was added). Neither value is an MD3 token. Out-of-diff (pre-M3), compositor-only, smoothed by design, and fully neutralized under reduced motion by `transition: none !important`; flagging for a future R1 sweep, not a defect of this milestone.
- **P2-3 — No `MediaQueryList.addListener` fallback** for the reduce-toggle listener (AmbientBackground.vue:46). `addEventListener` on MediaQueryList is supported everywhere current (Safari 14+, 2020+); optional hardening only.
- **P2-4 — `animation: none !important` in `.view-leave-active` is load-bearing** (App.vue:965), as reasoned in F-A. The inline comment (App.vue:962–964) documents exactly why it exists — good. Challengers should treat removal of this line as a motion regression, not cleanup.
- **P2-5 — Informational:** under reduced motion the scoped 150ms override beats the global universal `0.01ms` rule purely by specificity/source-order (App.vue:978–990 after the base rules, scoped attr → 0-2-0 vs `*`). This is the same structure style.css already uses for its named classes, so the convention is consistent, but it silently depends on rule ordering within the scoped block — stable today.

## §3 Receipts (verbatim, from this reviewer's own runs, 2026-10-30)

### (1) `npm --prefix web run build` (my exclusive build responsibility — run once, exit 0)
```
vite v6.4.4 building for production...
transforming...
✓ 1622 modules transformed.
rendering chunks...
computing gzip size...
dist/index.html                   1.23 kB │ gzip:   0.72 kB
dist/assets/index-6pPKB7F4.css   72.76 kB │ gzip: 11.69 kB
dist/assets/index-Dv5WGppR.js  1,073.27 kB │ gzip: 328.59 kB
(!) Some chunks are larger than 500 kB after minification. Consider:
- Using dynamic import() to code-split the application
- Use build.rollupOptions.output.manualChunks to improve chunking: https://rollupjs.org/configuration-options/#output-manualchunks
- Adjust chunk size limit for this warning via build.chunkSizeWarningLimit.
✓ built in 9.39s
```
Pre-existing chunk-size warning only; no errors. Artifact content hashes (`index-6pPKB7F4.css`, `index-Dv5WGppR.js`) reproduce the worker's reported hashes byte-identically.

### (2) `node tests/e2e/test-runner.mjs` — run AFTER the build (W3.3/W3.4 audited against the fresh dist above)
```
Running Tier 1: Feature Coverage... PASSED (38/38 in 3ms)
Running Tier 2: Boundary & Corner Cases... PASSED (19/19 in 2ms)
Running Tier 3: Cross-Feature Interactions... PASSED (13/13 in 2ms)
Running Tier 4: Real-World Workloads... PASSED (12/12 in 10ms)
│ TOTAL OVERALL │ 82 │ 82 │ 0 │ 37ms │
✓ ALL TESTS PASSED! Material Design 3 motion & animation suite 100% compliant.
```

### (3) Reviewer integrity declaration
- No repo file modified; no commits; no tests/ touched. This reviewer only ran the two mandated commands and the compiler-source / file reads cited above (all reads under `web/src`, `web/node_modules/@vue/compiler-core`).
- Baseline W1.3 left-transition analysis independently re-derived in F-A (not taken on faith from the worker's handoff).

## §4 Verdict

**APPROVE.**

- Every motion value introduced matches MD3 exactly: leave = 200ms emphasized-accelerate (spec line 144/152), enter = 300ms scoped transition (within the 300–400ms emphasized-decelerate window; 7 branches resolve to the spec-exact 400ms), curves byte-match the SKILL.md CSS values and the repo's own `:root` tokens (style.css:47–48, 58, 60).
- The review-focus suspicion is **cleared**: the leave fade is perceptually real and enabled — not disabled — by `animation: none !important` (App.vue:965); the transition branch exchange is genuinely triggered at runtime (compiler-injected branch keys verified in the installed Vue 3.5.44 compiler source).
- Only transform/opacity are animated anywhere in the diff; `mode="out-in"` guarantees no concurrent layout.
- Reduced-motion treatment is complete and live-toggle-aware on both new surfaces (view ladder: 150ms opacity-only fade consistent with the style.css house convention; ambient background: early-return + RAF cancel + pointer reset + inline-transform removal + scoped freeze), and layout integrity is preserved under reduce.
- AmbientBackground is a genuine 60fps-grade rewrite (coalesced RAF, passive listener, zero unclean teardown), and the VideoPlayerModal one-liner is motion/a11y neutral with the drawer transitions and their reduce block confirmed untouched.
- No P0 findings; P2 items are cosmetic/out-of-diff/informational only.
