# Milestone 1 Token Foundation & CSS Architecture Handoff

**Author**: `teamwork_explorer_m1_1` (Web Tokens & CSS Architecture Explorer)  
**Date**: 2026-10-30  
**Target Files**: `web/src/style.css`, `web/tailwind.config.js`  
**Target Milestone**: Milestone 1 (Web App MD3 Motion Tokens & Animation Standardization)  
**Integrity Mode**: development  

---

## 1. Observation

Direct examination of `web/src/style.css`, `web/tailwind.config.js`, and component references revealed the following:

1. **Incomplete Motion Tokens on `:root` in `web/src/style.css`** (lines 44-52):
   ```css
   /* Motion physics: MD3 Expressive spring transitions */
   --md-sys-motion-easing-emphasized: cubic-bezier(0.2, 0, 0, 1);
   --md-sys-motion-easing-emphasized-decelerate: cubic-bezier(0.05, 0.7, 0.1, 1);
   --md-sys-motion-easing-emphasized-accelerate: cubic-bezier(0.3, 0, 0.8, 0.15);
   --md-sys-motion-easing-standard: cubic-bezier(0.2, 0, 0, 1);
   --md-sys-motion-duration-short: 200ms;
   --md-sys-motion-duration-medium: 350ms;
   --md-sys-motion-duration-long: 500ms;
   ```
   - Only 4 easing curves are defined (`emphasized`, `emphasized-decelerate`, `emphasized-accelerate`, `standard`).
   - Missing 3 MD3 canonical easing curves: `standard-decelerate` (`cubic-bezier(0.0, 0.0, 0.2, 1.0)`), `standard-accelerate` (`cubic-bezier(0.4, 0.0, 1.0, 1.0)`), and `linear` (`cubic-bezier(0.0, 0.0, 1.0, 1.0)`).
   - Only 3 coarse duration tokens exist. The full MD3 16-step duration ladder (`--md-sys-motion-duration-short1` through `--md-sys-motion-duration-extra-long4`, 50ms to 1000ms) and `--md-sys-motion-duration-extra-long: 700ms` alias are missing.

2. **Zero Motion Extensions in `web/tailwind.config.js`** (lines 58-76):
   - `tailwind.config.js` defines `colors`, `fontFamily`, `borderRadius`, and `boxShadow`, but contains **no** `transitionTimingFunction` or `transitionDuration` entries.
   - Consequently, MD3 utility classes such as `ease-md-emphasized`, `ease-md-emphasized-decelerate`, `duration-md-short-3`, `duration-md-medium-4` are unavailable in Tailwind templates.

3. **Arbitrary Hardcoded Durations in `web/src/style.css` Utilities** (lines 208-240):
   ```css
   .animate-fade-in {
     animation: md3-fade-in 0.3s var(--md-sys-motion-easing-emphasized-decelerate) both;
   }
   .animate-scale-up {
     animation: md3-scale-up 0.42s var(--md-sys-motion-easing-emphasized-decelerate) both;
   }
   .view-enter {
     animation: md3-fade-slide-up 0.4s var(--md-sys-motion-easing-emphasized-decelerate) both;
   }
   .stagger-reveal > * {
     animation: md3-fade-slide-up 0.45s var(--md-sys-motion-easing-emphasized-decelerate) both;
     animation-delay: calc(min(var(--stagger-i, 0), 12) * 40ms);
   }
   .reveal-hidden.revealed {
     opacity: 1;
     transform: none;
     transition:
       opacity 0.5s var(--md-sys-motion-easing-emphasized-decelerate),
       transform 0.5s var(--md-sys-motion-easing-emphasized-decelerate);
   }
   ```
   - Timings use raw values (`0.3s`, `0.42s`, `0.4s`, `0.45s`, `0.5s`) instead of CSS custom properties. Specifically, `0.42s` in `.animate-scale-up` deviates from the MD3 400ms (`medium4`) standard.

4. **Missing Class `.animate-scale-in` in `GenrePickerModal.vue:70`**:
   - `GenrePickerModal.vue` references `class="... animate-scale-in"`, but `.animate-scale-in` is undefined in both `style.css` and Tailwind.

