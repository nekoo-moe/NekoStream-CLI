# Handoff Report: Artplayer MD3 CSS Overrides & Progress Bar Reflow Elimination

## 1. Observation

### 1.1 Baseline E2E Test Suite Status
Running `node tests/e2e/test-runner.mjs --tier=1` reports failure 5 out of 7:
```
  5. [Tier 1: Feature Coverage] F5: Desktop Player Tokens & Compositor Overrides > F5.5: Artplayer CSS overrides in player.html use MD3 transitions and curves
     Reason: player.html should configure --art-transition-duration
```
Inspection of `tests/e2e/tier1-tokens.test.mjs` lines 260–272 reveals the exact validation requirements:
```javascript
  test('F5.5: Artplayer CSS overrides in player.html use MD3 transitions and curves', () => {
    assert.includes(playerHtml, '--art-transition-duration:', 'player.html should configure --art-transition-duration');
    assert.includes(playerHtml, '.art-control-progress', 'player.html should configure Artplayer progress motion');
  });

  test('F5.6: Progress bar hover uses transform: scaleY(...) instead of height reflow', () => {
    assert.doesNotMatch(
      playerHtml,
      /\.art-control-progress-inner[^}]*height\s*:\s*100%/s,
      'Progress bar hover should use compositor transform: scaleY(...) instead of height: 100%'
    );
  });
```

### 1.2 Inspection of `player.html`
In `player.html` (lines 7–172), there are currently no Artplayer CSS rules or overrides in the `<style>` block.
Line 172 closes the `<style>` element:
```html
171:     }
172:   </style>
173:   <script src="./node_modules/hls.js/dist/hls.min.js"></script>
174:   <script src="./node_modules/artplayer/dist/artplayer.js"></script>
```

### 1.3 Inspection of Artplayer Default Internal Stylesheet (`node_modules/artplayer/dist/artplayer.js`)
Extraction of the default CSS injected dynamically by Artplayer into `<head>` (`artplayer-style`) identified key selectors, animations, and reflow bottlenecks:

1. **Root variables**:
   Artplayer injects:
   ```css
   .art-video-player {
     --art-theme: #f00;
     --art-font-color: #fff;
     --art-background-color: #000;
     --art-text-shadow-color: rgba(0, 0, 0, .5);
     --art-transition-duration: .2s;
     ...
   }
   ```
2. **Bottom Overlay & Controls Transition**:
   ```css
   .art-video-player .art-bottom {
     position: absolute; inset: 0; z-index: 60; width: 100%; height: 100%;
     display: flex; flex-direction: column; justify-content: flex-end; opacity: 0;
     overflow: hidden; pointer-events: none; padding: 0 var(--art-padding);
     transition: all var(--art-transition-duration) ease;
   }
   .art-video-player .art-bottom .art-controls,
   .art-video-player .art-bottom .art-progress {
     transform: translateY(var(--art-bottom-offset));
     transition: transform var(--art-transition-duration) ease;
   }
   .art-video-player.art-control-show .art-bottom,
   .art-video-player.art-hover .art-bottom { opacity: 1; }
   .art-video-player.art-control-show .art-bottom .art-controls,
   .art-video-player.art-hover .art-bottom .art-controls,
   .art-video-player.art-control-show .art-bottom .art-progress,
   .art-video-player.art-hover .art-bottom .art-progress { transform: translateY(0); }
   ```
3. **Progress Bar Layout Reflow Trigger**:
   ```css
   .art-bottom .art-progress .art-control-progress .art-control-progress-inner {
     display: flex; align-items: center; position: relative; height: 50%; width: 100%;
     transition: height var(--art-transition-duration) ease;
     background-color: var(--art-progress-color);
   }
   .art-bottom .art-progress:hover .art-control-progress .art-control-progress-inner {
     height: 100%;
   }
   ```
   Animating `height: 50% -> 100%` on `:hover` forces synchronous recalculation of layout geometry on the main thread during video scrub gestures.
4. **Volume Slider Panel**:
   ```css
   .art-control-volume .art-volume-panel {
     display: flex; justify-content: center; align-items: center; position: absolute;
     left: 0; right: 0; opacity: 0; transform: translateY(10px); pointer-events: none;
     bottom: var(--art-control-height); width: var(--art-control-height); height: var(--art-volume-height);
     transition: all var(--art-transition-duration) ease;
   }
   .art-control-volume:hover .art-volume-panel {
     opacity: 1; transform: translateY(0); pointer-events: auto;
   }
   ```
