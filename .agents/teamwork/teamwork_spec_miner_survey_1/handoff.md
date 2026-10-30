# Material Design 3 Motion Specification & Discovery Report

**Author**: `teamwork_spec_miner_survey_1` (MD3 Motion Spec Miner)  
**Date**: 2026-10-30  
**Target Systems**: NekoStream-CLI Web Application (`web/`) & Desktop Player (`player.html`, `isolate.css`)  
**Authoritative References**:
- Material Design 3 Specification (`references/typography-and-shape.md`, `material-3/SKILL.md`)
- `ORIGINAL_REQUEST.md` (Integrity mode: development, Requirements R1, R2, R3)

---

## 1. Features Discovered

| # | Category | Feature | Description | Inputs | Outputs | Error Behavior | Discovered Via |
|---|----------|---------|-------------|--------|---------|----------------|----------------|
| 1 | Easing Curves | MD3 Emphasized Easing Family | Expressive asymmetric acceleration & deceleration curves for primary surface and container transitions | Timing coordinates: `(0.2, 0, 0, 1)`, `(0.05, 0.7, 0.1, 1)`, `(0.3, 0, 0.8, 0.15)` | CSS `cubic-bezier()` functions | Falls back to browser `ease` if malformed | `references/typography-and-shape.md`:303-308 |
| 2 | Easing Curves | MD3 Standard Easing Family | Utilitarian acceleration & deceleration curves for micro-interactions and on-screen element shifts | Timing coordinates: `(0.2, 0, 0, 1)`, `(0, 0, 0.2, 1)`, `(0.4, 0, 1, 1)` | CSS `cubic-bezier()` functions | Falls back to browser `ease` if malformed | `references/typography-and-shape.md`:310-316 |
| 3 | Duration Scale | 16-Step MD3 Duration Scale | Hierarchical 4-tier duration tokens: Short (50-200ms), Medium (250-400ms), Long (450-600ms), Extra-long (700-1000ms) | Millisecond integers in 50ms increments | CSS time values (`50ms` - `1000ms`) | Missing tokens result in fallback to arbitrary CSS times | `references/typography-and-shape.md`:318-336 |
| 4 | Design Tokens | Unified CSS Motion Token Architecture | Centralized `--md-sys-motion-*` properties for easing and durations across Web and Desktop Player | CSS custom properties defined on `:root` | Usable in CSS `var(--md-sys-motion-*)` | Undefined variables evaluate to initial/empty | `style.css`:45-51, `player.html`:16 |
| 5 | Tailwind Integration | Tailwind Motion Theme Extensions | First-class Tailwind utilities for MD3 easing and duration classes | `theme.extend.transitionTimingFunction` & `transitionDuration` | Classes e.g. `ease-md-emphasized`, `duration-md-short-3` | Unconfigured classes fall back to Tailwind defaults | `web/tailwind.config.js` |
| 6 | Interaction Mapping | Button & Chip Micro-Interactions | Ripple, hover state layer, pressed scale feedback | Hover (100ms standard), Press (50ms standard), Scale bounce (150ms emphasized) | Immediate visual responsiveness | Sluggish perception if duration > 150ms | `style.css`:122-144, MD3 Component Spec |
| 7 | Interaction Mapping | Dialog / Modal Asymmetric Transitions | Entering with high velocity and settling smoothly; exiting swiftly without lingering | Enter: 400ms emphasized-decelerate; Exit: 200ms emphasized-accelerate | Smooth modal reveal and dismiss | Modal pops out instantly without leave transition | `DetailModal.vue`:84-89, `LoginModal.vue`:85-89 |
| 8 | Interaction Mapping | Drawer / Side Sheet Shared-Axis Motion | Horizontal translate transition for episode drawer and navigation sheets | Enter: 400ms emphasized-decelerate; Exit: 200ms emphasized-accelerate | Off-canvas slide in/out | Layout jump if geometry not isolated | `VideoPlayerModal.vue`:566-575 |
| 9 | Interaction Mapping | Popover & Dropdown Menu Transitions | Contextual expansion originating from trigger element | Enter: 250ms emphasized-decelerate; Exit: 150ms emphasized-accelerate | Scale (0.8 -> 1) with opacity fade | Disorienting if origin is screen center | `TopAppBar.vue`:187, `AnimeCard.vue`:331-340 |
| 10 | Interaction Mapping | View Transitions & Staggered Reveal | Route level view-enter and cascading card reveals | Enter: 400-450ms emphasized-decelerate; Stagger: 40ms/item capped at 12 items | Coordinated cascade without blocking UI thread | Frame drops if all items animate concurrently | `style.css`:218-226, `reveal.ts`:1-42 |
| 11 | Accessibility | Reduced Motion Graceful Degradation | User preference detection to disable vestibular triggers while preserving state awareness | `@media (prefers-reduced-motion: reduce)` & `window.matchMedia()` | Replaces physical motion with 150ms opacity crossfades | Flash of unstyled state if transitions abruptly killed | `ORIGINAL_REQUEST.md`:19-21, `style.css`:242-255 |
| 12 | Performance | Compositor-Only 60fps Optimization | Eliminating reflow/repaint triggers during animation; hardware-accelerating layer transforms | Restricting active animation properties to `transform` and `opacity` | Zero main-thread layout thrashing | Jank, dropped frames below 60fps if animating width/margin/box-shadow | `ORIGINAL_REQUEST.md`:16-18, `player.html`:98 |