5. **Missing Dialog & Modal Transition Classes in `web/src/style.css`**:
   - `web/src/style.css` lacks Vue `<Transition name="md3-dialog">` and `<Transition name="md3-fade">` transition classes (`.md3-dialog-enter-active`, `.md3-dialog-leave-active`, etc.).
   - As a result, modal dismissals in `DetailModal.vue`, `LoginModal.vue`, and `GenrePickerModal.vue` terminate abruptly with 0ms cut.

6. **Incomplete Reduced Motion Fallbacks in `web/src/style.css`** (lines 241-255):
   ```css
   @media (prefers-reduced-motion: reduce) {
     .view-enter,
     .stagger-reveal > *,
     .animate-fade-in,
     .animate-scale-up,
     .skeleton-shimmer {
       animation: none;
     }
     .reveal-hidden {
       opacity: 1;
       transform: none;
       transition: none;
     }
   }
   ```
   - Missing universal reset (`*, *::before, *::after` with `animation-duration: 0.01ms`, `scroll-behavior: auto`).
   - Missing gentle opacity crossfades (150ms) for modal and view enter transitions.
   - Missing reset for `.animate-scale-in`, `.spinner`, `animate-spin`, `animate-ping`, `animate-bounce`.

7. **Build Baseline Verification**:
   - Command `npm --prefix web run build` executed successfully in 8.60s (`dist/assets/index-*.css` 59.25 kB, `index-*.js` 1,062.99 kB).

---

## 2. Logic Chain

1. **Step 1 — Foundation Token Completeness**:
   - *From Observation 1*: Without the complete 7 easing curves and 16-step scale defined in `:root`, subsequent components and dialogs cannot reference standardized tokens, leading to hardcoded values and visual inconsistency.
   - *Remedy*: Expand `:root` in `web/src/style.css` to define the 7 canonical easing curves (`emphasized`, `emphasized-decelerate`, `emphasized-accelerate`, `standard`, `standard-decelerate`, `standard-accelerate`, `linear`), the full 16-step duration ladder (`short1` = 50ms through `extra-long4` = 1000ms), backward-compatible semantic tier aliases (`short`, `medium`, `long`, `extra-long`), and hyphenated aliases (`short-1` through `extra-long-4`).

2. **Step 2 — Tailwind Utility Integration**:
   - *From Observation 2*: Vue templates in `web/src` rely heavily on Tailwind utility classes for component styling. Without `transitionTimingFunction` and `transitionDuration` configured in `web/tailwind.config.js`, developers are forced to use arbitrary values (`ease-out`, `duration-300`) or inline style tags.
   - *Remedy*: Configure `extend.transitionTimingFunction` with MD3 easing tokens (`md-emphasized`, `md-emphasized-decelerate`, `md-emphasized-accelerate`, `md-standard`, `md-standard-decelerate`, `md-standard-accelerate`, `md-linear`) and `extend.transitionDuration` with MD3 steps (`md-short-1` through `md-extra-long-4`, plus semantic aliases `md-short`, `md-medium`, `md-long`, `md-extra-long`).

3. **Step 3 — Utility Class Standardization & Defect Fix**:
   - *From Observation 3 & 4*: The utility classes `.animate-fade-in`, `.animate-scale-up`, `.view-enter`, `.stagger-reveal`, and `.reveal-hidden` hardcode arbitrary durations. Furthermore, `GenrePickerModal.vue:70` fails to animate because `.animate-scale-in` is undefined.
   - *Remedy*: Update all utility classes to reference MD3 CSS custom properties (`var(--md-sys-motion-duration-medium4)`, etc.) and define `.animate-scale-in` as a unified alias for `.animate-scale-up`.

4. **Step 4 — Dialog Transition Lifecycle Support**:
   - *From Observation 5*: Modals need asymmetric enter (400ms decelerate) and exit (200ms accelerate) transitions to fulfill MD3 specifications without jarring 0ms unmount cuts.
   - *Remedy*: Define standard Vue `<Transition name="md3-dialog">` rules in `web/src/style.css`. The backdrop fades over 400ms enter / 200ms exit, while the child surface scales and translates (`scale(0.92) translateY(16px)` $\rightarrow$ `scale(1) translateY(0)` enter; `scale(1) translateY(0)` $\rightarrow$ `scale(0.95) translateY(12px)` exit) with `will-change: transform, opacity`. Provide `.md3-fade` as a lightweight fade alternative.

