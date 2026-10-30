# Desktop Player Animation & Motion Survey Report

## 1. Observation

### 1.1 Architecture & Entry Points
Direct inspection of the repository revealed the two desktop video delivery surfaces:
1. **Standalone Desktop Video Player** (`player.html`, `player.ts`, `player-main.js`):
   - Created in `player-main.js` (lines 282–297) as a frameless Electron window (`frame: false`, `backgroundColor: '#000000'`, 1280x720).
   - In `player.html` (lines 213–427), playback branches into two execution paths based on `streamInfo.type`:
     - **Mode A (WebView / Iframe)**: Injects `<webview>` with partition `persist:player-session`. Injects `isolate.css` (lines 345–347) and `isolate.js` to strip provider host headers, ads, and sidebars.
     - **Mode B (Native HLS / MP4 with Artplayer)**: Initializes `new Artplayer(...)` (lines 362–425) using bundled `./node_modules/artplayer/dist/artplayer.js` with `Hls.js`.
2. **Desktop App Web Interface** (`desktop-main.js`, `web/src/components/VideoPlayerModal.vue`):
   - `desktop-main.js` (lines 155–174) creates the main desktop window (`frame: true`, `backgroundColor: '#0f0b13'`) wrapping the local web server (`127.0.0.1:<port>`).
   - The web interface embeds `VideoPlayerModal.vue` (lines 165–205) using `Artplayer` and custom Vue overlay transitions.

---

### 1.2 Inventory of Existing CSS Transitions, Animations, & Timing Functions

#### File: `player.html`
- **Tokens defined in `:root`** (lines 8–17):
  ```css
  :root {
    --md-sys-color-surface-container-lowest: #0f0d13;
    --md-sys-color-on-surface: #e6e0e9;
    --md-sys-color-on-surface-variant: #cac4d0;
    --md-sys-color-primary: #ff5c93;
    --md-sys-color-on-primary: #380018;
    --md-sys-color-outline-variant: #49454f;
    --md-sys-motion-easing-emphasized-decelerate: cubic-bezier(0.05, 0.7, 0.1, 1);
  }
  ```
  *Defect*: Only **one** MD3 motion easing variable is defined. Missing `--md-sys-motion-easing-emphasized`, `--md-sys-motion-easing-emphasized-accelerate`, `--md-sys-motion-easing-standard*`, and all duration tokens (`--md-sys-motion-duration-*`).
- **Frameless Window Controls Dot** (lines 61–77):
  ```css
  .window-dot {
    transition: transform 0.18s ease, background 0.18s ease, border-color 0.18s ease;
  }
  .window-controls:hover .window-dot,
  .window-controls:focus-within .window-dot {
    transform: scale(0.74);
    background: rgba(255, 255, 255, 0.55);
    border-color: rgba(255, 255, 255, 0.75);
  }
  ```
  *Defect*: Uses non-standard timing `0.18s ease` instead of MD3 easing curves and duration tokens.
- **Frameless Window Action Buttons** (lines 78–126):
  ```css
  .window-btn {
    width: 0;
    height: 28px;
    margin-right: 0;
    opacity: 0;
    transform: translateX(12px) scale(0.82);
    transition: width 0.2s ease, margin-right 0.2s ease, opacity 0.16s ease, transform 0.2s ease, background 0.15s ease, color 0.15s ease;
  }
  .window-controls:hover .window-btn,
  .window-controls:focus-within .window-btn {
    width: 28px;
    margin-right: 7px;
    opacity: 1;
    transform: translateX(0) scale(1);
  }
  .window-controls:hover #window-minimize { transition-delay: 0.02s; }
  .window-controls:hover #window-maximize { transition-delay: 0.05s; }
  .window-controls:hover #window-close { transition-delay: 0.08s; }
  ```
  *Defect*: Animates `width` (`0 -> 28px`) and `margin-right` (`0 -> 7px`), triggering synchronous layout recalculation (**reflow anti-pattern**). Hardcoded `ease` with ad-hoc durations (0.2s, 0.16s, 0.15s).
