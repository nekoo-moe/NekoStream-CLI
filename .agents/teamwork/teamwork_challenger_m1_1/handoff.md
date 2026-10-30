# Milestone 1 Adversarial Challenge & Verification Report: Compositor & Reflow Verification

**Agent**: `teamwork_challenger_m1_1` (Empirical Challenger / Critic)  
**Milestone**: Milestone 1 (Web App MD3 Motion Tokens & Animation Standardization)  
**Date**: 2026-10-30  
**Target Recipient**: Parent Orchestrator (`5ffafcbc-570a-401b-94dd-3e51016ed39b`)  
**Verdict**: **`APPROVE`**  
**Overall Risk Assessment**: **`LOW`**

---

## 1. Observation

Direct empirical inspection and automated execution across all 10 modified project files yielded the following verified facts:

### 1.1 Web App Production Build
Command executed:
```powershell
npm --prefix web run build
```
Result (Exit code 0):
```
vite v6.4.4 building for production...
transforming...
✓ 1620 modules transformed.
rendering chunks...
computing gzip size...
dist/index.html                     1.23 kB │ gzip:   0.72 kB
dist/assets/index-8-Qbsplm.css     71.56 kB │ gzip:  11.54 kB
dist/assets/index-C6UL0hrV.js   1,072.12 kB │ gzip: 328.25 kB
✓ built in 13.78s
```

### 1.2 TypeScript Type-Check
Command executed:
```powershell
npx --prefix web vue-tsc --noEmit
npm run build
```
Result: Both exited with code 0; 0 type errors detected.

### 1.3 E2E Test Suite Execution
#### Tier 1 Execution:
```powershell
node tests/e2e/test-runner.mjs --tier=1
```
Output:
- **31 / 38 tests PASSED** in 4ms.
- All 31 tests covering Milestone 1 web tokens, Tailwind extensions, modal transitions, reflow elimination, and GSAP helpers passed cleanly.
- The 7 remaining failures are strictly isolated to out-of-scope files reserved for subsequent milestones:
  1. `F5.1`: `player.html` missing `--md-sys-motion-easing-emphasized` (Milestone 2)
  2. `F5.2`: `player.html` must define MD3 duration scale (Milestone 2)
  3. `F5.3`: `player.html` `.window-btn` must not animate width (Milestone 2)
  4. `F5.4`: `player.html` loading overlay exit should use emphasized-accelerate (Milestone 2)
  5. `F5.5`: `player.html` Artplayer CSS overrides (Milestone 2)
  6. `F6.4`: `AmbientBackground.vue` mousemove throttling (Milestone 3)
  7. `F7.5`: `player.html` `@media (prefers-reduced-motion: reduce)` rule (Milestone 2)

#### Tier 2 Execution:
```powershell
node tests/e2e/test-runner.mjs --tier=2
```
Output:
- **19 / 19 tests PASSED (100%)** in 6ms.
- 0.01ms reduced-motion duration boundary, extreme duration boundaries, class integrity, and unmount safety confirmed.

#### Tier 4 Execution:
```powershell
node tests/e2e/test-runner.mjs --tier=4
```
Output:
- **9 / 12 tests PASSED** in 17ms.
- Test `W3.1` verifies `HeroBillboard.vue` (no width reflow) and `VideoPlayerModal.vue` (no `transition-[width]`). Both assertions passed. The 3 failures are strictly isolated to `App.vue` view transitions (Milestone 3) and `player.html` window button width reflows (Milestone 2).

### 1.4 Reflow Elimination & Compositor Enforcement
Direct source verification of target components:

1. **`web/src/components/VideoPlayerModal.vue` (Lines 490–498)**:
```html
<!-- Countdown progress bar -->
<div class="h-1 bg-md-surface-container-highest overflow-hidden">
  <div
    class="h-full w-full bg-md-primary origin-left transition-transform duration-1000 ease-linear"
    :style="{ transform: `scaleX(${autoNextCountdown / 10})` }"
  />
</div>
```
- No `width` animation is present.
- Mutates `transform: scaleX(...)` with `origin-left`.
- Governed by `transition-transform duration-1000 ease-linear`, running entirely on the GPU compositor thread without triggering layout reflow.

