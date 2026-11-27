> **Tài liệu lịch sử:** trạng thái trước cleanup desktop/web ngày 2026-11-27. Phạm vi hiện tại và kế hoạch triển khai nằm ở [CLI Rust plan](rust/CLI_MIGRATION_PLAN.md); không dùng backlog web/desktop cũ làm yêu cầu mới.

# Project: NekoStream-CLI MD3 Motion & Animation Optimization Showcase

## Architecture
The NekoStream-CLI presentation layer consists of two primary UI surfaces sharing a unified Material Design 3 design system:
1. **Web Application (`web/`)**:
   - Vue 3 (Composition API) + Vite + Tailwind CSS + GSAP.
   - Core interactive surfaces: TopAppBar, NavigationRail, HeroBillboard, AnimeRail, AnimeCard (with hover preview popover), ScheduleView (EPG TV guide), Modals (DetailModal, GenrePickerModal, LoginModal, VideoPlayerModal), and AmbientBackground.
2. **Desktop Video Player (`player.html`, `isolate.css`, `desktop-main.js`)**:
   - Frameless Electron window with custom macOS/MD3-style window controls (`.window-controls`, `.window-dot`, `.window-btn`).
   - Video engine: Artplayer (HLS/MP4) with custom player controls, scrub bar, volume slider, settings dropdowns, loading overlay, and iframe webview ad-isolation (`isolate.css`).
3. **Shared Design Token System**:
   - Centralized Material Design 3 CSS custom properties (`--md-sys-motion-*`) defined on `:root` across both surfaces.
   - Tailwind theme extensions (`transitionTimingFunction` and `transitionDuration`) ensuring seamless component styling.
   - Universal accessibility enforcement via `@media (prefers-reduced-motion: reduce)` and runtime `matchMedia` detection.
   - 60fps compositor-only rendering pipeline (`transform`, `opacity`) guaranteeing smooth video playback without frame drops.

---

## Feature Inventory
Every feature identified during the comprehensive Survey phase is assigned to a milestone below.

| # | Feature | Description | Milestone | Source |
|---|---------|-------------|-----------|--------|
| 1 | MD3 Motion Tokens in `style.css` | Define 7 canonical easing curves and 16-step duration scale on `:root` in `web/src/style.css` | M1 | Survey (Spec Miner) |
| 2 | Tailwind MD3 Motion Extensions | Configure `transitionTimingFunction` (`ease-md-*`) and `transitionDuration` (`duration-md-*`) in `web/tailwind.config.js` | M1 | Survey (Spec Miner / Explorer 2) |
| 3 | Modal Enter & Exit Transitions | Wrap `DetailModal`, `LoginModal`, `GenrePickerModal`, `VideoPlayerModal` in Vue `<Transition>` with asymmetric MD3 curves (400ms enter, 200ms exit) | M1 | Survey (Explorer 2) |
| 4 | Fix Broken Animation Class | Fix undefined `animate-scale-in` in `GenrePickerModal.vue` and unify with standard `.animate-scale-up` / MD3 dialog transitions | M1 | Survey (Spec Miner / Explorer 2) |
| 5 | Menu & Dropdown MD3 Transitions | Add animated `<Transition>` wrappers for user account menu and provider dropdown in `TopAppBar.vue` with `transform-origin: top right` | M1 | Survey (Explorer 2) |
| 6 | Card Preview Popover Standardization | Refactor `AnimeCard.vue` `.preview-pop-*` transition from non-standard bezier to MD3 Emphasized Decelerate (250ms) enter / Accelerate (150ms) exit | M1 | Survey (Spec Miner / Explorer 2) |
| 7 | Hero & Video Player Overlay Tokens | Update transitions in `HeroBillboard.vue` and `VideoPlayerModal.vue` (episode drawer, auto-next countdown) to use MD3 tokens and explicit properties | M1 | Survey (Explorer 2) |
| 8 | GSAP MD3 Easing Harmonization | Update `web/src/lib/gsap.ts` helper curves to match MD3 easing and respect reduced motion | M1 | Survey (Explorer 2) |
| 9 | Desktop Player Motion Tokens | Define full MD3 motion easing and duration CSS custom properties in `player.html` `:root` | M2 | Survey (Spec Miner / Explorer 3) |
| 10 | Frameless Window Controls Refactoring | Refactor `.window-btn` and `.window-dot` in `player.html`: eliminate `width`/`margin-right` reflow; animate `transform` and `opacity` | M2 | Survey (Spec Miner / Explorer 3) |
| 11 | Player Loading Overlay & Spinner | Standardize `#loading-overlay` exit with `emphasized-accelerate` (200ms) and upgrade `.spinner` to MD3 circular progress motion | M2 | Survey (Explorer 3) |
| 12 | Artplayer MD3 Motion & Visual Overrides | Override Artplayer CSS in `player.html`: `--art-transition-duration: 300ms`, control bar slide, volume panel, settings menu, toast HUD with MD3 curves | M2 | Survey (Explorer 3) |
| 13 | Player Progress Bar ScaleY Refactor | Replace `.art-control-progress-inner` `height: 50% -> 100%` reflow with compositor `transform: scaleY(...)` | M2 | Survey (Explorer 3) |
| 14 | Web App Reflow Elimination | Replace `width` animations in `HeroBillboard.vue` (indicators) and `VideoPlayerModal.vue` (countdown) with `transform: scaleX(...)` | M3 | Survey (Explorer 2) |
| 15 | Hover Shadow Repaint Optimization | Optimize card and button hover elevation in `AnimeCard.vue` and `style.css` using pre-rendered `::after` opacity crossfades | M3 | Survey (Spec Miner) |
| 16 | Ambient Background Damping | Optimize `AmbientBackground.vue` mouse tracking: throttle/dampen updates and prevent compositor overhead | M3 | Survey (Explorer 2) |
| 17 | Global Web Reduced Motion Rules | Comprehensive `@media (prefers-reduced-motion: reduce)` in `style.css` resetting durations, smooth-scroll, and suppressing infinite spin/ping/bounce | M3 | Survey (Spec Miner / Explorer 2) |
| 18 | Desktop Player Reduced Motion | Comprehensive `@media (prefers-reduced-motion: reduce)` in `player.html` disabling spinner rotation, window btn slides, and control animations | M3 | Survey (Explorer 3) |
| 19 | E2E Testing Infrastructure & Runner | Automated test runner verifying motion tokens, CSS variables, build status, and reduced-motion emulation | E2E Track | Original Request R1-R3 |
| 20 | E2E Tier 1-4 Test Suites | Comprehensive opaque-box test suites (Feature, Boundary, Pairwise, Real-world scenarios) | E2E Track | Project Pattern |
| 21 | Final Verification & Adversarial Hardening | Pass 100% E2E test suite and adversarial coverage hardening (Tier 5) | Final Milestone | Project Pattern |

