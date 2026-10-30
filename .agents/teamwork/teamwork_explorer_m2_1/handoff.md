# Handoff Report: Milestone 2 — Desktop App & Player (Tokens & Reduced Motion)

## 1. Observation

### 1.1 Direct Baseline Test Execution
Execution of Tier 1 tests via `node tests/e2e/tier1-tokens.test.mjs` yields direct failures on tests F5.1, F5.2, and F7.5:
```
  F5: Desktop Player Tokens & Compositor Overrides
    ✗ F5.1: player.html defines complete MD3 motion curves in :root (0ms)
      player.html missing --md-sys-motion-easing-emphasized
    ✗ F5.2: player.html defines MD3 duration tokens in :root (0ms)
      player.html must define MD3 duration scale
...
  F7: Universal Reduced Motion Specification (R3)
    ✗ F7.5: player.html includes @media (prefers-reduced-motion: reduce) rule (0ms)
      player.html must declare prefers-reduced-motion: reduce
```

### 1.2 Inspection of `player.html` (`:root` Lines 8–17)
In `player.html`, lines 8–17 currently define only 6 color tokens and a single motion token:
```html
8:     :root {
9:       /* NekoStream Material 3 dark tokens (matches the web app) */
10:       --md-sys-color-surface-container-lowest: #0f0d13;
11:       --md-sys-color-on-surface: #e6e0e9;
12:       --md-sys-color-on-surface-variant: #cac4d0;
13:       --md-sys-color-primary: #ff5c93;
14:       --md-sys-color-on-primary: #380018;
15:       --md-sys-color-outline-variant: #49454f;
16:       --md-sys-motion-easing-emphasized-decelerate: cubic-bezier(0.05, 0.7, 0.1, 1);
17:     }
```
Missing from `:root`:
- 6 of the 7 canonical MD3 easing curves (`--md-sys-motion-easing-emphasized`, `--md-sys-motion-easing-emphasized-accelerate`, `--md-sys-motion-easing-standard`, `--md-sys-motion-easing-standard-decelerate`, `--md-sys-motion-easing-standard-accelerate`, `--md-sys-motion-easing-linear`).
- The entire 16-step MD3 duration scale (`--md-sys-motion-duration-short1` through `--md-sys-motion-duration-extra-long4`).
- Semantic aliases (`--md-sys-motion-duration-short`, `--md-sys-motion-duration-medium`, `--md-sys-motion-duration-long`, `--md-sys-motion-duration-extra-long`).
- Hyphenated aliases matching `web/src/style.css` (`--md-sys-motion-duration-short-1` through `extra-long-4`).

### 1.3 Inspection of `player.html` Motion Elements and Absence of Reduced Motion
In `player.html`:
- Lines 61–126 define window button hover transitions:
  ```css
  .window-dot {
    transition: transform 0.18s ease, background 0.18s ease, border-color 0.18s ease;
  }
  .window-btn {
    transform: translateX(12px) scale(0.82);
    transition: width 0.2s ease, margin-right 0.2s ease, opacity 0.16s ease, transform 0.2s ease, background 0.15s ease, color 0.15s ease;
  }
  ```
- Lines 127–171 define loading overlay and infinite spinner animations:
  ```css
  #loading-overlay {
    transition: opacity 0.5s var(--md-sys-motion-easing-emphasized-decelerate);
  }
  .spinner {
    animation: spin 0.9s linear infinite;
  }
  .loading-text::after {
    animation: dots 1.4s steps(4, end) infinite;
  }
  ```
- Lines 1–172 contain zero `@media (prefers-reduced-motion: reduce)` declarations.

### 1.4 Reference Implementation in `web/src/style.css`
In `web/src/style.css` (lines 44–95 and 419–474), the MD3 motion system is defined:
- 7 canonical curves with explicit bezier coordinates `(0.2, 0.0, 0.0, 1.0)`, `(0.05, 0.7, 0.1, 1.0)`, `(0.3, 0.0, 0.8, 0.15)`, `(0.2, 0.0, 0.0, 1.0)`, `(0.0, 0.0, 0.2, 1.0)`, `(0.4, 0.0, 1.0, 1.0)`, `(0.0, 0.0, 1.0, 1.0)`.
- 16 ladder steps spanning 50ms to 1000ms.
- Universal reduced-motion reset using `animation-duration: 0.01ms !important` and `transition-duration: 0.01ms !important`.

