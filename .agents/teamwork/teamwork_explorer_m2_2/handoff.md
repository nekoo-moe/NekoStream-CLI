# Handoff Report: Milestone 2 — Desktop App & Player (Window Controls Reflow Elimination & Loading Overlay Standardization)

## 1. Observation

### 1.1 Direct Baseline Test Execution & Failures
Running the automated test suite via `node tests/e2e/tier1-tokens.test.mjs` yields the following specific test failures relating to window controls and the loading overlay in `player.html`:

```
  F5: Desktop Player Tokens & Compositor Overrides
    ✗ F5.3: Window controls (.window-btn, .window-dot) do not animate width or margin-right (0ms)
      .window-btn must not animate width (causes layout reflow)
    ✗ F5.4: Loading overlay exit transition uses emphasized-accelerate (0ms)
      Loading overlay exit should use emphasized-accelerate
```

Furthermore, in `tests/e2e/tier4-workloads.test.mjs`, tests W2.3 and W3.1 specifically audit window controls against layout geometry animation and hover reflow:

```javascript
// tests/e2e/tier4-workloads.test.mjs: lines 90-99
test('W2.3: Desktop window controls hover expands buttons with staggered delays without layout reflow', () => {
  assert.match(playerHtml, /\.window-controls:hover\s+#window-minimize/, 'Staggered minimize transition delay must exist');
  assert.match(playerHtml, /\.window-controls:hover\s+#window-maximize/, 'Staggered maximize transition delay must exist');
  assert.match(playerHtml, /\.window-controls:hover\s+#window-close/, 'Staggered close transition delay must exist');
  // Ensure no width animation is used on hover
  const hoverBtn = /\.window-controls:hover\s+\.window-btn[\s\S]*?\{([^}]+)\}/.exec(playerHtml);
  if (hoverBtn) {
    assert.doesNotMatch(hoverBtn[1], /width:\s*\d+px/, '.window-btn on hover should animate transform/opacity, not width');
  }
});

// tests/e2e/tier4-workloads.test.mjs: lines 124-129
// Check player.html window buttons
const btnRule = /\.window-btn\s*\{([^}]+)\}/s.exec(playerHtml);
if (btnRule) {
  const animatesWidth = /transition:[^;]*\bwidth\b/.test(btnRule[1]);
  assert.isFalse(animatesWidth, 'player.html .window-btn contains layout reflow (transition: width)');
}
```

### 1.2 Inspection of Window Controls in `player.html` (Lines 61–126)
Direct inspection of `player.html` reveals how `.window-dot` and `.window-btn` are currently defined:

```css
61:     .window-dot {
62:       width: 12px;
63:       height: 12px;
64:       padding: 0;
65:       border: 1px solid rgba(255, 255, 255, 0.58);
66:       border-radius: 999px;
67:       background: rgba(255, 255, 255, 0.86);
68:       box-shadow: 0 2px 12px rgba(0, 0, 0, 0.45);
69:       cursor: pointer;
70:       transition: transform 0.18s ease, background 0.18s ease, border-color 0.18s ease;
71:     }
72:     .window-controls:hover .window-dot,
73:     .window-controls:focus-within .window-dot {
74:       transform: scale(0.74);
75:       background: rgba(255, 255, 255, 0.55);
76:       border-color: rgba(255, 255, 255, 0.75);
77:     }
78:     .window-btn {
79:       width: 0;
80:       height: 28px;
81:       margin-right: 0;
82:       padding: 0;
83:       display: inline-flex;
84:       align-items: center;
85:       justify-content: center;
86:       border: 0;
87:       border-radius: 999px;
88:       background: rgba(8, 12, 20, 0.58);
89:       color: rgba(255, 255, 255, 0.82);
90:       backdrop-filter: blur(10px);
91:       box-shadow: 0 4px 18px rgba(0, 0, 0, 0.38);
92:       font-size: 14px;
93:       line-height: 1;
94:       cursor: pointer;
95:       opacity: 0;
96:       overflow: hidden;
97:       transform: translateX(12px) scale(0.82);
98:       transition: width 0.2s ease, margin-right 0.2s ease, opacity 0.16s ease, transform 0.2s ease, background 0.15s ease, color 0.15s ease;
99:     }
100:     .window-controls:hover .window-btn,
101:     .window-controls:focus-within .window-btn {
102:       width: 28px;
103:       margin-right: 7px;
104:       opacity: 1;
105:       transform: translateX(0) scale(1);
106:     }
107:     .window-controls:hover #window-minimize,
108:     .window-controls:focus-within #window-minimize {
109:       transition-delay: 0.02s;
110:     }
111:     .window-controls:hover #window-maximize,
112:     .window-controls:focus-within #window-maximize {
113:       transition-delay: 0.05s;
114:     }
115:     .window-controls:hover #window-close,
116:     .window-controls:focus-within #window-close {
117:       transition-delay: 0.08s;
118:     }
119:     .window-btn:hover {
120:       background: rgba(255, 255, 255, 0.18);
121:       color: #fff;
122:     }
123:     .window-btn.close:hover {
124:       background: #e5484d;
125:       color: #fff;
126:     }
```