---

## Milestones

| # | Name | Scope | Dependencies | Status |
|---|------|-------|-------------|--------|
| M1 | Web App MD3 Motion Tokens & Animation Standardization | Standardize CSS variables in `style.css`, Tailwind config, modal transitions, menus, cards, and GSAP | none | DONE (Gate PASS) |
| M2 | Desktop App & Player MD3 Motion Tokens & Overrides | Standardize `player.html` tokens, window controls compositor refactor, loading spinner, Artplayer overrides | none | DONE (Gate PASS) |
| M3 | 60fps Performance Optimization & Reduced Motion Support | Eliminate remaining reflows, optimize hover shadows, dampen ambient background, add universal reduced motion to Web & Player. Locked acceptance scope (4 E2E failures): F6.4 (AmbientBackground RAF throttle), C3.3 (AmbientBackground reduced-motion bypass), C1.1 (VideoPlayerModal artContainer mounting contract), W1.3 (App.vue `<Transition name="view">`) | M1, M2 | DONE (Gate PASS iteration 1 — 82/82 E2E, unanimous) |
| M-E2E | E2E Testing Track | Requirement-driven opaque-box test runner and Tiers 1-4 test cases; publish `TEST_READY.md` | none (runs in parallel) | DONE (`TEST_READY.md`) |
| M-Final | E2E Pass & Adversarial Hardening (Tier 5) | Pass 100% of E2E test suite across Tiers 1-4, followed by white-box Tier 5 adversarial hardening | M1, M2, M3, M-E2E | PLANNED |

---

## Interface Contracts

### 1. Motion CSS Custom Properties (`:root`)
Shared across `web/src/style.css` and `player.html`:
```css
:root {
  /* MD3 Easing Curves */
  --md-sys-motion-easing-emphasized: cubic-bezier(0.2, 0.0, 0.0, 1.0);
  --md-sys-motion-easing-emphasized-decelerate: cubic-bezier(0.05, 0.7, 0.1, 1.0);
  --md-sys-motion-easing-emphasized-accelerate: cubic-bezier(0.3, 0.0, 0.8, 0.15);
  --md-sys-motion-easing-standard: cubic-bezier(0.2, 0.0, 0.0, 1.0);
  --md-sys-motion-easing-standard-decelerate: cubic-bezier(0.0, 0.0, 0.2, 1.0);
  --md-sys-motion-easing-standard-accelerate: cubic-bezier(0.4, 0.0, 1.0, 1.0);
  --md-sys-motion-easing-linear: cubic-bezier(0.0, 0.0, 1.0, 1.0);

  /* MD3 Duration Ladder (16-Step Scale) */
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
  --md-sys-motion-duration-short: var(--md-sys-motion-duration-short4);
  --md-sys-motion-duration-medium: var(--md-sys-motion-duration-medium3);
  --md-sys-motion-duration-long: var(--md-sys-motion-duration-long2);
  --md-sys-motion-duration-extra-long: var(--md-sys-motion-duration-extra-long1);
}
```