---

## 2. Logic Chain

1. **Step 1 (Token Parity)**:
   From Observation 1.1 and 1.2, tests F5.1 and F5.2 assert that `player.html` must define the complete MD3 motion easing curves and duration ladder. `player.html` currently defines only `--md-sys-motion-easing-emphasized-decelerate`. Adopting the identical token declarations from `web/src/style.css` guarantees full interface parity across both the Web app and Desktop player, satisfying `PROJECT.md` Interface Contract 1 and resolving F5.1 and F5.2.

2. **Step 2 (Reduced Motion Accessibility Contract)**:
   From Observation 1.1, 1.3, and `PROJECT.md` Interface Contract 4, accessibility standard R3 requires `@media (prefers-reduced-motion: reduce)` in `player.html`. Test F7.5 directly asserts the presence of this media query.

3. **Step 3 (Safety of 0.01ms Universal Reset)**:
   From `tests/e2e/tier2-boundaries.test.mjs` (test B1.1), reduced motion must use `0.01ms` (rather than `0s` or `0ms`) to avoid edge cases where browser animation/transition event listeners (`transitionend`, `animationend`) are skipped or throw division-by-zero errors in CSS calc engines, while rendering instantaneously to human eyes.

4. **Step 4 (Targeted UI Stabilization Under Reduced Motion)**:
   - Infinite animations (`.spinner` rotating via `@keyframes spin` and `.loading-text::after` cycling via `@keyframes dots`) cause visual distraction and vestibular discomfort. Under reduced motion, `.spinner` animation must be set to `none !important`, maintaining a static circular indicator with gentle opacity (`0.8`), and `.loading-text::after` set to static `'...'`.
   - `#loading-overlay` fade must resolve instantaneously (`transition-duration: 0.01ms !important`).
   - Interactive transforms on `.window-btn` and `.window-dot` (`scale`, `translateX`) and staggered transition delays (`transition-delay: 0s !important`) must be suppressed.
   - Artplayer controls (`.art-bottom`, `.art-progress`, `.art-control-progress`, `.art-control-progress-inner`, `.art-layer-volume`, `.art-setting`, `.art-setting-panel`, `.art-toast`, `.art-hud`) must disable transforms and transitions under reduced motion.

---

## 3. Caveats

- **Scope Boundary**: This report formulates the token foundation and reduced-motion block for `player.html`. Other Milestone 2 items (such as eliminating `width` reflow on `.window-btn` in lines 78–118, setting `#loading-overlay` exit easing to `emphasized-accelerate`, and Artplayer control overrides) are coordinated in parallel but are directly unblocked by having these tokens and media queries in place.
- **No Caveats on Specifications**: The token names, bezier coordinates, duration ladder values, and 0.01ms timing are completely aligned with `PROJECT.md`, `web/src/style.css`, and automated tests.

---

## 4. Conclusion & Actionable Replacement Chunks for Worker

### Replacement Chunk 1: Complete MD3 Motion Tokens in `:root` (`player.html`)

**Target File**: `c:\Users\heiznerd nguyen\Documents\NekoStream-CLI\player.html`  
**Target Range**: Lines 8–17  

**Target Content**:
```css
    :root {
      /* NekoStream Material 3 dark tokens (matches the web app) */
      --md-sys-color-surface-container-lowest: #0f0d13;
      --md-sys-color-on-surface: #e6e0e9;
      --md-sys-color-on-surface-variant: #cac4d0;
      --md-sys-color-primary: #ff5c93;
      --md-sys-color-on-primary: #380018;
      --md-sys-color-outline-variant: #49454f;
      --md-sys-motion-easing-emphasized-decelerate: cubic-bezier(0.05, 0.7, 0.1, 1);
    }
```