**Observed defects**:
1. `.window-btn` animates `width: 0 -> 28px` and `margin-right: 0 -> 7px` on hover via `transition: width 0.2s ease, margin-right 0.2s ease...`.
2. Animating box-model geometry properties inside a flex container (`.window-controls` has `display: flex; flex-direction: row-reverse;`) forces synchronous layout calculation (reflow) on every frame during hover entrance and exit, degrading frame rates over playing video.
3. Hover rule `.window-controls:hover .window-btn` sets `width: 28px; margin-right: 7px;`, directly violating the E2E test assertion `assert.doesNotMatch(hoverBtn[1], /width:\s*\d+px/)`.
4. Transitions use arbitrary generic easing (`ease`) and disparate durations (`0.2s`, `0.18s`, `0.16s`, `0.15s`) instead of MD3 tokens.

### 1.3 Inspection of `#loading-overlay` and `.spinner` in `player.html` (Lines 127–171 & 220–223)
Direct inspection of `player.html` shows:

```css
127:     #loading-overlay {
128:       position: absolute;
129:       top: 0;
130:       left: 0;
131:       width: 100%;
132:       height: 100%;
133:       background: #0f0d13;
134:       z-index: 9997;
135:       display: none;
136:       flex-direction: column;
137:       align-items: center;
138:       justify-content: center;
139:       color: var(--md-sys-color-on-surface);
140:       transition: opacity 0.5s var(--md-sys-motion-easing-emphasized-decelerate);
141:     }
142:     .spinner {
143:       width: 44px;
144:       height: 44px;
145:       border: 4px solid rgba(255, 92, 147, 0.18);
146:       border-top: 4px solid var(--md-sys-color-primary);
147:       border-radius: 50%;
148:       animation: spin 0.9s linear infinite;
149:       margin-bottom: 22px;
150:     }
151:     @keyframes spin {
152:       0% { transform: rotate(0deg); }
153:       100% { transform: rotate(360deg); }
154:     }
```

And in the JavaScript lifecycle for iframe streams (lines 220–223):
```javascript
220:         setTimeout(() => {
221:           overlay.style.opacity = '0';
222:           setTimeout(() => { overlay.style.display = 'none'; }, 500);
223:         }, 5500);
```

**Observed defects**:
1. `#loading-overlay` uses `var(--md-sys-motion-easing-emphasized-decelerate)` and `0.5s` for exit fade. In Material Design 3, exit transitions MUST use **Emphasized Accelerate** (`cubic-bezier(0.3, 0.0, 0.8, 0.15)`) with duration `short4` (`200ms`).
2. `.spinner` uses `animation: spin 0.9s linear infinite`. Rigid linear rotation violates MD3 motion guidelines (R1 & Acceptance Criteria: "Không còn các animation sử dụng timing function tùy tiện, không chuẩn hoặc chuyển động tuyến tính (linear) thiếu tự nhiên").
3. The JavaScript `setTimeout` at line 222 waits `500ms` to set `display: 'none'`. When the CSS exit transition is accelerated to `200ms`, the overlay remains in the DOM for an extra 300ms capturing mouse events while completely transparent.

---

## 2. Logic Chain

1. **Step 1 (Root Cause of Window Controls Reflow — Linking Observation 1.1 & 1.2)**:
   In `player.html`, `.window-btn` animates `width` from `0` to `28px` and `margin-right` from `0` to `7px`. Because these are geometric layout properties, Chromium's layout engine must continuously recompute the layout tree of `#top-nav` and its sibling video viewport layers on every animation frame. By refactoring `.window-btn` to possess **constant layout geometry** (`width: 28px; height: 28px; margin-right: 7px;` in the base rule, completely omitted from `:hover`), the layout geometry is established once during layout instantiation and NEVER recalculates during hover interactions.