5. **Step 5 — Universal Reduced Motion Graceful Degradation**:
   - *From Observation 6*: Users with vestibular disorders must not experience large scale or translation shifts. However, simply killing animations with `none` causes flashes of unstyled content.
   - *Remedy*: Upgrade `@media (prefers-reduced-motion: reduce)` to include universal resets, convert dialog/modal and view animations into gentle 150ms opacity fades with `transform: none !important`, and silence infinite spinners/shimmers.

---

## 3. Caveats

1. **Spring Physics vs CSS Easing on Web**:
   - MD3 Expressive (May 2025) introduced spring physics for Jetpack Compose on Android; however, Google's authoritative Web guidance (`@material/web` and `references/typography-and-shape.md`:295) explicitly specifies CSS cubic-bezier curves and duration ladders for Web and desktop webview platforms.
2. **Component File Scopes**:
   - Updating modal templates (`DetailModal.vue`, `GenrePickerModal.vue`, `LoginModal.vue`, `VideoPlayerModal.vue`) to wrap elements in `<Transition name="md3-dialog">` belongs to Explorer M1-2 and the Worker. This report focuses strictly on providing the shared CSS classes and Tailwind tokens so those component updates succeed immediately.
3. **No Unintentional Breaking Changes**:
   - Backward-compatible semantic aliases (`--md-sys-motion-duration-short: 200ms`, `medium: 350ms`, `long: 500ms`) are strictly preserved alongside the 16-step scale so any existing code using them remains functional.

---

## 4. Conclusion & Exact Replacement Chunks for Worker

The Worker should apply the following precise edits to `web/src/style.css` and `web/tailwind.config.js`.

### 4.1 Target 1: `web/src/style.css` — Root Tokens Chunk

**Location**: Lines 44 to 52 in `web/src/style.css`.  
**Action**: Replace existing lines 44-52 with the comprehensive MD3 token set:

#### Existing Code (Lines 44-52):
```css
  /* Motion physics: MD3 Expressive spring transitions */
  --md-sys-motion-easing-emphasized: cubic-bezier(0.2, 0, 0, 1);
  --md-sys-motion-easing-emphasized-decelerate: cubic-bezier(0.05, 0.7, 0.1, 1);
  --md-sys-motion-easing-emphasized-accelerate: cubic-bezier(0.3, 0, 0.8, 0.15);
  --md-sys-motion-easing-standard: cubic-bezier(0.2, 0, 0, 1);
  --md-sys-motion-duration-short: 200ms;
  --md-sys-motion-duration-medium: 350ms;
  --md-sys-motion-duration-long: 500ms;
```

#### Replacement Code:
```css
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
```

---

### 4.2 Target 2: `web/src/style.css` — Utility Animations, Dialog Transitions & Reduced Motion Chunk

**Location**: Lines 206 to 255 in `web/src/style.css`.  
**Action**: Replace existing lines 206-255 with standardized utilities, Vue `<Transition>` dialog classes, and upgraded reduced motion support:

#### Existing Code (Lines 206-255):
```css
/* Utility classes referenced across components. They were previously used
   but never defined — modals and overlays appeared with no motion at all. */
.animate-fade-in {
  animation: md3-fade-in 0.3s var(--md-sys-motion-easing-emphasized-decelerate) both;
}

.animate-scale-up {
  animation: md3-scale-up 0.42s var(--md-sys-motion-easing-emphasized-decelerate) both;
}

/* Page-level enter: emphasized decelerate (MD3 enter transitions) */
.view-enter {
  animation: md3-fade-slide-up 0.4s var(--md-sys-motion-easing-emphasized-decelerate) both;
}

/* Staggered card reveal: children cascade in with a small delay each */
.stagger-reveal > * {
  animation: md3-fade-slide-up 0.45s var(--md-sys-motion-easing-emphasized-decelerate) both;
  animation-delay: calc(min(var(--stagger-i, 0), 12) * 40ms);
}

/* Scroll reveal (v-reveal directive): hidden until first intersection */
.reveal-hidden {
  opacity: 0;
  transform: translateY(26px);
}

.reveal-hidden.revealed {
  opacity: 1;
  transform: none;
  transition:
    opacity 0.5s var(--md-sys-motion-easing-emphasized-decelerate),
    transform 0.5s var(--md-sys-motion-easing-emphasized-decelerate);
}

@media (prefers-reduced-motion: reduce) {
  .view-enter,
  .stagger-reveal > *,
  .animate-fade-in,
  .animate-scale-up,
  .skeleton-shimmer {
    animation: none;
  }
  .reveal-hidden {
    opacity: 1;
    transform: none;
    transition: none;
  }
}
```