---

## 2. Edge Cases & Codebase Defects Discovered

| # | Feature | Input / Context | Observed Behavior in Current Codebase | Specification Remedy |
|---|---------|-----------------|----------------------------------------|----------------------|
| 1 | Modal Dismiss | User closes `DetailModal`, `LoginModal`, or `GenrePickerModal` via ESC or close button | `v-if` toggles false immediately without `<Transition>` wrapper; modal abruptly vanishes in 0ms without exit transition | Wrap modals in Vue `<Transition name="md3-dialog">` using `md-sys-motion-easing-emphasized-accelerate` (200ms) |
| 2 | Window Controls | Desktop Player (`player.html`:98) hover on `.window-controls` | Animates `width: 0 -> 28px` and `margin-right: 0 -> 7px` on every hover frame, triggering full DOM reflow/recalculation | Fix container width; animate via `transform: scaleX(...)` or `translateX()` with `opacity` |
| 3 | Undefined CSS Class | `GenrePickerModal.vue`:70 uses class `animate-scale-in` | `animate-scale-in` is NOT defined in `style.css` or Tailwind; modal opens with zero scale animation | Define canonical `.animate-scale-in` or unify with `animate-scale-up` / Vue `<Transition>` |
| 4 | Card Preview Pop | `AnimeCard.vue`:333 hover preview popover | Uses non-MD3 custom curve `cubic-bezier(0.16, 1, 0.3, 1)` and symmetric 220ms duration for both enter and leave | Standardize to MD3: Enter with `medium-1` (250ms) `emphasized-decelerate`; Exit with `short-3` (150ms) `emphasized-accelerate` |
| 5 | Video Player Overlays | `VideoPlayerModal.vue`:554, 567 autoplay card & side sheet | Scoped styles hardcode raw cubic-bezier strings and `transition: all`, omitting reduced-motion query | Use CSS variables `--md-sys-motion-*`, restrict transitions to `transform, opacity`, and add reduced-motion rules |
| 6 | Menu Timing | `TopAppBar.vue`:187 user dropdown menu | Uses `animate-scale-up` (420ms dialog animation) rather than MD3 menu scale timing | Map dropdown menu to `medium-1` (250ms) or `short-4` (200ms) with `transform-origin: top right` |
| 7 | Reduced Motion in Player | `player.html` loading overlay and spinner | No `@media (prefers-reduced-motion: reduce)` block; `.spinner` continues spinning at 0.9s infinite loop | Add reduced motion block: stop spinner rotation or convert to gentle pulse; instant overlay fade |
| 8 | Hover Box Shadow | Anime cards (`AnimeCard.vue`:197) and buttons | `hover:shadow-elevation-3` transitions `box-shadow` directly, forcing GPU raster repaint on every frame | Use `::after` pseudo-element with pre-rendered shadow and animate `opacity` from 0 to 1 |

---

## 3. Comprehensive Material Design 3 Motion Specification

### 3.1 Exact Easing Curves

Material Design 3 divides motion easing into two primary families: **Emphasized** (expressive, used for major structural transitions) and **Standard** (utilitarian, used for micro-interactions and small controls).

#### Mathematical Definitions & Cubic-Bezier Coordinates