2. **`web/src/components/HeroBillboard.vue` (Lines 278–288)**:
```html
<button
  v-for="(_, idx) in spotlightList.length"
  :key="idx"
  @click="selectSlide(idx)"
  class="h-2 w-2.5 rounded-full cursor-pointer transition-[transform,background-color,box-shadow] duration-500 ease-md-emphasized origin-center"
  :class="[
    currentIndex === idx
      ? 'scale-x-[3.2] bg-md-primary shadow-sm shadow-md-primary/50'
      : 'bg-md-surface-container-highest/80 hover:bg-md-on-surface-variant'
  ]"
  :title="`Chuyển đến phim ${idx + 1}`"
/>
```
- Indicator pill has fixed base layout dimensions: `w-2.5` (10px) and `h-2` (8px).
- Active state adds `.scale-x-[3.2]` (32px visual width) via GPU transform.
- Layout flow dimensions remain 10px in the flex container; adjacent elements suffer zero DOM reflow during slide transition.
- Explicit transition list: `transition-[transform,background-color,box-shadow]`.

3. **Global Layout Geometry Transition Scan**:
An automated AST/regex scan over all 10 modified files searched for any transition targeting `width`, `height`, `top`, `left`, `bottom`, `right`, `margin`, or `padding`:
- Total geometry transitions found: **0**.

### 1.5 Compiled Bundle Stress-Test
Automated verification script executed against `web/dist/assets/`:
- `index-C6UL0hrV.js` (1,072 kB): Evaluated via Node.js `vm.Script`; parsed with **0 syntax errors**.
- `index-8-Qbsplm.css` (71.5 kB):
  - Braces balance: 838 open, 838 close.
  - Parentheses balance: 1152 open, 1152 close.
  - All 23 MD3 tokens (`--md-sys-motion-easing-*`, `--md-sys-motion-duration-*`) present.
  - `@media (prefers-reduced-motion: reduce)` reset rule present and intact.
  - Tailwind `.scale-x-\[3\.2\]` compiled rule present:
    ```css
    .scale-x-\[3\.2\]{--tw-scale-x: 3.2;transform:translate(var(--tw-translate-x),var(--tw-translate-y)) rotate(var(--tw-rotate)) skew(var(--tw-skew-x)) skewY(var(--tw-skew-y)) scaleX(var(--tw-scale-x)) scaleY(var(--tw-scale-y))}
    ```
  - Easing classes present: `.ease-md-emphasized` (`cubic-bezier(.2,0,0,1)`), `.ease-md-emphasized-decelerate`, `.ease-md-emphasized-accelerate`.

---

## 2. Logic Chain

1. **Empirical Reflow Elimination**:
   - Observations 1.4.1 and 1.4.2 demonstrate that both `VideoPlayerModal.vue` and `HeroBillboard.vue` have replaced geometric layout mutations (`width`) with compositor-only `scaleX` transforms.
   - Observation 1.4.3 proves that across all 10 modified files in Milestone 1, no transitions mutate `width`, `height`, `top`, `left`, `margin`, or `padding`.
   - Consequently, the UI pipeline avoids CPU main-thread reflow (layout calculation) during modal, carousel, and countdown interactions, fulfilling the 60fps compositor mandate.

2. **Compliance with Specifications**:
   - `PROJECT.md` Interface Contracts 1, 2, 3, 4 specify canonical MD3 easing, 16-step durations, asymmetric modal transitions (400ms enter / 200ms exit), and 0.01ms reduced motion reset.
   - Observation 1.3 shows all 31 Milestone 1 feature tests pass in Tier 1, and all 19 boundary tests pass in Tier 2.
   - The failures observed in Tier 1 (7) and Tier 4 (3) are empirically verified to be caused exclusively by out-of-scope files assigned to Milestone 2 (`player.html`) and Milestone 3 (`AmbientBackground.vue`, `App.vue`).

3. **Production Bundle Integrity**:
   - Observation 1.1 and 1.5 confirm that the Vite build compiles without errors or bundle corruption.
   - Astute CSS minification (e.g. `0.2` to `.2`) preserves valid cubic-bezier syntax while maintaining full spec compliance.
   - Node `vm.Script` syntax analysis confirms zero JavaScript parsing defects in the production bundle.

---

## 3. Adversarial Challenges & Stress Test Results

### Challenge Summary
**Overall Risk Assessment**: LOW

### Challenges

#### Challenge 1: Spatial Encroachment in HeroBillboard Indicators
- **Assumption Challenged**: Switching indicator pills from `w-9` (layout width) to `scale-x-[3.2]` (visual transform) maintains visual spacing without clipping or overlapping neighbor dots.
- **Attack Scenario**: Dot width is 10px (`w-2.5`) with `gap-2` (8px). Center-to-center distance between adjacent dots is 18px. At `scaleX(3.2)` from `origin-center`, the active pill extends 16px to each side. An inactive dot has radius 5px. 16px + 5px = 21px > 18px. The active pill visually encroaches upon the neighboring dot by ~3px.
- **Blast Radius**: Minor aesthetic overlap of 3px when active pill is adjacent to inactive dot; zero layout thrashing or CPU reflow.
- **Mitigation**: Purely visual. If designer requires completely non-touching pills without reflow, increasing container gap to `gap-3` (12px) or `gap-3.5` (14px) in future polish is trivial. Does not block M1.