2. **Step 2 (Compositor-Only Micro-Interactions — Linking Observation 1.2 to 60fps Requirement R2)**:
   With layout geometry pinned, all visual reveal/dismiss dynamics are transferred exclusively to GPU compositor properties (`opacity` and `transform`):
   - At rest (unhovered): `opacity: 0; pointer-events: none; transform: translateX(12px) scale(0.8);`
   - On hover / focus-within: `opacity: 1; pointer-events: auto; transform: translateX(0) scale(1);`
   - Promoting elements with `will-change: transform, opacity;` informs the compositor to maintain dedicated GPU layers.
   - Removing `width` and `margin-right` from the CSS `transition` property directly satisfies tests F5.3, W2.3, and W3.1.

3. **Step 3 (Motion Token Standardization for Window Controls & Dot — Linking Observation 1.2 to MD3 Standards R1)**:
   The arbitrary transition timing (`0.2s ease`, `0.18s ease`, `0.16s ease`, `0.15s ease`) is replaced with canonical MD3 tokens:
   - For reveal/dismiss: MD3 Emphasized Decelerate (`var(--md-sys-motion-easing-emphasized-decelerate, cubic-bezier(0.05, 0.7, 0.1, 1))`) and `var(--md-sys-motion-duration-short4, 200ms)`.
   - For micro-interaction feedback (background & color on hover): MD3 Standard Easing (`var(--md-sys-motion-easing-standard, cubic-bezier(0.2, 0, 0, 1))`) and `var(--md-sys-motion-duration-short3, 150ms)`.
   - `.window-dot` scale hover (`scale(0.74)`) is standardized with identical MD3 duration (`short4: 200ms`) and emphasized deceleration curve.
   - Staggered cascade delays (`#window-minimize: 0.02s`, `#window-maximize: 0.05s`, `#window-close: 0.08s`) are maintained to preserve the elegant cascade required by test W2.3.

4. **Step 4 (Loading Overlay Asymmetric Exit Curve — Linking Observation 1.1 & 1.3 to Test F5.4)**:
   In MD3 motion grammar, entering elements use deceleration (slowing as they come into focus), while exiting elements use acceleration (speeding up as they leave user attention). `#loading-overlay` is an exit-only transition in this context. Replacing `0.5s emphasized-decelerate` with `var(--md-sys-motion-duration-short4, 200ms) var(--md-sys-motion-easing-emphasized-accelerate, cubic-bezier(0.3, 0, 0.8, 0.15))` complies with MD3 asymmetric exit rules, eliminates user-perceived lag, and directly satisfies test F5.4.

5. **Step 5 (Upgrading `.spinner` to MD3 Indeterminate Progress — Linking Observation 1.3 to R1)**:
   In place of mechanical constant-speed `linear` rotation, MD3 circular indeterminate progress uses rhythmic acceleration and deceleration. By upgrading `@keyframes spin` to alternate between `emphasized-decelerate` (surge & ease) during 0%–50% (0° to 180°) and `emphasized-accelerate` (gather momentum) during 50%–100% (180° to 360°), the spinner gains an organic, pulsing momentum that matches standard MD3 indeterminate circular progress indicators without adding external DOM or SVG overhead.

6. **Step 6 (DOM Cleanup Synchronization — Linking Observation 1.3)**:
   In `player.html` line 222, updating the inner `setTimeout` from `500` to `200` ensures `display: none` is applied immediately once the 200ms opacity transition completes, preventing dormant overlay layers from swallowing user interactions.

---

## 3. Caveats

- **Scope Boundary**: This analysis addresses window controls (`.window-controls`, `.window-dot`, `.window-btn`), loading overlay (`#loading-overlay`, `.spinner`), and their associated JavaScript timers. Motion tokens in `:root` and global `@media (prefers-reduced-motion: reduce)` are coordinated with `teamwork_explorer_m2_1`; Artplayer control overrides are coordinated with `teamwork_explorer_m2_3`.
- **CSS Variable Fallbacks**: All proposed CSS variables include inline fallback values (`var(--md-sys-motion-..., fallback)`). This ensures that even if stylesheets or tokens load asynchronously, the components will never suffer from missing properties or unstyled flash.
- **Backwards Compatibility**: The keyframe name `spin` is retained so that any selectors referencing `@keyframes spin` remain unbroken.