#### Replacement Code:
```css
/* Utility classes referenced across components. Standardized with MD3 tokens. */
.animate-fade-in {
  animation: md3-fade-in var(--md-sys-motion-duration-medium2) var(--md-sys-motion-easing-emphasized-decelerate) both;
}

.animate-scale-up,
.animate-scale-in {
  animation: md3-scale-up var(--md-sys-motion-duration-medium4) var(--md-sys-motion-easing-emphasized-decelerate) both;
}

/* Page-level enter: emphasized decelerate (MD3 enter transitions - 400ms) */
.view-enter {
  animation: md3-fade-slide-up var(--md-sys-motion-duration-medium4) var(--md-sys-motion-easing-emphasized-decelerate) both;
}

/* Staggered card reveal: children cascade in with a small delay each (450ms) */
.stagger-reveal > * {
  animation: md3-fade-slide-up var(--md-sys-motion-duration-long1) var(--md-sys-motion-easing-emphasized-decelerate) both;
  animation-delay: calc(min(var(--stagger-i, 0), 12) * 40ms);
}

/* Scroll reveal (v-reveal directive): hidden until first intersection (500ms) */
.reveal-hidden {
  opacity: 0;
  transform: translateY(26px);
}

.reveal-hidden.revealed {
  opacity: 1;
  transform: none;
  transition:
    opacity var(--md-sys-motion-duration-long2) var(--md-sys-motion-easing-emphasized-decelerate),
    transform var(--md-sys-motion-duration-long2) var(--md-sys-motion-easing-emphasized-decelerate);
}

/* ── MD3 Dialog Transition (Vue <Transition name="md3-dialog">) ───────── */

/* Backdrop (outer container) fade transition */
.md3-dialog-enter-active {
  transition: opacity var(--md-sys-motion-duration-medium4) var(--md-sys-motion-easing-standard-decelerate);
}

.md3-dialog-leave-active {
  transition: opacity var(--md-sys-motion-duration-short4) var(--md-sys-motion-easing-standard-accelerate);
}

.md3-dialog-enter-from,
.md3-dialog-leave-to {
  opacity: 0;
}

.md3-dialog-enter-to,
.md3-dialog-leave-from {
  opacity: 1;
}

/* Inner surface: scale & slide asymmetric motion */
.md3-dialog-enter-active > div,
.md3-dialog-enter-active .md3-dialog-surface,
.md3-dialog-surface-enter-active {
  transition:
    transform var(--md-sys-motion-duration-medium4) var(--md-sys-motion-easing-emphasized-decelerate),
    opacity var(--md-sys-motion-duration-medium4) var(--md-sys-motion-easing-emphasized-decelerate);
  will-change: transform, opacity;
}

.md3-dialog-leave-active > div,
.md3-dialog-leave-active .md3-dialog-surface,
.md3-dialog-surface-leave-active {
  transition:
    transform var(--md-sys-motion-duration-short4) var(--md-sys-motion-easing-emphasized-accelerate),
    opacity var(--md-sys-motion-duration-short4) var(--md-sys-motion-easing-emphasized-accelerate);
  will-change: transform, opacity;
}

.md3-dialog-enter-from > div,
.md3-dialog-enter-from .md3-dialog-surface,
.md3-dialog-surface-enter-from {
  opacity: 0;
  transform: scale(0.92) translateY(16px);
}

.md3-dialog-leave-to > div,
.md3-dialog-leave-to .md3-dialog-surface,
.md3-dialog-surface-leave-to {
  opacity: 0;
  transform: scale(0.95) translateY(12px);
}

.md3-dialog-enter-to > div,
.md3-dialog-leave-from > div,
.md3-dialog-enter-to .md3-dialog-surface,
.md3-dialog-leave-from .md3-dialog-surface,
.md3-dialog-surface-enter-to,
.md3-dialog-surface-leave-from {
  opacity: 1;
  transform: scale(1) translateY(0);
}

/* ── MD3 Fade Transition (Vue <Transition name="md3-fade">) ───────────── */
.md3-fade-enter-active {
  transition: opacity var(--md-sys-motion-duration-medium4) var(--md-sys-motion-easing-standard-decelerate);
}

.md3-fade-leave-active {
  transition: opacity var(--md-sys-motion-duration-short4) var(--md-sys-motion-easing-standard-accelerate);
}

.md3-fade-enter-from,
.md3-fade-leave-to {
  opacity: 0;
}

.md3-fade-enter-to,
.md3-fade-leave-from {
  opacity: 1;
}

/* ── MD3 Accessibility: Reduced Motion ───────────────────────────────── */
@media (prefers-reduced-motion: reduce) {
  *, *::before, *::after {
    animation-duration: 0.01ms !important;
    animation-iteration-count: 1 !important;
    transition-duration: 0.01ms !important;
    scroll-behavior: auto !important;
  }

  .view-enter,
  .stagger-reveal > *,
  .animate-fade-in,
  .animate-scale-up,
  .animate-scale-in,
  .md3-dialog-enter-active,
  .md3-dialog-leave-active,
  .md3-dialog-surface-enter-active,
  .md3-dialog-surface-leave-active,
  .md3-fade-enter-active,
  .md3-fade-leave-active {
    animation: none !important;
    transition-property: opacity !important;
    transition-duration: 150ms !important;
    transform: none !important;
  }

  .md3-dialog-enter-active > div,
  .md3-dialog-leave-active > div,
  .md3-dialog-enter-from > div,
  .md3-dialog-leave-to > div,
  .md3-dialog-surface-enter-from,
  .md3-dialog-surface-leave-to {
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

  .spinner, .animate-spin, .animate-ping, .animate-bounce, .animate-pulse {
    animation: none !important;
  }
}
```