- **Loading Overlay & Spinner** (lines 127–171):
  ```css
  #loading-overlay {
    transition: opacity 0.5s var(--md-sys-motion-easing-emphasized-decelerate);
  }
  .spinner {
    animation: spin 0.9s linear infinite;
  }
  @keyframes spin {
    0% { transform: rotate(0deg); }
    100% { transform: rotate(360deg); }
  }
  .loading-text::after {
    animation: dots 1.4s steps(4, end) infinite;
  }
  ```
  *Defect*: Exit fade uses `0.5s emphasized-decelerate` (enter curve used for exit). `.spinner` uses a raw linear circular border rotation rather than MD3 indeterminate circular progress motion.

---

#### File: `isolate.css`
Direct review of `isolate.css` (lines 1–116):
- Contains exclusively structural reset rules (`width: 100% !important; height: 100% !important;`) and suppression rules (`display: none !important; opacity: 0 !important; pointer-events: none !important;`).
- Contains **0** CSS `transition`, `animation`, or `@keyframes` declarations.

---

#### Third-Party Player Core: `Artplayer` (`node_modules/artplayer/dist/artplayer.js`)
Inspection of Artplayer's built-in CSS stylesheet string (`Wt`) revealed default styles:
- **Default Variables**:
  `--art-transition-duration: .2s;`
  `--art-border-radius: 3px;`
- **Bottom Overlay & Controls Bar**:
  ```css
  .art-video-player .art-bottom {
    opacity: 0;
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
  .art-video-player.art-hover .art-bottom .art-controls { transform: translateY(0); }
  ```
  *Defect*: Uses `transition: all` on container; uses generic `ease` (0.2s) instead of MD3 Emphasized / Decelerate / Accelerate curves.
- **Center Big Play/Pause Mask State**:
  ```css
  .art-video-player .art-mask .art-state {
    opacity: 0;
    transform: scale(2);
    transition: all var(--art-transition-duration) ease;
  }
  .art-video-player.art-mask-show .art-state {
    opacity: var(--art-state-opacity);
    transform: scale(1);
  }
  ```
  *Defect*: Uses `transition: all` with generic `ease`; icon swaps instantly without crossfade or shape morph.
- **Progress Bar & Scrub Indicator**:
  ```css
  .art-bottom .art-progress .art-control-progress .art-control-progress-inner {
    height: 50%;
    transition: height var(--art-transition-duration) ease;
  }
  .art-bottom .art-progress:hover .art-control-progress .art-control-progress-inner {
    height: 100%;
  }
  .art-bottom .art-progress .art-control-progress .art-control-progress-inner .art-progress-indicator {
    transform: scale(var(--art-indicator-scale));
    transition: transform var(--art-transition-duration) ease;
  }
  .art-bottom .art-progress .art-control-progress .art-control-progress-inner .art-progress-indicator:hover {
    transform: scale(1.2)!important;
  }
  ```
  *Defect*: Animating `height` from `50%` to `100%` triggers layout recalculation during playback (**reflow anti-pattern**). Indicator scaling lacks spring/MD3 emphasized curve.
- **Volume Slider Panel**:
  ```css
  .art-control-volume .art-volume-panel {
    opacity: 0;
    transform: translateY(10px);
    transition: all var(--art-transition-duration) ease;
  }
  .art-control-volume:hover .art-volume-panel {
    opacity: 1;
    transform: translateY(0);
  }
  ```
- **Settings Menu & Quality / Subtitle Dropdown**:
  ```css
  .art-video-player .art-settings {
    transition: all var(--art-transition-duration) ease;
  }
  .art-control-selector .art-selector-list {
    opacity: 0;
    transform: translateY(10px);
    transition: all var(--art-transition-duration) ease;
  }
  .art-control-selector:hover .art-selector-list {
    opacity: 1;
    transform: translateY(0);
  }
  ```
- **Toast Notifications (Notice)**:
  `.art-video-player.art-notice-show .art-notice { display: flex; }`
  *Defect*: Notification HUD toggles instantly with `display: flex/none` without any entrance or exit transition.

---

### 1.3 Performance Anti-Patterns Observed