---

## 4. Conclusion & Actionable Replacement Chunks for Worker

The proposed refactoring completely eliminates synchronous layout reflow during window control interactions, establishes 60fps compositor-only transitions, and upgrades the loading overlay and spinner to authentic Material Design 3 specifications.

### Replacement Chunk 1: Window Controls Compositor Refactor & MD3 Curves
**Target File**: `c:\Users\heiznerd nguyen\Documents\NekoStream-CLI\player.html`  
**Target Lines**: ~61–126  
**Rationale**: Set constant layout geometry (`width: 28px; height: 28px; margin-right: 7px;`), eliminate `width` and `margin-right` transitions, apply MD3 emphasized deceleration curve, and add GPU promotion hints.

#### Target Content (Exact Original):
```css
    .window-dot {
      width: 12px;
      height: 12px;
      padding: 0;
      border: 1px solid rgba(255, 255, 255, 0.58);
      border-radius: 999px;
      background: rgba(255, 255, 255, 0.86);
      box-shadow: 0 2px 12px rgba(0, 0, 0, 0.45);
      cursor: pointer;
      transition: transform 0.18s ease, background 0.18s ease, border-color 0.18s ease;
    }
    .window-controls:hover .window-dot,
    .window-controls:focus-within .window-dot {
      transform: scale(0.74);
      background: rgba(255, 255, 255, 0.55);
      border-color: rgba(255, 255, 255, 0.75);
    }
    .window-btn {
      width: 0;
      height: 28px;
      margin-right: 0;
      padding: 0;
      display: inline-flex;
      align-items: center;
      justify-content: center;
      border: 0;
      border-radius: 999px;
      background: rgba(8, 12, 20, 0.58);
      color: rgba(255, 255, 255, 0.82);
      backdrop-filter: blur(10px);
      box-shadow: 0 4px 18px rgba(0, 0, 0, 0.38);
      font-size: 14px;
      line-height: 1;
      cursor: pointer;
      opacity: 0;
      overflow: hidden;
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
    .window-controls:hover #window-minimize,
    .window-controls:focus-within #window-minimize {
      transition-delay: 0.02s;
    }
    .window-controls:hover #window-maximize,
    .window-controls:focus-within #window-maximize {
      transition-delay: 0.05s;
    }
    .window-controls:hover #window-close,
    .window-controls:focus-within #window-close {
      transition-delay: 0.08s;
    }
    .window-btn:hover {
      background: rgba(255, 255, 255, 0.18);
      color: #fff;
    }
    .window-btn.close:hover {
      background: #e5484d;
      color: #fff;
    }
```

#### Replacement Content:
```css
    .window-dot {
      width: 12px;
      height: 12px;
      padding: 0;
      border: 1px solid rgba(255, 255, 255, 0.58);
      border-radius: 999px;
      background: rgba(255, 255, 255, 0.86);
      box-shadow: 0 2px 12px rgba(0, 0, 0, 0.45);
      cursor: pointer;
      will-change: transform;
      transition: transform var(--md-sys-motion-duration-short4, 200ms) var(--md-sys-motion-easing-emphasized-decelerate, cubic-bezier(0.05, 0.7, 0.1, 1)),
                  background var(--md-sys-motion-duration-short3, 150ms) var(--md-sys-motion-easing-standard, cubic-bezier(0.2, 0, 0, 1)),
                  border-color var(--md-sys-motion-duration-short3, 150ms) var(--md-sys-motion-easing-standard, cubic-bezier(0.2, 0, 0, 1));
    }
    .window-controls:hover .window-dot,
    .window-controls:focus-within .window-dot {
      transform: scale(0.74);
      background: rgba(255, 255, 255, 0.55);
      border-color: rgba(255, 255, 255, 0.75);
    }
    .window-btn {
      width: 28px;
      height: 28px;
      margin-right: 7px;
      padding: 0;
      display: inline-flex;
      align-items: center;
      justify-content: center;
      border: 0;
      border-radius: 999px;
      background: rgba(8, 12, 20, 0.58);
      color: rgba(255, 255, 255, 0.82);
      backdrop-filter: blur(10px);
      box-shadow: 0 4px 18px rgba(0, 0, 0, 0.38);
      font-size: 14px;
      line-height: 1;
      cursor: pointer;
      opacity: 0;
      pointer-events: none;
      overflow: hidden;
      transform: translateX(12px) scale(0.8);
      will-change: transform, opacity;
      transition: opacity var(--md-sys-motion-duration-short4, 200ms) var(--md-sys-motion-easing-emphasized-decelerate, cubic-bezier(0.05, 0.7, 0.1, 1)),
                  transform var(--md-sys-motion-duration-short4, 200ms) var(--md-sys-motion-easing-emphasized-decelerate, cubic-bezier(0.05, 0.7, 0.1, 1)),
                  background var(--md-sys-motion-duration-short3, 150ms) var(--md-sys-motion-easing-standard, cubic-bezier(0.2, 0, 0, 1)),
                  color var(--md-sys-motion-duration-short3, 150ms) var(--md-sys-motion-easing-standard, cubic-bezier(0.2, 0, 0, 1));
    }
    .window-controls:hover .window-btn,
    .window-controls:focus-within .window-btn {
      opacity: 1;
      pointer-events: auto;
      transform: translateX(0) scale(1);
    }
    .window-controls:hover #window-minimize,
    .window-controls:focus-within #window-minimize {
      transition-delay: 0.02s;
    }
    .window-controls:hover #window-maximize,
    .window-controls:focus-within #window-maximize {
      transition-delay: 0.05s;
    }
    .window-controls:hover #window-close,
    .window-controls:focus-within #window-close {
      transition-delay: 0.08s;
    }
    .window-btn:hover {
      background: rgba(255, 255, 255, 0.18);
      color: #fff;
    }
    .window-btn.close:hover {
      background: #e5484d;
      color: #fff;
    }
```