---

### 4.3 Target 3: `web/tailwind.config.js` — Theme Extensions

**Location**: Lines 69 to 76 in `web/tailwind.config.js`.  
**Action**: Add `transitionTimingFunction` and `transitionDuration` into `theme.extend` after `boxShadow`:

#### Existing Code (Lines 69-76):
```javascript
      boxShadow: {
        'elevation-1': '0px 1px 3px 1px rgba(0, 0, 0, 0.25), 0px 1px 2px 0px rgba(0, 0, 0, 0.4)',
        'elevation-2': '0px 2px 6px 2px rgba(0, 0, 0, 0.25), 0px 1px 2px 0px rgba(0, 0, 0, 0.4)',
        'elevation-3': '0px 4px 8px 3px rgba(0, 0, 0, 0.25), 0px 1px 3px 0px rgba(0, 0, 0, 0.4)',
        'elevation-4': '0px 6px 10px 4px rgba(0, 0, 0, 0.25), 0px 2px 3px 0px rgba(0, 0, 0, 0.4)',
        'elevation-5': '0px 8px 12px 6px rgba(0, 0, 0, 0.25), 0px 4px 4px 0px rgba(0, 0, 0, 0.4)',
      },
    },
  },
  plugins: [],
}
```

#### Replacement Code:
```javascript
      boxShadow: {
        'elevation-1': '0px 1px 3px 1px rgba(0, 0, 0, 0.25), 0px 1px 2px 0px rgba(0, 0, 0, 0.4)',
        'elevation-2': '0px 2px 6px 2px rgba(0, 0, 0, 0.25), 0px 1px 2px 0px rgba(0, 0, 0, 0.4)',
        'elevation-3': '0px 4px 8px 3px rgba(0, 0, 0, 0.25), 0px 1px 3px 0px rgba(0, 0, 0, 0.4)',
        'elevation-4': '0px 6px 10px 4px rgba(0, 0, 0, 0.25), 0px 2px 3px 0px rgba(0, 0, 0, 0.4)',
        'elevation-5': '0px 8px 12px 6px rgba(0, 0, 0, 0.25), 0px 4px 4px 0px rgba(0, 0, 0, 0.4)',
      },
      transitionTimingFunction: {
        'md-emphasized': 'cubic-bezier(0.2, 0, 0, 1)',
        'md-emphasized-decelerate': 'cubic-bezier(0.05, 0.7, 0.1, 1)',
        'md-emphasized-accelerate': 'cubic-bezier(0.3, 0, 0.8, 0.15)',
        'md-standard': 'cubic-bezier(0.2, 0, 0, 1)',
        'md-standard-decelerate': 'cubic-bezier(0, 0, 0.2, 1)',
        'md-standard-accelerate': 'cubic-bezier(0.4, 0, 1, 1)',
        'md-linear': 'cubic-bezier(0, 0, 1, 1)',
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
        'md-short': '200ms',
        'md-medium': '350ms',
        'md-long': '500ms',
        'md-extra-long': '700ms',
      },
    },
  },
  plugins: [],
}
```