5. **Settings Menu & Quality Selector**:
   ```css
   .art-video-player .art-settings {
     display: none; flex-direction: column; position: absolute; z-index: 90;
     transition: all var(--art-transition-duration) ease;
     background-color: var(--art-widget-background);
   }
   .art-video-player.art-setting-show .art-settings { display: flex; }
   .art-control-selector .art-selector-list {
     opacity: 0; transform: translateY(10px); pointer-events: none;
     transition: all var(--art-transition-duration) ease;
   }
   .art-control-selector:hover .art-selector-list {
     opacity: 1; transform: translateY(0); pointer-events: auto;
   }
   ```
6. **Toast Notice**:
   ```css
   .art-video-player .art-notice { display: none; }
   .art-video-player.art-notice-show .art-notice { display: flex; }
   ```

---

## 2. Logic Chain

1. **Global Override**:
   Artplayer sets `--art-transition-duration: .2s` on `.art-video-player`. By overriding `--art-transition-duration: var(--md-sys-motion-duration-medium2, 300ms)` on `:root, .art-video-player`, Artplayer components automatically synchronize to the MD3 300ms medium duration standard, satisfying `F5.5`.
2. **Bottom Overlay & Control Bar Transitions**:
   - Artplayer uses `transition: all` on `.art-bottom`, triggering repaint whenever any property fluctuates.
   - Replacing `transition: all` with targeted compositor properties (`transform`, `opacity`) and attaching `will-change: transform, opacity` isolates the control layer to GPU compositing planes.
   - Using asymmetric curves:
     - Enter (shown via `.art-control-show` / `.art-hover`): 400ms (`--md-sys-motion-duration-medium4`) with `--md-sys-motion-easing-emphasized-decelerate`.
     - Exit (auto-hide default): 200ms (`--md-sys-motion-duration-short4`) with `--md-sys-motion-easing-emphasized-accelerate`.
3. **Progress Bar Reflow Elimination (60fps Scrubbing)**:
   - Synchronous layout changes during hover/scrub occur because `.art-control-progress-inner` expands `height: 50% -> 100%`.
   - By locking `height: 50% !important` and animating `transform: scaleY(1.8)` with `transform-origin: bottom`, the visual thickness expands smoothly on the GPU without triggering document reflow.
   - To keep the scrub indicator dot (`.art-progress-indicator`) from stretching vertically when inner expands, counter-scaling `transform: scale(1, 0.556) !important` ensures the scrub handle stays a circular dot.
   - Avoiding `height: 100%` ensures full compliance with test `F5.6`.
4. **Volume Slider Panel MD3 Theming**:
   - Replaces `translateY(10px)` with MD3 standard `translateY(8px -> 0)`.
   - Replaces generic `ease` with asymmetric 250ms decel enter / 200ms accel exit.
   - Applies MD3 surface container colors (`--md-sys-color-surface-container`, `#211f26`), 12px corner radius, outline variant border, and elevation 2 shadow (`0 4px 16px rgba(0,0,0,0.4)`).
5. **Settings Menu & Quality Selector**:
   - `.art-settings` switches `display: none -> flex` via `.art-setting-show`. An `@keyframes art-settings-enter` animation (fade + scale(0.96 -> 1) + translateY(8px -> 0) over 250ms) creates a smooth MD3 entry that triggers reliably on display toggle.
   - `.art-selector-list` uses 250ms decel enter / 200ms accel exit with MD3 surface tokens.
6. **Toast HUD (`.art-notice`)**:
   - Uses `@keyframes art-notice-enter` animating `translateY(-8px -> 0)` with opacity fade over 250ms with emphasized-decelerate curve, elevation shadow, and backdrop blur.

---

## 3. Caveats

- **Specificity against Artplayer dynamically injected styles**:
  `artplayer.js` appends `<style id="artplayer-style">` to `<head>` when initialized. To ensure `player.html` styles take precedence, key rules utilize `!important` or composite selectors matching Artplayer's deep selectors (e.g. `.art-bottom .art-progress .art-control-progress .art-control-progress-inner`).
- **Dependencies on M2-1 and M2-2**:
  The CSS custom properties `--md-sys-motion-*` are defined in `:root` by Worker implementing M2-1's proposal. All rules include fallback values (e.g. `var(--md-sys-motion-duration-short4, 200ms)`) ensuring full styling integrity even before M2-1 tokens are parsed.

---

## 4. Conclusion & Proposed Implementation Chunks

The Worker should insert the following CSS block into `player.html` immediately before the closing `</style>` tag (line 172).

### Target File: `player.html`
**Location**: Immediately preceding `</style>` (line 172).