| Anti-Pattern | Source Location | Property Animated | Impact on 60fps Playback | Compositor Fix |
|---|---|---|---|---|
| **Window controls width/margin animation** | `player.html:98` | `width: 0 -> 28px`, `margin-right: 0 -> 7px` | Triggers layout recalculation and paint on window header | Use fixed box container, clip-path, or `transform: translateX() scaleX()` |
| **Progress bar height transition** | `artplayer.js: Wt` | `height: 50% -> 100%` | Triggers DOM reflow across progress bar during playback scrubbing | Replace with `transform: scaleY(...)` with `transform-origin: bottom` |
| **`transition: all` over-subscription** | `artplayer.js: Wt` (`.art-bottom`, `.art-settings`, `.art-volume-panel`, `.art-selector-list`) | `all` | Browser tracks and recalculates layout properties on non-composited mutations | Explicitly scope to `transform, opacity` |
| **Progress tooltip position mutation** | `artplayer.js: mt` | `style.left = ... + 'px'` | Fires style re-calculation on every mouse move over scrub bar | Promote tooltip to compositor layer (`will-change: transform`) and drive via `transform: translateX(...)` |
| **Missing GPU compositor hints (`will-change`)** | `player.html`, `artplayer.js` | Overlay controls | Browser may repaint video layer alongside controls layer during fade-in/fade-out | Apply `will-change: transform, opacity` and `backface-visibility: hidden` to `.art-bottom` and `#top-nav` |

---

### 1.4 Accessibility (`prefers-reduced-motion`) Status

Direct global grep for `prefers-reduced-motion` across the codebase:
- Found in:
  - `web/src/components/HeroBillboard.vue:333`
  - `web/src/style.css:242`
  - `web/src/lib/reveal.ts:11`
- Found in `player.html`: **0 occurrences**.
- Found in `isolate.css`: **0 occurrences**.
- Found in Artplayer runtime: **0 occurrences**.
- **Assessment**: Desktop player completely ignores the user's OS reduced motion settings.

---

### 1.5 Build & Test Status
- `npm run build`: Completed with exit code 0 (`tsc` compiles cleanly).
- `npm test`: Completed with exit code 0 (all 7 check suites passed: `search-check`, `parser-check`, `domain-check`, `storage-check`, `scraping-check`, `player-check`, `web-server-check`).
- `npm run web:build`: Completed with exit code 0 (`vite build` finished in 8.53s).

---

## 2. Logic Chain

1. **Premise 1**: The user requirement R1 mandates applying consistent Material Design 3 motion tokens:
   - Emphasized: `cubic-bezier(0.2, 0, 0, 1)` (duration ~500ms)
   - Emphasized Decelerate: `cubic-bezier(0.05, 0.7, 0.1, 1)` (duration ~400ms)
   - Emphasized Accelerate: `cubic-bezier(0.3, 0, 0.8, 0.15)` (duration ~200ms)
   - Standard Curves: Standard (`cubic-bezier(0.2, 0, 0, 1)` 300ms), Standard Decelerate (`cubic-bezier(0, 0, 0.2, 1)` 250ms), Standard Accelerate (`cubic-bezier(0.4, 0, 1, 1)` 200ms).
2. **Premise 2**: In `player.html`, only `--md-sys-motion-easing-emphasized-decelerate` is declared, while `.window-dot`, `.window-btn`, and Artplayer all use generic `ease` with ad-hoc durations (150ms, 160ms, 180ms, 200ms).
3. **Inference 1**: Both `player.html` and the embedded Artplayer runtime fail R1 compliance and require a comprehensive injection of standard MD3 motion CSS variables and rule overrides.
4. **Premise 3**: Requirement R2 dictates 60fps playback without dropped frames by prioritizing compositor properties (`transform`, `opacity`) and avoiding reflows.
5. **Inference 2**: Animating `.window-btn` `width` and `margin-right`, as well as `.art-control-progress-inner` `height`, violates R2 by forcing layout recalculation during video playback. These must be replaced with `transform` and GPU-composited layers.
6. **Premise 4**: Requirement R3 requires full accessibility support via `@media (prefers-reduced-motion: reduce)`.
7. **Inference 3**: Because `player.html` has zero `prefers-reduced-motion` media queries, users with vestibular motion sensitivity experience full animations regardless of system preferences. A comprehensive reduced motion stylesheet must be added.

---

## 3. Caveats