```css
/* ── MD3 Emphasized Family (Primary) ─────────────────────────────────── */
/* Emphasized: Begin and end on screen (container transform, shape morph) */
--md-sys-motion-easing-emphasized: cubic-bezier(0.2, 0.0, 0.0, 1.0);

/* Emphasized Decelerate: Entering elements (dialogs, bottom sheets, reveals) */
--md-sys-motion-easing-emphasized-decelerate: cubic-bezier(0.05, 0.7, 0.1, 1.0);

/* Emphasized Accelerate: Exiting elements (dismiss, minimize, close) */
--md-sys-motion-easing-emphasized-accelerate: cubic-bezier(0.3, 0.0, 0.8, 0.15);

/* ── MD3 Standard Family (Utility) ────────────────────────────────────── */
/* Standard: Small on-screen state changes (toggles, icons, chips) */
--md-sys-motion-easing-standard: cubic-bezier(0.2, 0.0, 0.0, 1.0);

/* Standard Decelerate: Small incoming utility elements (tooltips, badges) */
--md-sys-motion-easing-standard-decelerate: cubic-bezier(0.0, 0.0, 0.2, 1.0);

/* Standard Accelerate: Small outgoing utility elements (tooltip dismiss) */
--md-sys-motion-easing-standard-accelerate: cubic-bezier(0.4, 0.0, 1.0, 1.0);

/* ── Linear (Restricted) ─────────────────────────────────────────────── */
/* Linear: Continuous indeterminate loaders, video scrubber sweeps only */
--md-sys-motion-easing-linear: cubic-bezier(0.0, 0.0, 1.0, 1.0);
```

#### Velocity Profile & Physical Rationale

1. **Emphasized Decelerate (`cubic-bezier(0.05, 0.7, 0.1, 1.0)`)**:
   - *Behavior*: In the first 5% of duration ($t = 0.05$), the element traverses 70% ($y = 0.70$) of its movement vector. The remaining 30% of distance is gently damped over the last 95% of time.
   - *User Experience*: Eliminates perceived lag or "sluggishness". The interface reacts instantly to user intent while concluding with natural physical inertia.
2. **Emphasized Accelerate (`cubic-bezier(0.3, 0.0, 0.8, 0.15)`)**:
   - *Behavior*: In the first 80% of duration ($t = 0.80$), the element has only traversed 15% ($y = 0.15$) of its exit distance. It then accelerates aggressively into the off-screen boundary.
   - *User Experience*: Dismissed items clear the viewport at peak velocity so user attention is immediately freed for incoming content.
3. **Emphasized (`cubic-bezier(0.2, 0.0, 0.0, 1.0)`)**:
   - *Behavior*: Symmetrical rapid initial acceleration followed by a prolonged, silky deceleration curve. Used when an element remains continuously visible while adapting size, elevation, or position.

---

### 3.2 Duration Tokens (16-Step Scale) & Interaction Mappings

Material Design 3 specifies four duration tiers, each subdivided into 4 discrete 50ms progression steps:

| Tier | Token | Value | Target Interactions & Component Mappings |
|------|-------|-------|------------------------------------------|
| **Short** | `short1` | **50ms** | Micro-interactions: Checkbox check mark toggle, radio dot pop, button active-pressed tactile snap |
| | `short2` | **100ms** | State layer hover/focus opacity fade, button pressed release restore, window dot hover scale |
| | `short3` | **150ms** | Icon morphing (Play $\leftrightarrow$ Pause, Chevron rotate), chip select indicator, tooltip enter |
| | `short4` | **200ms** | Standard exit transitions: Dialog close, bottom sheet dismiss, dropdown menu close, drawer leave |
| **Medium** | `medium1` | **250ms** | Popover enter, dropdown menu enter, floating search bar suggestions reveal |
| | `medium2` | **300ms** | Tab indicator sliding between tabs, nav rail active indicator move, accordion expand/collapse |
| | `medium3` | **350ms** | Hover preview expand (`AnimeCard.vue`), side sheet partial slide, list item reorder |
| | `medium4` | **400ms** | Emphasized enter: Modal dialog open (`DetailModal.vue`, `LoginModal.vue`), bottom sheet slide-in |
| **Long** | `long1` | **450ms** | Staggered list cascade items, large drawer slide, EPG timeline view mode switch (`ScheduleView.vue`) |
| | `long2` | **500ms** | Fullscreen modal enter (`VideoPlayerModal.vue`), hero billboard text cascade enter, scroll reveal |
| | `long3` | **550ms** | Hero billboard slide transition, media queue reordering |
| | `long4` | **600ms** | Window size class layout morph (e.g., navigation rail $\leftrightarrow$ bottom navigation bar) |
| **Extra-Long** | `extra-long1` | **700ms** | Full page navigation / route view enter (`view-enter`), ambient background orb drifting |
| | `extra-long2` | **800ms** | Extended view crossfades with backdrop loading |
| | `extra-long3` | **900ms** | Initial application boot / splash screen dissolve |
| | `extra-long4` | **1000ms** | Auto-next episode circular countdown timer, long-running progress bar synchronization |