#### Challenge 2: GSAP CustomEase Plugin Registration in Headless / SSR
- **Assumption Challenged**: Calling `CustomEase.create` at module evaluation time in `web/src/lib/gsap.ts` could fail in headless test runners or Node.js SSR environments.
- **Attack Scenario**: Running tests or importing `gsap.ts` in Node.js without `window` or DOM APIs.
- **Blast Radius**: Potential runtime exception on module import.
- **Empirical Test Result**: Verified `gsap.registerPlugin(CustomEase)` executes safely in Node.js. All 19 Tier 2 tests (including `B1.3` GSAP tests) run and pass in Node.js without errors.

### Stress Test Matrix

| Test Scenario | Target | Expected Behavior | Actual Behavior | Result |
|:---|:---|:---|:---|:---:|
| `npm --prefix web run build` | Web Vite | Exit 0, valid chunks in `web/dist` | Exit 0, 1620 modules transformed | **PASS** |
| `npx --prefix web vue-tsc` | Web Vue/TS | Exit 0, 0 type errors | Exit 0, 0 type errors | **PASS** |
| `node tests/e2e/test-runner.mjs --tier=1` | M1 Spec | Pass all 31 M1 tests | 31/31 M1 tests passed | **PASS** |
| `node tests/e2e/test-runner.mjs --tier=2` | Boundaries | Pass all 19 boundary tests | 19/19 passed (100%) | **PASS** |
| `node tests/e2e/test-runner.mjs --tier=4` | Workloads | Pass W3.1 reflow checks on web | HeroBillboard & VideoPlayerModal reflow checks passed | **PASS** |
| Bundle JS Syntax (`vm.Script`) | `index-*.js` | 0 syntax errors | Clean execution, 0 errors | **PASS** |
| Bundle CSS Integrity | `index-*.css` | Balanced braces & parens | 838 open/close, 1152 open/close | **PASS** |
| MD3 CSS Custom Properties | `:root` | All 7 curves, 16 durations | All 23 tokens verified | **PASS** |
| Countdown Progress Bar | `VideoPlayerModal` | Uses `scaleX`, no `width` | `scaleX(${autoNextCountdown / 10})` | **PASS** |
| Billboard Indicator Pills | `HeroBillboard` | Uses `scale-x-[3.2]`, no `width` | `scale-x-[3.2]` with constant `w-2.5` | **PASS** |

### Unchallenged Areas
- Physical hardware GPU rasterization on 120Hz ProMotion displays (requires physical device testing, outside headless CI environment).

---

## 4. Caveats

1. **Subsequent Milestones Pending**:
   - As observed in Tier 1 (7 failures) and Tier 4 (3 failures), the desktop player files (`player.html`, `isolate.css`) belong to Milestone 2, and ambient background damping (`AmbientBackground.vue`) and view transitions (`App.vue`) belong to Milestone 3. These failures are expected and intentional at this stage of the project roadmap.
2. **Backdrop Click Event Propagation**:
   - All modal backdrops properly attach `@click.self="emit('close')"` and modal inner surfaces use `@click.stop`, preventing misclicks on dialog surfaces from unintentionally dismissing modals.

---

## 5. Conclusion

Based on empirical testing, static source audit, production bundle verification, and test execution:
- **Zero layout geometry transitions** exist in the modified Milestone 1 codebase.
- `VideoPlayerModal.vue` countdown progress is 100% compositor-driven via `scaleX(...)`.
- `HeroBillboard.vue` indicator pills are 100% compositor-driven via `scale-x-[3.2]`.
- All 31 Milestone 1 tests across the test suites pass.
- Web app and root project builds succeed with exit code 0 and 0 TypeScript errors.

**Verdict: `APPROVE`**

---

## 6. Verification Method

To independently verify these findings:

```powershell
# 1. Build the Web Application
npm --prefix web run build

# 2. Verify TypeScript Types
npx --prefix web vue-tsc --noEmit

# 3. Run Milestone 1 Feature Tests
node tests/e2e/test-runner.mjs --tier=1

# 4. Run Boundary & Corner Case Tests
node tests/e2e/test-runner.mjs --tier=2

# 5. Run Workload Tests (verifying W3.1 web reflow checks)
node tests/e2e/test-runner.mjs --tier=4
```

### Invalidation Conditions
The verdict is invalidated if:
- `npm --prefix web run build` fails or outputs broken bundles.
- `node tests/e2e/test-runner.mjs --tier=1` reports failures in any test outside `player.html` or `AmbientBackground.vue`.
- Any transition in `web/src/components/` mutates `width`, `height`, `margin`, or `padding`.