```css
    /* ==========================================================================
       Artplayer Material Design 3 Overrides & Compositor Optimization
       ========================================================================== */

    /* Global Artplayer Token Overrides */
    :root,
    .art-video-player {
      --art-transition-duration: var(--md-sys-motion-duration-medium2, 300ms);
      --art-theme: var(--md-sys-color-primary, #ff5c93);
      --art-border-radius: 12px;
    }

    /* 1. Control bar & Bottom overlay */
    /* Auto-hide exit state (default): 200ms emphasized-accelerate */
    .art-video-player .art-bottom {
      transition: opacity var(--md-sys-motion-duration-short4, 200ms) var(--md-sys-motion-easing-emphasized-accelerate, cubic-bezier(0.3, 0, 0.8, 0.15)),
                  transform var(--md-sys-motion-duration-short4, 200ms) var(--md-sys-motion-easing-emphasized-accelerate, cubic-bezier(0.3, 0, 0.8, 0.15)) !important;
      will-change: transform, opacity;
    }

    .art-video-player .art-bottom .art-controls,
    .art-video-player .art-bottom .art-progress {
      transition: transform var(--md-sys-motion-duration-short4, 200ms) var(--md-sys-motion-easing-emphasized-accelerate, cubic-bezier(0.3, 0, 0.8, 0.15)),
                  opacity var(--md-sys-motion-duration-short4, 200ms) var(--md-sys-motion-easing-emphasized-accelerate, cubic-bezier(0.3, 0, 0.8, 0.15)) !important;
      will-change: transform, opacity;
    }

    /* Enter transition (shown on hover or controls active): 400ms emphasized-decelerate */
    .art-video-player.art-control-show .art-bottom,
    .art-video-player.art-hover .art-bottom {
      transition: opacity var(--md-sys-motion-duration-medium4, 400ms) var(--md-sys-motion-easing-emphasized-decelerate, cubic-bezier(0.05, 0.7, 0.1, 1)),
                  transform var(--md-sys-motion-duration-medium4, 400ms) var(--md-sys-motion-easing-emphasized-decelerate, cubic-bezier(0.05, 0.7, 0.1, 1)) !important;
    }

    .art-video-player.art-control-show .art-bottom .art-controls,
    .art-video-player.art-hover .art-bottom .art-controls,
    .art-video-player.art-control-show .art-bottom .art-progress,
    .art-video-player.art-hover .art-bottom .art-progress {
      transition: transform var(--md-sys-motion-duration-medium4, 400ms) var(--md-sys-motion-easing-emphasized-decelerate, cubic-bezier(0.05, 0.7, 0.1, 1)),
                  opacity var(--md-sys-motion-duration-medium4, 400ms) var(--md-sys-motion-easing-emphasized-decelerate, cubic-bezier(0.05, 0.7, 0.1, 1)) !important;
    }

    /* 2. Progress Bar Scrub Reflow Elimination */
    /* Eliminates synchronous layout recalculations by replacing height reflow with transform: scaleY */
    .art-bottom .art-progress .art-control-progress .art-control-progress-inner {
      height: 50% !important;
      transform-origin: bottom;
      transform: scaleY(1);
      transition: transform var(--md-sys-motion-duration-short4, 200ms) var(--md-sys-motion-easing-emphasized-decelerate, cubic-bezier(0.05, 0.7, 0.1, 1)) !important;
      will-change: transform;
    }

    .art-bottom .art-progress:hover .art-control-progress .art-control-progress-inner,
    .art-bottom:hover .art-progress .art-control-progress .art-control-progress-inner {
      height: 50% !important;
      transform: scaleY(1.8) !important;
    }

    /* Compensate indicator scale so scrub dot remains perfectly circular on GPU compositor */
    .art-bottom .art-progress:hover .art-control-progress .art-control-progress-inner .art-progress-indicator {
      transform: scale(1, 0.556) !important;
    }

    .art-bottom .art-progress:hover .art-control-progress .art-control-progress-inner .art-progress-indicator:hover {
      transform: scale(1.2, 0.667) !important;
    }

    /* Progress tip / thumbnail popovers MD3 motion */
    .art-bottom .art-progress .art-control-progress .art-control-progress-inner .art-progress-tip,
    .art-bottom .art-progress .art-control-thumbnails {
      border-radius: 8px;
      background-color: var(--md-sys-color-surface-container, #211f26);
      color: var(--md-sys-color-on-surface, #e6e0e9);
      border: 1px solid var(--md-sys-color-outline-variant, rgba(255, 255, 255, 0.12));
      box-shadow: 0 4px 12px rgba(0, 0, 0, 0.35);
      transition: transform var(--md-sys-motion-duration-short3, 150ms) var(--md-sys-motion-easing-emphasized-decelerate, cubic-bezier(0.05, 0.7, 0.1, 1)),
                  opacity var(--md-sys-motion-duration-short3, 150ms) var(--md-sys-motion-easing-emphasized-decelerate, cubic-bezier(0.05, 0.7, 0.1, 1)) !important;
    }

    /* 3. Volume Slider Panel */
    .art-control-volume .art-volume-panel {
      transform: translateY(8px);
      opacity: 0;
      pointer-events: none;
      transition: opacity var(--md-sys-motion-duration-short4, 200ms) var(--md-sys-motion-easing-emphasized-accelerate, cubic-bezier(0.3, 0, 0.8, 0.15)),
                  transform var(--md-sys-motion-duration-short4, 200ms) var(--md-sys-motion-easing-emphasized-accelerate, cubic-bezier(0.3, 0, 0.8, 0.15)) !important;
      will-change: transform, opacity;
    }

    .art-control-volume:hover .art-volume-panel,
    .art-control-volume:focus-within .art-volume-panel {
      opacity: 1;
      transform: translateY(0);
      pointer-events: auto;
      transition: opacity var(--md-sys-motion-duration-medium1, 250ms) var(--md-sys-motion-easing-emphasized-decelerate, cubic-bezier(0.05, 0.7, 0.1, 1)),
                  transform var(--md-sys-motion-duration-medium1, 250ms) var(--md-sys-motion-easing-emphasized-decelerate, cubic-bezier(0.05, 0.7, 0.1, 1)) !important;
    }

    .art-control-volume .art-volume-panel .art-volume-inner {
      background-color: var(--md-sys-color-surface-container, #211f26) !important;
      border: 1px solid var(--md-sys-color-outline-variant, rgba(255, 255, 255, 0.12));
      border-radius: 12px;
      box-shadow: 0 4px 16px rgba(0, 0, 0, 0.4), 0 1px 4px rgba(0, 0, 0, 0.24);
      backdrop-filter: blur(12px);
    }

    .art-control-volume .art-volume-panel .art-volume-inner .art-volume-slider .art-volume-handle .art-volume-loaded {
      background-color: var(--md-sys-color-primary, #ff5c93) !important;
    }

    .art-control-volume .art-volume-panel .art-volume-inner .art-volume-slider .art-volume-indicator {
      background-color: var(--md-sys-color-primary, #ff5c93) !important;
      box-shadow: 0 2px 6px rgba(0, 0, 0, 0.4);
    }

    /* 4. Settings Menu & Quality Selector */
    @keyframes art-settings-enter {
      0% {
        opacity: 0;
        transform: translateY(8px) scale(0.96);
      }
      100% {
        opacity: 1;
        transform: translateY(0) scale(1);
      }
    }

    .art-video-player .art-settings {
      border-radius: 12px !important;
      background-color: var(--md-sys-color-surface-container, #211f26) !important;
      border: 1px solid var(--md-sys-color-outline-variant, rgba(255, 255, 255, 0.12));
      box-shadow: 0 8px 24px rgba(0, 0, 0, 0.5), 0 2px 8px rgba(0, 0, 0, 0.3);
      backdrop-filter: blur(16px);
      color: var(--md-sys-color-on-surface, #e6e0e9);
    }

    .art-video-player.art-setting-show .art-settings {
      animation: art-settings-enter var(--md-sys-motion-duration-medium1, 250ms) var(--md-sys-motion-easing-emphasized-decelerate, cubic-bezier(0.05, 0.7, 0.1, 1)) forwards;
    }

    .art-video-player .art-settings .art-setting-panel .art-setting-item {
      transition: background-color var(--md-sys-motion-duration-short2, 100ms) var(--md-sys-motion-easing-standard, cubic-bezier(0.2, 0, 0, 1)),
                  color var(--md-sys-motion-duration-short2, 100ms) var(--md-sys-motion-easing-standard, cubic-bezier(0.2, 0, 0, 1));
    }

    .art-video-player .art-settings .art-setting-panel .art-setting-item:hover {
      background-color: rgba(255, 255, 255, 0.08) !important;
      color: var(--md-sys-color-primary, #ff5c93) !important;
    }

    .art-control-selector .art-selector-list {
      opacity: 0;
      transform: translateY(8px) scale(0.96);
      pointer-events: none;
      border-radius: 12px !important;
      background-color: var(--md-sys-color-surface-container, #211f26) !important;
      border: 1px solid var(--md-sys-color-outline-variant, rgba(255, 255, 255, 0.12));
      box-shadow: 0 8px 24px rgba(0, 0, 0, 0.5), 0 2px 8px rgba(0, 0, 0, 0.3);
      backdrop-filter: blur(16px);
      transition: opacity var(--md-sys-motion-duration-short4, 200ms) var(--md-sys-motion-easing-emphasized-accelerate, cubic-bezier(0.3, 0, 0.8, 0.15)),
                  transform var(--md-sys-motion-duration-short4, 200ms) var(--md-sys-motion-easing-emphasized-accelerate, cubic-bezier(0.3, 0, 0.8, 0.15)) !important;
      will-change: transform, opacity;
    }

    .art-control-selector:hover .art-selector-list,
    .art-control-selector:focus-within .art-selector-list {
      opacity: 1;
      transform: translateY(0) scale(1);
      pointer-events: auto;
      transition: opacity var(--md-sys-motion-duration-medium1, 250ms) var(--md-sys-motion-easing-emphasized-decelerate, cubic-bezier(0.05, 0.7, 0.1, 1)),
                  transform var(--md-sys-motion-duration-medium1, 250ms) var(--md-sys-motion-easing-emphasized-decelerate, cubic-bezier(0.05, 0.7, 0.1, 1)) !important;
    }

    .art-control-selector .art-selector-list .art-selector-item {
      color: var(--md-sys-color-on-surface, #e6e0e9);
      transition: background-color var(--md-sys-motion-duration-short2, 100ms) var(--md-sys-motion-easing-standard, cubic-bezier(0.2, 0, 0, 1)),
                  color var(--md-sys-motion-duration-short2, 100ms) var(--md-sys-motion-easing-standard, cubic-bezier(0.2, 0, 0, 1));
    }

    .art-control-selector .art-selector-list .art-selector-item:hover {
      background-color: rgba(255, 255, 255, 0.08) !important;
      color: #fff !important;
    }

    .art-control-selector .art-selector-list .art-selector-item.art-current {
      color: var(--md-sys-color-primary, #ff5c93) !important;
      font-weight: 600;
    }

    /* 5. Toast Notifications (HUD) */
    @keyframes art-notice-enter {
      0% {
        opacity: 0;
        transform: translateY(-8px);
      }
      100% {
        opacity: 1;
        transform: translateY(0);
      }
    }

    .art-video-player.art-notice-show .art-notice {
      display: flex;
    }

    .art-video-player.art-notice-show .art-notice .art-notice-inner {
      animation: art-notice-enter var(--md-sys-motion-duration-medium1, 250ms) var(--md-sys-motion-easing-emphasized-decelerate, cubic-bezier(0.05, 0.7, 0.1, 1)) forwards;
      background-color: var(--md-sys-color-surface-container-high, #2b2930) !important;
      color: var(--md-sys-color-on-surface, #e6e0e9) !important;
      border: 1px solid var(--md-sys-color-outline-variant, rgba(255, 255, 255, 0.12));
      border-radius: 8px !important;
      padding: 8px 16px !important;
      box-shadow: 0 4px 12px rgba(0, 0, 0, 0.35);
      backdrop-filter: blur(8px);
    }
```