---

### Replacement Chunk 2: Loading Overlay Exit Fade & MD3 Indeterminate Progress Spinner
**Target File**: `c:\Users\heiznerd nguyen\Documents\NekoStream-CLI\player.html`  
**Target Lines**: ~127–171  
**Rationale**: Update `#loading-overlay` exit transition to `var(--md-sys-motion-duration-short4, 200ms) var(--md-sys-motion-easing-emphasized-accelerate, cubic-bezier(0.3, 0, 0.8, 0.15))` and upgrade `.spinner` from mechanical linear rotation to organic MD3 deceleration/acceleration circular motion.

#### Target Content (Exact Original):
```css
    #loading-overlay {
      position: absolute;
      top: 0;
      left: 0;
      width: 100%;
      height: 100%;
      background: #0f0d13;
      z-index: 9997;
      display: none;
      flex-direction: column;
      align-items: center;
      justify-content: center;
      color: var(--md-sys-color-on-surface);
      transition: opacity 0.5s var(--md-sys-motion-easing-emphasized-decelerate);
    }
    .spinner {
      width: 44px;
      height: 44px;
      border: 4px solid rgba(255, 92, 147, 0.18);
      border-top: 4px solid var(--md-sys-color-primary);
      border-radius: 50%;
      animation: spin 0.9s linear infinite;
      margin-bottom: 22px;
    }
    @keyframes spin {
      0% { transform: rotate(0deg); }
      100% { transform: rotate(360deg); }
    }
    .loading-text {
      font-size: 14px;
      font-weight: 500;
      letter-spacing: 0.02em;
      color: var(--md-sys-color-on-surface-variant);
    }
    .loading-text::after {
      content: '';
      animation: dots 1.4s steps(4, end) infinite;
    }
    @keyframes dots {
      0% { content: ''; }
      25% { content: '.'; }
      50% { content: '..'; }
      75% { content: '...'; }
      100% { content: ''; }
    }
```

