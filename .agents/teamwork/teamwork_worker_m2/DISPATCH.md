## 2026-10-30T06:42:47Z
You are teamwork_worker_m2, the implementation worker for Milestone 2: Desktop App & Player MD3 Motion Tokens & Overrides in NekoStream-CLI.

## Your Identity and Working Directory
- Working directory: c:\Users\heiznerd nguyen\Documents\NekoStream-CLI\.agents\teamwork\teamwork_worker_m2\
- Write only to your working directory for metadata (progress.md, handoff.md, etc.).
- File Write Ownership: You own `c:\Users\heiznerd nguyen\Documents\NekoStream-CLI\player.html` exclusively. Do NOT touch any files in `web/` or elsewhere.

## Reference Documents to Read First
You MUST read:
1. c:\Users\heiznerd nguyen\Documents\NekoStream-CLI\.agents\teamwork\ORIGINAL_REQUEST.md
2. c:\Users\heiznerd nguyen\Documents\NekoStream-CLI\PROJECT.md
3. c:\Users\heiznerd nguyen\Documents\NekoStream-CLI\TEST_READY.md
4. c:\Users\heiznerd nguyen\Documents\NekoStream-CLI\.agents\teamwork\teamwork_explorer_m2_1\handoff.md
5. c:\Users\heiznerd nguyen\Documents\NekoStream-CLI\.agents\teamwork\teamwork_explorer_m2_2\handoff.md
6. c:\Users\heiznerd nguyen\Documents\NekoStream-CLI\.agents\teamwork\teamwork_explorer_m2_3\handoff.md

## MANDATORY INTEGRITY WARNING
DO NOT CHEAT. All implementations must be genuine. DO NOT hardcode test results, create dummy/facade implementations, or circumvent the intended task. A teamwork_auditor will independently verify your work. Integrity violations WILL be detected and your work WILL be rejected.

## Detailed Tasks in `player.html`

### 1. Motion Tokens in `:root` (from M2-1 handoff §4 Chunk 1)
Replace lines 8–17 of `player.html` with:
- The complete set of 7 canonical MD3 easing curves (`--md-sys-motion-easing-emphasized`, `--md-sys-motion-easing-emphasized-decelerate`, `--md-sys-motion-easing-emphasized-accelerate`, `--md-sys-motion-easing-standard`, `--md-sys-motion-easing-standard-decelerate`, `--md-sys-motion-easing-standard-accelerate`, `--md-sys-motion-easing-linear`).
- The full 16-step MD3 duration scale (`--md-sys-motion-duration-short1` through `--md-sys-motion-duration-extra-long4`).
- Semantic backward-compatibility aliases (`--md-sys-motion-duration-short`, `--md-sys-motion-duration-medium`, `--md-sys-motion-duration-long`, `--md-sys-motion-duration-extra-long`).
- Hyphenated aliases matching `web/src/style.css` (`--md-sys-motion-duration-short-1` to `extra-long-4`).

### 2. Window Controls Reflow Elimination & Stagger (from M2-2 handoff §4)
Refactor `.window-controls`, `.window-dot`, and `.window-btn` (lines ~61–126):
- `.window-btn`: establish constant layout geometry (`width: 28px; height: 28px; margin-right: 7px;`), with initial state `opacity: 0; pointer-events: none; transform: translateX(12px) scale(0.82); will-change: transform, opacity;`.
- Remove `width` and `margin-right` completely from `transition` property on `.window-btn`. Transition only compositor properties (`opacity`, `transform`) using MD3 emphasized deceleration (`var(--md-sys-motion-easing-emphasized-decelerate)`), and background/color with MD3 standard easing.
- On `.window-controls:hover .window-btn` and `.window-controls:focus-within .window-btn`: set `opacity: 1; pointer-events: auto; transform: translateX(0) scale(1);`. NEVER set `width` or `margin-right` in hover rules (which causes layout reflow and violates test W2.3).
- Preserve the staggered transition delays for hover: `#window-minimize: 0.02s`, `#window-maximize: 0.05s`, `#window-close: 0.08s`.
- Update `.window-dot` transitions to use MD3 easing and duration.

### 3. Loading Overlay & Spinner Standardization (from M2-2 handoff §4)
In `player.html`:
- Standardize `#loading-overlay` exit transition to `opacity var(--md-sys-motion-duration-short4, 200ms) var(--md-sys-motion-easing-emphasized-accelerate, cubic-bezier(0.3, 0, 0.8, 0.15));`.
- Upgrade `.spinner` and `@keyframes spin` to organic MD3 indeterminate rotation easing curves.
- In JavaScript line ~222, synchronize the `setTimeout` from 500ms down to 200ms (`setTimeout(() => { overlay.style.display = 'none'; }, 200);`).

### 4. Artplayer MD3 CSS Overrides & Progress Bar Reflow Elimination (from M2-3 handoff §4)
Add before `</style>` (or preceding reduced motion):
- `--art-transition-duration: var(--md-sys-motion-duration-medium2, 300ms)`.
- `.art-bottom` & `.art-controls`: targeted `opacity` and `transform` transitions with MD3 curves (400ms emphasized decelerate on enter, 200ms emphasized accelerate on exit) with `will-change: transform, opacity`.
- `.art-control-progress-inner`: keep `height: 50% !important; transform-origin: bottom; transform: scaleY(1); transition: transform 200ms var(--md-sys-motion-easing-emphasized-decelerate);` and on hover `transform: scaleY(1.8) !important;` (DO NOT USE `height: 100%`). Counter-scale `.art-progress-indicator` (`scale(1, 0.556)`).
- Volume slider panel, Settings menu & Quality selector, Toast HUD (`.art-notice`) MD3 styling & transitions.

### 5. Universal Reduced Motion (from M2-1 handoff §4 Chunk 2)
Add comprehensive `@media (prefers-reduced-motion: reduce)` block before `</style>`:
- Reset `animation-duration: 0.01ms !important; transition-duration: 0.01ms !important; animation-iteration-count: 1 !important; scroll-behavior: auto !important;`.
- Set `.spinner { animation: none !important; opacity: 0.8 !important; }`.
- Set `.loading-text::after { animation: none !important; content: '...' !important; }`.
- Disable transforms and transitions on window controls and Artplayer components.

## Verification Requirements
You must run and verify:
1. `npm run build` (in root directory)
2. `npm --prefix web run build`
3. `node tests/e2e/tier1-tokens.test.mjs` (F5.1, F5.2, F5.3, F5.4, F5.5, F5.6, F7.5 must all PASS!)
4. `node tests/e2e/test-runner.mjs --tier=1`

Write a comprehensive `handoff.md` in your working directory with Observation, Logic Chain, Caveats, Conclusion, and Verification Results, and then send a message back to the orchestrator.