#### Component-Specific Interaction Mappings

1. **Buttons, Chips, & Action Elements**:
   - *Hover / Focus State Layer*: `duration-short2` (100ms) with `easing-standard`
   - *Active Press State*: `duration-short1` (50ms) with `easing-standard`
   - *Scale Feedback* (`hover:scale-105 active:scale-95`): `duration-short3` (150ms) with `easing-emphasized`
2. **Dialogs & Modals** (`DetailModal.vue`, `LoginModal.vue`, `GenrePickerModal.vue`):
   - *Enter (Backdrop)*: `duration-medium4` (400ms) with `easing-standard-decelerate` (`opacity: 0 -> 1`)
   - *Enter (Surface)*: `duration-medium4` (400ms) with `easing-emphasized-decelerate` (`scale(0.92) translateY(16px)` $\rightarrow$ `scale(1) translateY(0)`)
   - *Exit (Backdrop)*: `duration-short4` (200ms) with `easing-standard-accelerate` (`opacity: 1 -> 0`)
   - *Exit (Surface)*: `duration-short4` (200ms) with `easing-emphasized-accelerate` (`scale(1) translateY(0)` $\rightarrow$ `scale(0.95) translateY(12px)`)
3. **Bottom Sheets & Side Drawers** (`VideoPlayerModal.vue` episode drawer):
   - *Enter (Slide-in)*: `duration-medium4` (400ms) with `easing-emphasized-decelerate` (`translateX(100%) -> 0`)
   - *Exit (Slide-out)*: `duration-short4` (200ms) with `easing-emphasized-accelerate` (`0 -> translateX(100%)`)
4. **Context Menus & Dropdowns** (`TopAppBar.vue` user menu, provider selector):
   - *Enter*: `duration-medium1` (250ms) with `easing-emphasized-decelerate` (`transform-origin: top right`, `scale(0.85) -> 1`, `opacity: 0 -> 1`)
   - *Exit*: `duration-short3` (150ms) with `easing-emphasized-accelerate` (`scale(1) -> 0.9`, `opacity: 1 -> 0`)
5. **Tooltips**:
   - *Enter*: `duration-short3` (150ms) with `easing-standard-decelerate` (`opacity: 0 -> 1`, `translateY(4px) -> 0`)
   - *Exit*: `duration-short2` (100ms) with `easing-standard-accelerate` (`opacity: 1 -> 0`)
6. **List Expansions & Accordions**:
   - *Expand*: `duration-medium2` (300ms) with `easing-emphasized-decelerate`
   - *Collapse*: `duration-short4` (200ms) with `easing-emphasized-accelerate`
7. **Icon Morphs & State Indicators** (Play/Pause, Heart toggle):
   - *Morph duration*: `duration-short3` (150ms) with `easing-standard`
8. **Page Transitions & Stagger Reveals**:
   - *View Enter*: `duration-medium4` (400ms) with `easing-emphasized-decelerate` (`opacity: 0, translateY(18px)` $\rightarrow$ `opacity: 1, translateY(0)`)
   - *Stagger cascade items*: `duration-long1` (450ms) with `easing-emphasized-decelerate`, stagger step `40ms`, capped at 12 items (max delay `480ms`).

---

### 3.3 Unified CSS Design Token Naming Convention

To achieve 100% aesthetic parity and code reusability between the Web App and Desktop Player, define the following standard CSS properties on `:root` in both `web/src/style.css` and `player.html`:

```css
:root {
  /* ── MD3 Motion Easing Curves ─────────────────────────────────────── */
  --md-sys-motion-easing-emphasized: cubic-bezier(0.2, 0.0, 0.0, 1.0);
  --md-sys-motion-easing-emphasized-decelerate: cubic-bezier(0.05, 0.7, 0.1, 1.0);
  --md-sys-motion-easing-emphasized-accelerate: cubic-bezier(0.3, 0.0, 0.8, 0.15);
  --md-sys-motion-easing-standard: cubic-bezier(0.2, 0.0, 0.0, 1.0);
  --md-sys-motion-easing-standard-decelerate: cubic-bezier(0.0, 0.0, 0.2, 1.0);
  --md-sys-motion-easing-standard-accelerate: cubic-bezier(0.4, 0.0, 1.0, 1.0);
  --md-sys-motion-easing-linear: cubic-bezier(0.0, 0.0, 1.0, 1.0);

  /* ── MD3 Motion Duration Tokens (Full 16-Step Scale) ─────────────── */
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

  /* ── Ergonomic Semantic Tier Aliases (Backwards-Compatible) ─────── */
  --md-sys-motion-duration-short: var(--md-sys-motion-duration-short4);      /* 200ms */
  --md-sys-motion-duration-medium: var(--md-sys-motion-duration-medium3);   /* 350ms */
  --md-sys-motion-duration-long: var(--md-sys-motion-duration-long2);       /* 500ms */
  --md-sys-motion-duration-extra-long: var(--md-sys-motion-duration-extra-long1); /* 700ms */
}
```

#### Tailwind Configuration Schema (`web/tailwind.config.js`)

```javascript
module.exports = {
  theme: {
    extend: {
      transitionTimingFunction: {
        'md-emphasized': 'cubic-bezier(0.2, 0, 0, 1)',
        'md-emphasized-decelerate': 'cubic-bezier(0.05, 0.7, 0.1, 1)',
        'md-emphasized-accelerate': 'cubic-bezier(0.3, 0, 0.8, 0.15)',
        'md-standard': 'cubic-bezier(0.2, 0, 0, 1)',
        'md-standard-decelerate': 'cubic-bezier(0, 0, 0.2, 1)',
        'md-standard-accelerate': 'cubic-bezier(0.4, 0, 1, 1)',
      },
      transitionDuration: {
        'md-short-1': '50ms',
        'md-short-2': '100ms',
        'md-short-3': '150ms',
        'md-short-4': '200ms',
        'md-medium-1': '250ms',
        'md-medium-2': '300ms',
        'md-medium-3': '350ms',
        'md-medium-4': '400ms',
        'md-long-1': '450ms',
        'md-long-2': '500ms',
        'md-long-3': '550ms',
        'md-long-4': '600ms',
        'md-extra-long-1': '700ms',
        'md-extra-long-2': '800ms',
        'md-extra-long-3': '900ms',
        'md-extra-long-4': '1000ms',
      },
    },
  },
};
```

---

### 3.4 Reduced Motion Specification (`@media (prefers-reduced-motion: reduce)`)

MD3 accessibility standards mandate respecting the OS setting `prefers-reduced-motion: reduce`. However, **reduced motion does NOT mean eliminating all visual feedback**.

#### Core Design Rules for Reduced Motion

1. **Eliminate Large Spatial Displacements**:
   - Zero out all large translations (`translateY(18px)`, `translateY(100%)`, `translateX(100%)`).
   - Remove scale transforms (`scale(0.92)` $\rightarrow$ `scale(1)`).
   - Disable bounce, shake, or parallax effects.
2. **Preserve State Awareness via Gentle Crossfades**:
   - Replace motion transitions with a short, non-disorienting opacity crossfade: duration `100ms - 150ms`.
   - Modals and drawers appear in place via gentle opacity fade without flying across the viewport.
3. **Handle Infinite Loops & Autoplay**:
   - Skeletons (`.skeleton-shimmer`): Disable the sliding linear gradient wave. Show a static surface container tone.
   - Spinners (`.spinner`, `animate-spin`): Disable rotation. Show a static loading indicator or very slow, gentle pulse ($0.8 \leftrightarrow 1.0$ opacity).
   - Video Autoplay Next Countdown: Keep the numeric countdown, but remove sliding drawer motion.
4. **Implementation Matrix**:

```css
@media (prefers-reduced-motion: reduce) {
  /* Universal reset for animations and transitions */
  *, *::before, *::after {
    animation-duration: 0.01ms !important;
    animation-iteration-count: 1 !important;
    transition-duration: 0.01ms !important;
    scroll-behavior: auto !important;
  }

  /* Explicit gentle crossfade overrides for major views and containers */
  .view-enter,
  .animate-fade-in,
  .animate-scale-up,
  .auto-next-enter-active,
  .drawer-enter-active,
  .preview-pop-enter-active,
  .preview-pop-leave-active {
    animation: none !important;
    transition-property: opacity !important;
    transition-duration: 150ms !important;
    transform: none !important;
  }

  .reveal-hidden {
    opacity: 1 !important;
    transform: none !important;
    transition: none !important;
  }

  .skeleton-shimmer {
    animation: none !important;
    background: var(--md-sys-color-surface-container-high) !important;
  }

  .spinner {
    animation: none !important;
    border-top-color: var(--md-sys-color-primary) !important;
    opacity: 0.85 !important;
  }
}
```

---

### 3.5 60fps Performance Criteria & Optimization Rules

To guarantee silky 60fps interaction on standard displays and 120fps on ProMotion/high-refresh monitors without jank during video playback:

#### 1. Compositor-Only Property Enforcement
- **Allowlist**: Animations and transitions MUST ONLY mutate `transform` and `opacity`.
- **Blocklist**: Strictly prohibit animating layout and geometry properties:
  - ❌ `width`, `height`, `min-width`, `max-height`
  - ❌ `top`, `left`, `bottom`, `right`
  - ❌ `margin`, `padding`
  - ❌ `border-width`
- **Prohibit `transition: all`**: Always declare explicit properties (`transition: transform ... , opacity ...;`). `transition: all` forces the browser style engine to evaluate every CSS property on every frame.

#### 2. Reflow & Repaint Hazard Elimination
- **Desktop Player Window Controls**:
  - *Hazard*: In `player.html`:98, `.window-btn` animates `width: 0 -> 28px` and `margin-right: 0 -> 7px` on hover.
  - *Optimization*: Set fixed button geometry (`width: 28px`, `margin-right: 7px`). Wrap in a clipping container or use `transform: scale(0)` to `scale(1)` and `opacity: 0 -> 1`.
- **Hover Shadow Optimization via `::after` Pseudo-Elements**:
  - *Hazard*: Animating `box-shadow` on hover (e.g., `hover:shadow-elevation-3`) triggers expensive CPU rasterization repaints on every frame.
  - *Optimization*: Pre-render the elevation shadow on an `::after` pseudo-element with `opacity: 0`, and animate `opacity: 0 -> 1` on hover:
    ```css
    .md3-card-elevated {
      position: relative;
    }
    .md3-card-elevated::after {
      content: '';
      position: absolute;
      inset: 0;
      border-radius: inherit;
      box-shadow: var(--md-sys-elevation-3);
      opacity: 0;
      transition: opacity var(--md-sys-motion-duration-short2) var(--md-sys-motion-easing-standard);
      pointer-events: none;
    }
    .md3-card-elevated:hover::after {
      opacity: 1;
    }
    ```
- **Backdrop-Filter Throttling**:
  - `backdrop-filter: blur(...)` during simultaneous scale and slide animations is GPU-intensive and drops frames during video playback.
  - For active transitions, fade backdrop opacity rather than recomputing live blurs on moving geometry.

#### 3. GPU Layer Promotion & Memory Discipline
- **Selective `will-change`**:
  - Only promote elements that are actively transitioning (e.g., in `.modal-enter-active` or on `:hover`).
  - NEVER apply `will-change: transform` globally across card rails, lists, or static elements; doing so exhausts GPU VRAM and causes layer thrashing.
- **Subpixel Antialiasing & Jitter Prevention**:
  - Apply `transform: translateZ(0)` and `backface-visibility: hidden` on modal surfaces to ensure text remains crisp during GPU scaling.

---

## 4. Five-Component Handoff Report

### 4.1 Observation
1. **Existing Token Fragmentation**:
   - `c:\Users\heiznerd nguyen\Documents\NekoStream-CLI\web\src\style.css` lines 45-51 defines only 4 easing curves and 3 coarse duration tokens (`--md-sys-motion-duration-short: 200ms`, `medium: 350ms`, `long: 500ms`), missing standard decelerate/accelerate and the 16-step scale.
   - `c:\Users\heiznerd nguyen\Documents\NekoStream-CLI\player.html` line 16 defines only a single token `--md-sys-motion-easing-emphasized-decelerate`, while line 70 and 98 use hardcoded `ease` with arbitrary times (`0.18s`, `0.16s`, `0.15s`).