**Replacement Content**:
```css
    :root {
      /* NekoStream Material 3 dark tokens (matches the web app) */
      --md-sys-color-surface-container-lowest: #0f0d13;
      --md-sys-color-on-surface: #e6e0e9;
      --md-sys-color-on-surface-variant: #cac4d0;
      --md-sys-color-primary: #ff5c93;
      --md-sys-color-on-primary: #380018;
      --md-sys-color-outline-variant: #49454f;

      /* ── MD3 Motion Tokens ─────────────────────────────────────────────── */
      /* MD3 Easing Curves (7 Canonical Sets) */
      --md-sys-motion-easing-emphasized: cubic-bezier(0.2, 0.0, 0.0, 1.0);
      --md-sys-motion-easing-emphasized-decelerate: cubic-bezier(0.05, 0.7, 0.1, 1.0);
      --md-sys-motion-easing-emphasized-accelerate: cubic-bezier(0.3, 0.0, 0.8, 0.15);
      --md-sys-motion-easing-standard: cubic-bezier(0.2, 0.0, 0.0, 1.0);
      --md-sys-motion-easing-standard-decelerate: cubic-bezier(0.0, 0.0, 0.2, 1.0);
      --md-sys-motion-easing-standard-accelerate: cubic-bezier(0.4, 0.0, 1.0, 1.0);
      --md-sys-motion-easing-linear: cubic-bezier(0.0, 0.0, 1.0, 1.0);

      /* MD3 Duration Scale (Full 16-Step Scale) */
      --md-sys-motion-duration-short1: 50ms;
      --md-sys-motion-duration-short2: 100ms;
      --md-sys-motion-duration-short3: 150ms;
      --md-sys-motion-duration-short4: 200ms;
      --md-sys-motion-duration-medium1: 250ms;
      --md-sys-motion-duration-medium2: 300ms;
      --md-sys-motion-duration-medium3: 350ms;
      --md-sys-motion-duration-medium4: 400ms;
      --md-sys-motion-duration-long1: 450ms;
      --md-sys-motion-duration-long2: 500ms;
      --md-sys-motion-duration-long3: 550ms;
      --md-sys-motion-duration-long4: 600ms;
      --md-sys-motion-duration-extra-long1: 700ms;
      --md-sys-motion-duration-extra-long2: 800ms;
      --md-sys-motion-duration-extra-long3: 900ms;
      --md-sys-motion-duration-extra-long4: 1000ms;

      /* Backward Compatibility Semantic Aliases */
      --md-sys-motion-duration-short: var(--md-sys-motion-duration-short4);      /* 200ms */
      --md-sys-motion-duration-medium: var(--md-sys-motion-duration-medium3);   /* 350ms */
      --md-sys-motion-duration-long: var(--md-sys-motion-duration-long2);       /* 500ms */
      --md-sys-motion-duration-extra-long: var(--md-sys-motion-duration-extra-long1); /* 700ms */

      /* Hyphenated aliases for tooling & framework safety */
      --md-sys-motion-duration-short-1: var(--md-sys-motion-duration-short1);
      --md-sys-motion-duration-short-2: var(--md-sys-motion-duration-short2);
      --md-sys-motion-duration-short-3: var(--md-sys-motion-duration-short3);
      --md-sys-motion-duration-short-4: var(--md-sys-motion-duration-short4);
      --md-sys-motion-duration-medium-1: var(--md-sys-motion-duration-medium1);
      --md-sys-motion-duration-medium-2: var(--md-sys-motion-duration-medium2);
      --md-sys-motion-duration-medium-3: var(--md-sys-motion-duration-medium3);
      --md-sys-motion-duration-medium-4: var(--md-sys-motion-duration-medium4);
      --md-sys-motion-duration-long-1: var(--md-sys-motion-duration-long1);
      --md-sys-motion-duration-long-2: var(--md-sys-motion-duration-long2);
      --md-sys-motion-duration-long-3: var(--md-sys-motion-duration-long3);
      --md-sys-motion-duration-long-4: var(--md-sys-motion-duration-long4);
      --md-sys-motion-duration-extra-long-1: var(--md-sys-motion-duration-extra-long1);
      --md-sys-motion-duration-extra-long-2: var(--md-sys-motion-duration-extra-long2);
      --md-sys-motion-duration-extra-long-3: var(--md-sys-motion-duration-extra-long3);
      --md-sys-motion-duration-extra-long-4: var(--md-sys-motion-duration-extra-long4);
    }
```