---

## 5. Verification Method

### 5.1 Verification Commands
Run the automated test runner for Tier 1:
```bash
node tests/e2e/test-runner.mjs --tier=1
```
Or directly:
```bash
node tests/e2e/tier1-tokens.test.mjs
```

### 5.2 Verification Checks
1. `F5.5: Artplayer CSS overrides in player.html use MD3 transitions and curves` must change from FAILED to PASSED:
   - Validates presence of `--art-transition-duration:` in `player.html`.
   - Validates presence of `.art-control-progress` in `player.html`.
2. `F5.6: Progress bar hover uses transform: scaleY(...) instead of height reflow` must remain PASSED:
   - Validates that `player.html` does NOT contain `/\.art-control-progress-inner[^}]*height\s*:\s*100%/s`.
3. Zero layout reflow during video scrub:
   - Scrubbing the progress bar maintains constant height (`50%`) with GPU compositor scaleY expansion (`1.8`), avoiding layout thrashing.
4. Run full test suite across all tiers:
   ```bash
   node tests/e2e/test-runner.mjs
   ```

### 5.3 Invalidation Conditions
- Inclusion of `height: 100%` within `.art-control-progress-inner` or any of its hover pseudo-classes will trigger regex match in F5.6 and fail verification.
- Omission of `--art-transition-duration:` or `.art-control-progress` will cause F5.5 assertion failure.
