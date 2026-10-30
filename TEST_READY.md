# E2E Test Suite Ready (`TEST_READY.md`)

## Status: COMPLETE & READY FOR MILESTONE VERIFICATION

The comprehensive Material Design 3 motion and animation E2E test suite has been built, documented, and verified.

---

## 1. Test Suite Summary

- **Test Infrastructure Architecture Document**: `TEST_INFRA.md`
- **Master Test Runner**: `tests/e2e/test-runner.mjs`
- **Shared Test Harness & Assertions**: `tests/e2e/helpers.mjs`
- **Total Test Cases**: **82 executable tests** across 4 tiers
- **Execution Performance**: **~42ms** total runtime (zero external dependencies)

### Tier Breakdown

| Tier | Test Suite File | Coverage Scope | Test Count | Pass (Baseline) | Fail (To Implement) |
|:---|:---|:---|:---:|:---:|:---:|
| **Tier 1** | `tests/e2e/tier1-tokens.test.mjs` | MD3 Easing, Duration ladder, Tailwind extensions, Modals, Player tokens, Reflow, Reduced motion | 38 | 8 | 30 |
| **Tier 2** | `tests/e2e/tier2-boundaries.test.mjs` | Zero durations, Extreme durations, Missing CSS fallbacks, Rapid unmount/ESC, Class typos | 19 | 11 | 8 |
| **Tier 3** | `tests/e2e/tier3-combinations.test.mjs` | Pairwise: Video + Drawer, Hover Popover + Modal, Reduced Motion + Dark Theme + View Transitions | 13 | 10 | 3 |
| **Tier 4** | `tests/e2e/tier4-workloads.test.mjs` | End-to-end user navigation flow, Video player launch/auto-hide lifecycle, 60fps compositor audit | 12 | 7 | 5 |
| **TOTAL** | — | **Full MD3 Motion Specification** | **82** | **36** | **46** |

---

## 2. How to Run the Tests

### Master Runner (All Tiers)
```bash
node tests/e2e/test-runner.mjs
```

### Verbose Mode (Shows full test tree with timings)
```bash
node tests/e2e/test-runner.mjs --verbose
```

### Individual Tier Execution
```bash
node tests/e2e/test-runner.mjs --tier=1
node tests/e2e/test-runner.mjs --tier=2
node tests/e2e/test-runner.mjs --tier=3
node tests/e2e/test-runner.mjs --tier=4
```

### Direct Standalone Tier Execution
```bash
node tests/e2e/tier1-tokens.test.mjs
node tests/e2e/tier2-boundaries.test.mjs
node tests/e2e/tier3-combinations.test.mjs
node tests/e2e/tier4-workloads.test.mjs
```

---

## 3. Discovered Implementation Defects & Roadmap for M1, M2, M3

The test runner accurately flags **46 specific implementation gaps** representing the required changes for the implementation milestones:

1. **Milestone M1 (Web App Tokens & Modals)**:
   - Complete 7 canonical MD3 easing curves and 16-step duration scale in `web/src/style.css` `:root`.
   - Add `transitionTimingFunction` (`md-emphasized*`, `md-standard*`) and `transitionDuration` (`md-short-1` to `md-extra-long-4`) to `web/tailwind.config.js`.
   - Wrap `DetailModal.vue`, `GenrePickerModal.vue`, and `LoginModal.vue` in `<Transition>` with asymmetric MD3 curves (400ms enter decel, 200ms exit accel).
   - Fix undefined `animate-scale-in` class in `GenrePickerModal.vue`.
   - Wrap provider and user account menus in `TopAppBar.vue` with animated `<Transition>`.
   - Update `AnimeCard.vue` `.preview-pop-*` from non-standard bezier to MD3 250ms decel enter / 150ms accel exit.
   - Update `gsap.ts` helper curves to MD3 timing and check `prefers-reduced-motion`.

2. **Milestone M2 (Desktop Player Tokens & Overrides)**:
   - Define MD3 motion easing curves and duration ladder in `player.html` `:root`.
   - Refactor `.window-btn` and `.window-dot` in `player.html`: eliminate `width` and `margin-right` animations; animate `transform` and `opacity`.
   - Update `#loading-overlay` exit with `emphasized-accelerate` (200ms) and `.spinner` with standard MD3 motion.
   - Add Artplayer CSS overrides in `player.html` (`--art-transition-duration: 300ms`, MD3 curves for controls/toast/panels).
   - Refactor `.art-control-progress-inner` from `height` reflow to compositor `transform: scaleY(...)`.

3. **Milestone M3 (60fps Performance Optimization & Reduced Motion)**:
   - Eliminate `width` reflow in `HeroBillboard.vue` slide indicators (replace `w-9` transition with `transform: scaleX`).
   - Eliminate `transition-[width] ease-linear` in `VideoPlayerModal.vue` auto-next countdown (replace with `transform: scaleX` and MD3 easing).
   - Throttle/damp pointer tracking in `AmbientBackground.vue` using `requestAnimationFrame`.
   - Implement universal `@media (prefers-reduced-motion: reduce)` in `web/src/style.css` and `player.html` (duration 0.01ms, infinite animation suppression).

---

## 4. Acceptance Criteria Verification

- [x] All 82 test cases derived from authoritative specifications (`PROJECT.md` & `ORIGINAL_REQUEST.md`).
- [x] Opaque-box execution verifying static source, CSS custom properties, and production build outputs (`dist/index.js`, `web/dist/`).
- [x] Fast, deterministic execution without flaky timers or unhandled promises.
- [x] Exits with code 0 on all tests passing, non-zero (1) on failure.