1. **Artplayer Bundled Stylesheet**: Artplayer injects its stylesheet string (`Wt`) dynamically into `<head>` at runtime. Therefore, custom MD3 player styling must either override Artplayer's classes via CSS cascading specificity (e.g., `#player-container .art-video-player ...`) in `player.html` or declare global `--art-*` CSS variable overrides on `:root`.
2. **WebView Subframe Ad-Isolation Limits**: In `iframe` stream mode (`streamInfo.type === 'iframe'`), the player UI belongs to third-party web pages inside an Electron `<webview>`. While `isolate.css` cleans up intrusive elements, third-party video player controls (JWPlayer, video-js) cannot be completely re-themed without breaking player functionality. Styling focus should remain on `player.html` chrome, loading overlays, Artplayer, and modal overlays.
3. **Windows Frameless Window Drag Region**: The top bar `#top-nav` uses `-webkit-app-region: drag`, while `.window-controls` uses `-webkit-app-region: no-drag`. Any motion transitions on the window controls must avoid glitching Electron's non-draggable region hit-testing.

---

## 4. Conclusion & Recommended Action Plan

### Recommended Implementation Roadmap for Desktop Player:

1. **Inject Full MD3 Motion Tokens in `player.html` `:root`**:
   Define all standard MD3 easing and duration tokens:
   - `--md-sys-motion-easing-emphasized: cubic-bezier(0.2, 0, 0, 1);`
   - `--md-sys-motion-easing-emphasized-decelerate: cubic-bezier(0.05, 0.7, 0.1, 1);`
   - `--md-sys-motion-easing-emphasized-accelerate: cubic-bezier(0.3, 0, 0.8, 0.15);`
   - `--md-sys-motion-easing-standard: cubic-bezier(0.2, 0, 0, 1);`
   - `--md-sys-motion-easing-standard-decelerate: cubic-bezier(0, 0, 0.2, 1);`
   - `--md-sys-motion-easing-standard-accelerate: cubic-bezier(0.4, 0, 1, 1);`
   - `--md-sys-motion-duration-short1: 50ms;` through `--md-sys-motion-duration-long2: 500ms;`.
2. **Eliminate Window Controls Reflow**:
   Refactor `.window-btn` in `player.html`: maintain constant width/margins or animate `transform: scaleX(...)` with `opacity` to keep 100% of the transition on the compositor thread.
3. **Standardize Loading Overlay & Spinner**:
   - Update `#loading-overlay` exit transition to use `--md-sys-motion-easing-emphasized-accelerate` (200ms).
   - Upgrade `.spinner` to an MD3 circular progress indicator with accelerating/decelerating rotation and curved stroke timing.
4. **Override Artplayer Motion & Visuals with MD3 Tokens**:
   Inject CSS rules into `player.html`:
   - Override `--art-transition-duration`: `300ms`.
   - Override `.art-bottom` and `.art-controls`: transition `transform` and `opacity` using `--md-sys-motion-easing-emphasized-decelerate` (400ms for entrance) and `--md-sys-motion-easing-emphasized-accelerate` (200ms for auto-hide exit).
   - Override progress bar hover: replace `height` animation on `.art-control-progress-inner` with `transform: scaleY(1.8)`.
   - Override `.art-settings`, `.art-selector-list`, and `.art-volume-panel` with MD3 surface tokens (`--md-sys-color-surface-container-high`), elevation shadows, and `translateY(8px -> 0)` with `--md-sys-motion-easing-emphasized-decelerate`.
   - Add entrance/exit transition for `.art-notice` toasts (fade and `translateY(-8px -> 0)`).
5. **Add Comprehensive `@media (prefers-reduced-motion: reduce)`**:
   In `player.html`:
   - Disable `.spinner` infinite rotation (replace with static pulse or high-contrast status text).
   - Collapse `.window-btn` and `.window-dot` transitions to instant (`transition-duration: 0.01ms !important`).
   - Disable Artplayer control bar sliding transforms and tooltip popups.

---

## 5. Verification Method

To independently verify these findings:
1. **Inspect `player.html`**:
   `view_file` at `c:\Users\heiznerd nguyen\Documents\NekoStream-CLI\player.html:8-175`.
2. **Inspect Artplayer CSS**:
   Search for `Wt` in `c:\Users\heiznerd nguyen\Documents\NekoStream-CLI\node_modules\artplayer\dist\artplayer.js:7`.
3. **Execute Build & Suite Checks**:
   - `npm run build` -> Verify exit code 0.
   - `npm test` -> Verify all 7 checks pass.
   - `npm run web:build` -> Verify Vite bundle build passes.
4. **Invalidation Conditions**:
   - The conclusions would be invalidated if Artplayer or Electron already supported custom motion providers or spring physics out-of-the-box without CSS overrides. (Verified: neither does; both depend on CSS custom properties and transitions).