---

### Replacement Chunk 2: Comprehensive `@media (prefers-reduced-motion: reduce)` in `player.html`

**Target File**: `c:\Users\heiznerd nguyen\Documents\NekoStream-CLI\player.html`  
**Target Range**: Lines 165–172 (before `</style>`)  

**Target Content**:
```css
    @keyframes dots {
      0% { content: ''; }
      25% { content: '.'; }
      50% { content: '..'; }
      75% { content: '...'; }
      100% { content: ''; }
    }
  </style>
```

**Replacement Content**:
```css
    @keyframes dots {
      0% { content: ''; }
      25% { content: '.'; }
      50% { content: '..'; }
      75% { content: '...'; }
      100% { content: ''; }
    }

    /* ── MD3 Accessibility: Reduced Motion ───────────────────────────────── */
    @media (prefers-reduced-motion: reduce) {
      *, *::before, *::after {
        animation-duration: 0.01ms !important;
        animation-iteration-count: 1 !important;
        transition-duration: 0.01ms !important;
        scroll-behavior: auto !important;
      }

      /* Disable spinner infinite rotation and provide static indicator */
      .spinner {
        animation: none !important;
        border-top-color: var(--md-sys-color-primary) !important;
        opacity: 0.8 !important;
      }

      /* Stop animated loading ellipsis */
      .loading-text::after {
        animation: none !important;
        content: '...' !important;
      }

      /* Instant fade for loading overlay */
      #loading-overlay {
        transition-duration: 0.01ms !important;
      }

      /* Zero out transforms and delays on frameless window controls */
      .window-dot,
      .window-btn,
      .window-controls:hover .window-dot,
      .window-controls:focus-within .window-dot,
      .window-controls:hover .window-btn,
      .window-controls:focus-within .window-btn {
        transform: none !important;
        transition-delay: 0s !important;
      }

      /* Zero out transforms and transitions on Artplayer video player UI */
      .art-video-player,
      .art-bottom,
      .art-progress,
      .art-control-progress,
      .art-control-progress-inner,
      .art-layer-volume,
      .art-setting,
      .art-setting-panel,
      .art-notice,
      .art-toast,
      .art-hud {
        transform: none !important;
        transition-duration: 0.01ms !important;
        animation: none !important;
      }
    }
  </style>
```

---

## 5. Verification Method

### 5.1 Automated Command-Line Verification
Run the Tier 1 E2E suite and check tests F5.1, F5.2, and F7.5:
```bash
node tests/e2e/tier1-tokens.test.mjs
```
Expected output:
- `✓ F5.1: player.html defines complete MD3 motion curves in :root`
- `✓ F5.2: player.html defines MD3 duration tokens in :root`
- `✓ F7.5: player.html includes @media (prefers-reduced-motion: reduce) rule`

Run the full test runner:
```bash
node tests/e2e/test-runner.mjs --tier=1
```

### 5.2 File Content Inspection
Verify with `view_file` on `player.html`:
- Inspect lines 8–65 to confirm all 7 easing curves and 16 duration tokens + aliases are present on `:root`.
- Inspect the media query block before `</style>` to confirm the presence of `@media (prefers-reduced-motion: reduce)`.

### 5.3 Invalidation Conditions
- Any removal or misspelling of `--md-sys-motion-easing-emphasized`, `--md-sys-motion-easing-emphasized-decelerate`, `--md-sys-motion-easing-emphasized-accelerate`, or `--md-sys-motion-easing-standard`.
- Using `0s` instead of `0.01ms` in the reduced-motion block (violating boundary test B1.1).
- Placing the `@media (prefers-reduced-motion: reduce)` block outside `<style>` tags.