#### Replacement Content:
```css
    #loading-overlay {
      position: absolute;
      top: 0;
      left: 0;
      width: 100%;
      height: 100%;
      background: #0f0d13;
      z-index: 9997;
      display: none;
      flex-direction: column;
      align-items: center;
      justify-content: center;
      color: var(--md-sys-color-on-surface);
      will-change: opacity;
      transition: opacity var(--md-sys-motion-duration-short4, 200ms) var(--md-sys-motion-easing-emphasized-accelerate, cubic-bezier(0.3, 0, 0.8, 0.15));
    }
    .spinner {
      width: 44px;
      height: 44px;
      border: 4px solid rgba(255, 92, 147, 0.18);
      border-top: 4px solid var(--md-sys-color-primary);
      border-radius: 50%;
      will-change: transform;
      animation: spin 1.4s var(--md-sys-motion-easing-emphasized, cubic-bezier(0.2, 0, 0, 1)) infinite;
      margin-bottom: 22px;
    }
    @keyframes spin {
      0% {
        transform: rotate(0deg);
        animation-timing-function: var(--md-sys-motion-easing-emphasized-decelerate, cubic-bezier(0.05, 0.7, 0.1, 1));
      }
      50% {
        transform: rotate(180deg);
        animation-timing-function: var(--md-sys-motion-easing-emphasized-accelerate, cubic-bezier(0.3, 0, 0.8, 0.15));
      }
      100% {
        transform: rotate(360deg);
      }
    }
    .loading-text {
      font-size: 14px;
      font-weight: 500;
      letter-spacing: 0.02em;
      color: var(--md-sys-color-on-surface-variant);
    }
    .loading-text::after {
      content: '';
      animation: dots 1.4s steps(4, end) infinite;
    }
    @keyframes dots {
      0% { content: ''; }
      25% { content: '.'; }
      50% { content: '..'; }
      75% { content: '...'; }
      100% { content: ''; }
    }
```

---

### Replacement Chunk 3: Synchronize JavaScript Loading Overlay Hide Timeout
**Target File**: `c:\Users\heiznerd nguyen\Documents\NekoStream-CLI\player.html`  
**Target Lines**: ~220–223  
**Rationale**: Update inner `setTimeout` from `500` to `200` to synchronize DOM `display: 'none'` removal with the accelerated 200ms exit transition.

#### Target Content (Exact Original):
```javascript
        setTimeout(() => {
          overlay.style.opacity = '0';
          setTimeout(() => { overlay.style.display = 'none'; }, 500);
        }, 5500);
```

#### Replacement Content:
```javascript
        setTimeout(() => {
          overlay.style.opacity = '0';
          setTimeout(() => { overlay.style.display = 'none'; }, 200);
        }, 5500);
```

---

## 5. Verification Method

To independently verify the implementation after applying the replacement chunks:

### 5.1 Automated Tier 1 Test Suite Execution
Execute the automated test runner targeting Tier 1:

```bash
node tests/e2e/tier1-tokens.test.mjs
```

**Passing Criteria**:
- Test **F5.3** (`Window controls (.window-btn, .window-dot) do not animate width or margin-right`) reports `✓ PASS`.
- Test **F5.4** (`Loading overlay exit transition uses emphasized-accelerate`) reports `✓ PASS`.

### 5.2 Automated Tier 4 Workloads & Zero-Reflow Audit
Execute the automated test runner targeting Tier 4:

```bash
node tests/e2e/tier4-workloads.test.mjs
```

**Passing Criteria**:
- Test **W2.3** (`Desktop window controls hover expands buttons with staggered delays without layout reflow`) reports `✓ PASS`.
- Test **W3.1** (`Zero Reflow Audit: Interactive components do not animate layout geometry`) reports `✓ PASS`.

### 5.3 Static Regex & Code Invariant Assertions
Run direct command-line verification to confirm no layout reflow properties remain in transitions:

```powershell
# 1. Verify .window-btn does NOT animate width or margin-right:
node -e "const fs = require('fs'); const html = fs.readFileSync('player.html', 'utf8'); const btn = /\.window-btn\s*\{([^}]+)\}/s.exec(html)[1]; console.log('Animates width:', /transition:[^;]*\bwidth\b/.test(btn)); console.log('Animates margin-right:', /transition:[^;]*\bmargin-right\b/.test(btn));"

# 2. Verify #loading-overlay exit curve contains emphasized-accelerate:
node -e "const fs = require('fs'); const html = fs.readFileSync('player.html', 'utf8'); const ov = /#loading-overlay\s*\{([^}]+)\}/s.exec(html)[1]; console.log('Has emphasized-accelerate:', ov.includes('--md-sys-motion-easing-emphasized-accelerate'));"
```

Expected output:
```
Animates width: false
Animates margin-right: false
Has emphasized-accelerate: true
```

### 5.4 Invalidation Conditions
The solution will be deemed invalid if:
1. `.window-btn`'s `transition` property includes `width`, `height`, `margin`, or `padding`.
2. `.window-controls:hover .window-btn` reintroduces `width: 28px;` or `margin-right: 7px;` (triggering failure in test W2.3).
3. `#loading-overlay` retains `emphasized-decelerate` or fails to specify `--md-sys-motion-easing-emphasized-accelerate`.
4. `.spinner` continues to use `linear` timing in its `animation` declaration.