2. **Reflow Animation in Desktop Player**:
   - `c:\Users\heiznerd nguyen\Documents\NekoStream-CLI\player.html` line 98 explicitly animates layout geometry: `transition: width 0.2s ease, margin-right 0.2s ease, opacity 0.16s ease, transform 0.2s ease...`.
3. **Broken / Orphaned Animation Classes**:
   - `c:\Users\heiznerd nguyen\Documents\NekoStream-CLI\web\src\components\GenrePickerModal.vue` line 70 references `animate-scale-in`, which does not exist in `style.css` or Tailwind config.
4. **Instant Dismissal Without Leave Transitions**:
   - In `DetailModal.vue`:84, `LoginModal.vue`:85, and `GenrePickerModal.vue`:64, components use bare `v-if` without `<Transition>` wrapper or leave animations. Closing produces an instant 0ms cut.
5. **Non-Standard Easing & Durations**:
   - In `AnimeCard.vue`:333, `.preview-pop-enter-active` uses custom `cubic-bezier(0.16, 1, 0.3, 1)` and symmetric 220ms.
   - In `VideoPlayerModal.vue`:554, 567, transitions hardcode `cubic-bezier(0.05, 0.7, 0.1, 1)` and `all` with no reduced-motion query.
6. **Tailwind Motion Deficit**:
   - `web/tailwind.config.js` lines 58-75 configures shape and elevation tokens but provides zero `transitionTimingFunction` or `transitionDuration` extensions.

### 4.2 Logic Chain
1. Material Design 3 specifies that motion is an expressive, branded design language requiring asymmetric curves (enter decelerates rapidly, exit accelerates swiftly).
2. The presence of non-standard bezier strings, arbitrary durations, and default browser `ease` across `player.html`, `AnimeCard.vue`, and `VideoPlayerModal.vue` creates perceptual inconsistency and breaks the MD3 showcase objective.
3. Modals and drawers terminating abruptly on dismissal violates Acceptance Criteria R1 ("Áp dụng nhất quán hệ thống motion tokens của Material Design 3").
4. Animating `width` and `margin-right` in `player.html` triggers layout recalculation (reflow) on every animation frame, violating Acceptance Criteria R2 (60fps performance without jank).
5. The lack of reduced-motion blocks in `player.html`, `VideoPlayerModal.vue`, and modal components violates Acceptance Criteria R3.
6. Establishing a unified `--md-sys-motion-*` token foundation and Tailwind configuration will allow the engineering team to seamlessly replace hardcoded values with standard MD3 tokens.

### 4.3 Caveats
- Material Design 3 Expressive (May 2025) introduced spring physics for native Android Jetpack Compose; however, the authoritative `@material/web` guideline explicitly designates CSS easing curves and duration tokens as the standard implementation for Web and desktop webviews.
- Third-party injected player iframes (e.g., Google CDN, Artplayer controls inside webview) operate under independent iframe document contexts; our motion tokens apply to host overlays, window controls, and native modals.

### 4.4 Conclusion
The current motion implementation has a solid conceptual start with initial MD3 color and shape adoption, but suffers from token fragmentation, missing exit animations, layout reflow hazards, and incomplete reduced-motion coverage. By adopting the comprehensive MD3 specification detailed herein (exact easing curves, 16-step duration scale, unified `--md-sys-motion-*` CSS variables, Tailwind configuration, and compositor-only performance rules), the implementation team will achieve a flawless 60fps MD3 showcase.

### 4.5 Verification Method
1. **Token Completeness Inspection**:
   - Check `:root` in `web/src/style.css` and `player.html` for all 7 easing curves and 16 duration tokens.
   - Verify `web/tailwind.config.js` exposes `ease-md-*` and `duration-md-*` utilities.
2. **Build & Lint Verification**:
   - Execute `npm run build` in root and `npm run build` in `web/` to ensure zero compilation or CSS syntax errors.
3. **Reduced Motion Audit**:
   - Emulate prefers-reduced-motion via Chrome/Edge DevTools (Rendering tab $\rightarrow$ Emulate CSS media feature `prefers-reduced-motion: reduce`). Verify that modals, view-enters, and spinners transition into gentle crossfades or static indicators.
4. **Performance & 60fps Frame Rate Audit**:
   - Record DevTools Performance panel timeline while hovering window controls, opening `DetailModal`, and scrolling anime rails. Confirm 0 forced reflow warnings ("Layout" events during animation frames) and steady 60fps compositor thread execution.