### 2. Tailwind CSS Utilities Schema (`web/tailwind.config.js`)
```javascript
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
    }
  }
}
```

### 3. Modal & Containment Transition Contracts
- Modal backdrop: Enter `duration-medium-4` (400ms) with `opacity: 0 -> 1`. Exit `duration-short-4` (200ms) with `opacity: 1 -> 0`.
- Modal surface: Enter `duration-medium-4` (400ms) with `ease-md-emphasized-decelerate` (`scale(0.92) translateY(16px)` to `scale(1) translateY(0)`). Exit `duration-short-4` (200ms) with `ease-md-emphasized-accelerate` (`scale(1) translateY(0)` to `scale(0.95) translateY(12px)`).
- Drawer / Side sheet: Enter `duration-medium-4` (400ms) `ease-md-emphasized-decelerate` (`translateX(100%) -> 0`). Exit `duration-short-4` (200ms) `ease-md-emphasized-accelerate` (`0 -> translateX(100%)`).
- Popover / Menu: Enter `duration-medium-1` (250ms) `ease-md-emphasized-decelerate` (`scale(0.85) -> 1, opacity: 0 -> 1`). Exit `duration-short-3` (150ms) `ease-md-emphasized-accelerate` (`scale(1) -> 0.9, opacity: 1 -> 0`).

### 4. Reduced Motion Contract
```css
@media (prefers-reduced-motion: reduce) {
  *, *::before, *::after {
    animation-duration: 0.01ms !important;
    animation-iteration-count: 1 !important;
    transition-duration: 0.01ms !important;
    scroll-behavior: auto !important;
  }
  .view-enter, .animate-fade-in, .animate-scale-up, .md3-dialog-enter-active, .md3-dialog-leave-active {
    animation: none !important;
    transition-property: opacity !important;
    transition-duration: 150ms !important;
    transform: none !important;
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

## Code Layout

```
NekoStream-CLI/
├── package.json                          # Root scripts: build, test, check
├── player.html                           # Desktop frameless video player (M2, M3)
├── isolate.css                           # Webview ad-isolation stylesheet (M2)
├── web/
│   ├── package.json                      # Web build script: vite build
│   ├── tailwind.config.js                # Tailwind theme extensions (M1)
│   ├── src/
│   │   ├── style.css                     # Global styles, MD3 tokens, keyframes, reduced-motion (M1, M3)
│   │   ├── App.vue                       # Root layout & view transitions (M1, M3)
│   │   ├── lib/
│   │   │   ├── gsap.ts                   # GSAP helper motion curves (M1, M3)
│   │   │   └── reveal.ts                 # Scroll reveal directive (M1, M3)
│   │   └── components/
│   │       ├── TopAppBar.vue             # Header & dropdown menus (M1)
│   │       ├── NavigationRail.vue        # Nav rail & bottom bar (M1)
│   │       ├── HeroBillboard.vue         # Top billboard banner & indicators (M1, M3)
│   │       ├── AnimeCard.vue             # Poster cards & hover preview popover (M1, M3)
│   │       ├── AnimeRail.vue             # Card carousel rail (M1)
│   │       ├── DetailModal.vue           # Detail dialog modal (M1)
│   │       ├── GenrePickerModal.vue      # Genre explore modal (M1)
│   │       ├── LoginModal.vue            # User login dialog modal (M1)
│   │       ├── VideoPlayerModal.vue      # In-web player modal & drawer (M1, M3)
│   │       ├── ScheduleView.vue          # EPG guide (M1)
│   │       ├── FavoritesView.vue         # Favorites grid (M1)
│   │       ├── HistoryView.vue           # History grid (M1)
│   │       └── AmbientBackground.vue     # Mouse tracking ambient backdrop (M3)
├── tests/                                # E2E test suites created by E2E track
│   └── e2e/
│       ├── test-runner.mjs               # E2E test runner
│       ├── tier1-tokens.test.mjs         # Tier 1: MD3 tokens & styling verification
│       ├── tier2-boundaries.test.mjs     # Tier 2: Boundary & corner cases
│       ├── tier3-combinations.test.mjs   # Tier 3: Cross-feature combinations
│       └── tier4-workloads.test.mjs      # Tier 4: Real-world application scenarios
└── .agents/teamwork/                     # Agent coordination and metadata only
```