---

## 5. Verification Method

To independently verify the implementation:

### 5.1 Static Token Completeness Check
Inspect `web/src/style.css` and verify:
1. **7 MD3 Easing Curves** are declared on `:root`:
   - `--md-sys-motion-easing-emphasized: cubic-bezier(0.2, 0.0, 0.0, 1.0);`
   - `--md-sys-motion-easing-emphasized-decelerate: cubic-bezier(0.05, 0.7, 0.1, 1.0);`
   - `--md-sys-motion-easing-emphasized-accelerate: cubic-bezier(0.3, 0.0, 0.8, 0.15);`
   - `--md-sys-motion-easing-standard: cubic-bezier(0.2, 0.0, 0.0, 1.0);`
   - `--md-sys-motion-easing-standard-decelerate: cubic-bezier(0.0, 0.0, 0.2, 1.0);`
   - `--md-sys-motion-easing-standard-accelerate: cubic-bezier(0.4, 0.0, 1.0, 1.0);`
   - `--md-sys-motion-easing-linear: cubic-bezier(0.0, 0.0, 1.0, 1.0);`
2. **16-Step Duration Scale**:
   - Verify `--md-sys-motion-duration-short1: 50ms;` through `--md-sys-motion-duration-extra-long4: 1000ms;`.
3. **Semantic Tier Aliases**:
   - Verify `--md-sys-motion-duration-short: var(--md-sys-motion-duration-short4);` (or `200ms`).
   - Verify `--md-sys-motion-duration-medium: var(--md-sys-motion-duration-medium3);` (or `350ms`).
   - Verify `--md-sys-motion-duration-long: var(--md-sys-motion-duration-long2);` (or `500ms`).
   - Verify `--md-sys-motion-duration-extra-long: var(--md-sys-motion-duration-extra-long1);` (or `700ms`).
4. **Tailwind Classes**:
   - In `web/tailwind.config.js`, check that `extend.transitionTimingFunction` has `md-emphasized`, `md-emphasized-decelerate`, `md-emphasized-accelerate`, `md-standard`, `md-standard-decelerate`, `md-standard-accelerate`.
   - In `web/tailwind.config.js`, check that `extend.transitionDuration` has `md-short-1` through `md-extra-long-4`.
5. **Class Support**:
   - Confirm `.animate-scale-in` is defined alongside `.animate-scale-up`.
   - Confirm `.md3-dialog-enter-active`, `.md3-dialog-leave-active`, `.md3-dialog-enter-from`, `.md3-dialog-leave-to` exist.

### 5.2 Build & Compilation Command
Run the web application build command:
```powershell
npm --prefix web run build
```
**Expected Result**:
- Command exits with code 0.
- Vite compiles `dist/` without any PostCSS or Tailwind syntax errors.
- Bundle CSS includes all new animation and transition rules.

### 5.3 Automated E2E Test Suite Run
Once the E2E test suite is published by `teamwork_test_writer_e2e_1`:
```powershell
node tests/e2e/test-runner.mjs
```
**Expected Result**:
- Tier 1 token tests pass with 100% compliance across all easing curves, duration ladders, and Tailwind utility classes.
- Reduced motion emulation tests pass without layout displacement.

### 5.4 Invalidation Conditions
The implementation is invalid if:
- Any of the 7 MD3 easing curves or 16 duration tokens fail to resolve on `:root`.
- Tailwind fails to generate `ease-md-*` or `duration-md-*` utility classes.
- `.animate-scale-in` remains an undefined class.
- The build produces PostCSS parsing errors or broken CSS output.
