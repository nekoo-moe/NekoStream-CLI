# Milestone 1 Handoff Report: Interactive Components & Micro-interactions

**Author**: teamwork_explorer_m1_3 (Explorer)  
**Target Audience**: Milestone 1 Implementers / Workers & Parent Orchestrator  
**Working Directory**: `c:\Users\heiznerd nguyen\Documents\NekoStream-CLI\.agents\teamwork\teamwork_explorer_m1_3\`  
**Target Files**:
- `web/src/components/TopAppBar.vue`
- `web/src/components/AnimeCard.vue`
- `web/src/components/HeroBillboard.vue`
- `web/src/lib/gsap.ts`

---

## 1. Observation

### 1.1 `web/src/components/TopAppBar.vue`
- **Provider Selector Popover (Lines 117–146)**:
  Currently rendered with bare conditional rendering without any Vue `<Transition>` element:
  ```html
  <div
    v-if="showProviderMenu"
    class="absolute right-0 mt-2 w-64 rounded-2xl bg-md-surface-container-high border border-md-outline-variant/40 p-2 shadow-elevation-4 flex flex-col gap-1 z-50 backdrop-blur-2xl"
  >
  ```
  The element appears abruptly in 0ms and unmounts in 0ms when dismissed. No `transform-origin` is set.
- **User Account Menu Popover (Lines 185–224)**:
  Currently rendered with bare conditional rendering:
  ```html
  <div
    v-if="showUserMenu && authStatus?.loggedIn"
    class="absolute right-0 mt-2 w-64 rounded-2xl bg-md-surface-container-high border border-md-outline-variant/40 p-2 shadow-elevation-4 flex flex-col gap-1 z-50 backdrop-blur-2xl animate-scale-up"
  >
  ```
  While `animate-scale-up` exists in `style.css` (`0.42s md3-scale-up`), it is an oversized modal dialog animation that scales from center (`scale(0.94) translateY(18px)`). When dismissed (`showUserMenu = false`), Vue destroys the DOM element instantly with 0ms exit transition.
- **Search Bar Container (Lines 76–83)**:
  ```html
  <div
    :class="[
      'flex items-center gap-3 px-4 py-2.5 rounded-full transition-all duration-200',
      isSearchFocused
        ? 'bg-md-surface-container-highest border border-md-primary shadow-elevation-2'
        : 'bg-md-surface-container-high border border-md-outline-variant/30 hover:bg-md-surface-container-highest'
    ]"
  >
  ```
  Uses `transition-all duration-200` without explicit MD3 easing curves. `transition-all` triggers unnecessary style recalculations.
- **Genre Chips & Trigger Chips (Lines 105, 155, 177, 243, 255, 279, 291)**:
  Chips consistently use unconstrained `transition-all duration-200` (e.g., `transition-all duration-200 cursor-pointer shrink-0 border select-none active:scale-95`). They lack explicit MD3 standard motion curves and proper state layer transitions.

### 1.2 `web/src/components/AnimeCard.vue`
- **Preview Popover Transition (Lines 330–341)**:
  ```css
  <style scoped>
  .preview-pop-enter-active,
  .preview-pop-leave-active {
    transition: all 0.22s cubic-bezier(0.16, 1, 0.3, 1);
  }

  .preview-pop-enter-from,
  .preview-pop-leave-to {
    opacity: 0;
    transform: scale(0.92);
  }
  </style>
  ```
  - Duration is `0.22s` (220ms), which does not adhere to MD3 duration tokens.
  - Curve is `cubic-bezier(0.16, 1, 0.3, 1)`, a legacy curve instead of MD3 Emphasized Decelerate / Accelerate.
  - The transition is completely symmetric: enter and leave share the exact same duration and easing, violating MD3 asymmetric motion design.
  - Animate property is `all` instead of compositor properties `opacity, transform`.
  - Preview card root (Line 253) contains `transition-all duration-200` directly on the root element, which interferes with Vue's transition lifecycle.
- **Poster Image Zoom (Lines 214–215)**:
  ```html
  <img
    :src="effectiveCover"
    :alt="anime.title"
    loading="lazy"
    class="w-full h-full object-cover transition-transform duration-500 ease-out group-hover:scale-105"
  />
  ```
  Uses generic `ease-out` rather than MD3 Emphasized (`cubic-bezier(0.2, 0, 0, 1)`).
- **Card Root Hover State (Line 197)**:
  ```html
  'relative cursor-pointer select-none rounded-2xl overflow-hidden bg-md-surface-container border border-md-outline-variant/30 transition-all duration-300 hover:scale-[1.03] hover:shadow-elevation-3 hover:border-md-primary/50 group'
  ```
  Uses unconstrained `transition-all duration-300` without MD3 easing.
- **Action Buttons (Lines 280, 289)**:
  - Play button: `transition-transform duration-200 hover:scale-110 active:scale-95` lacks MD3 easing curve.
  - Info button: `transition-all duration-200 hover:scale-105` lacks MD3 easing and lacks active press scale feedback.

### 1.3 `web/src/components/HeroBillboard.vue`
- **Cinematic Slide Transition & Ken Burns (Lines 169, 174)**:
  - Slide container: `class="absolute inset-0 transition-opacity duration-1000 ease-in-out pointer-events-none"` uses generic `ease-in-out`.
  - Ken Burns effect: `class="absolute inset-0 bg-cover bg-center transition-transform duration-[8000ms] ease-out"` uses generic `ease-out`.
- **Slide Indicator Pills (Line 282)**:
  `'h-2 rounded-full transition-all duration-500 cursor-pointer'` uses `transition-all duration-500` without MD3 easing.
- **Slide Text Cascade (Lines 308–340)**:
  ```css
  .hero-content-enter-active > * {
    transition:
      opacity 0.55s cubic-bezier(0.05, 0.7, 0.1, 1),
      transform 0.55s cubic-bezier(0.05, 0.7, 0.1, 1);
  }
  .hero-content-enter-active > *:nth-child(1) { transition-delay: 0ms; }
  .hero-content-enter-active > *:nth-child(2) { transition-delay: 70ms; }
  .hero-content-enter-active > *:nth-child(3) { transition-delay: 140ms; }
  .hero-content-enter-active > *:nth-child(4) { transition-delay: 210ms; }
  .hero-content-leave-active {
    transition: all 0.25s cubic-bezier(0.3, 0, 0.8, 0.15);
  }
  ```
  - Easing curves and durations are hardcoded rather than referencing CSS variable tokens (`--md-sys-motion-*`).
  - `.hero-content-leave-active` uses `transition: all`.
  - In reduced-motion `@media (prefers-reduced-motion: reduce)` (Lines 333–339), while `transform: none` is applied, `transition-delay` is NOT reset, causing children to still delay up to 210ms before appearing.

### 1.4 `web/src/lib/gsap.ts`
- **Legacy Easing Curves (Lines 4–5)**:
  ```typescript
  export const EASE_OUT = 'power3.out'
  export const EASE_IN_OUT = 'power3.inOut'
  ```
  Both are GreenSock legacy curves, not MD3 Emphasized or Standard curves.
- **Accessibility / Reduced Motion**:
  `animateCardHover`, `animateFadeIn`, and `animateRailSlide` execute GSAP tweens unconditionally with no check for `prefers-reduced-motion`. Users with vestibular motion sensitivities still experience card zooming, translation, and fast scrolling tracks.
- **CustomEase Availability**:
  Direct Node inspection confirmed `gsap/CustomEase` is installed in `web/node_modules/gsap/CustomEase.js` and successfully registers and evaluates cubic-bezier strings (`CustomEase.create('md3Emphasized', '0.2, 0, 0, 1')`).

---

## 2. Logic Chain

1. **TopAppBar Dropdown Popover Lifecycle**:
   - Material Design 3 specifies that menus and popovers originating from an anchor button should expand smoothly from that anchor point (`transform-origin: top right`).
   - Per MD3 Popover contract, the enter phase should decelerate smoothly over 250ms (`--md-sys-motion-duration-medium1`, `ease-md-emphasized-decelerate`) scaling from `0.85` to `1` with opacity `0 -> 1`.
   - The exit phase should accelerate cleanly over 150ms (`--md-sys-motion-duration-short3`, `ease-md-emphasized-accelerate`) scaling from `1` to `0.9` with opacity `1 -> 0`.
   - Wrapping both `showProviderMenu` and `showUserMenu` in `<Transition name="md3-menu">` satisfies the requirement for both entrance and exit lifecycles while removing jarring 0ms pops.
2. **TopAppBar Interactive Controls Optimization**:
   - Replacing `transition-all` with targeted CSS properties (`transition-[background-color,border-color,box-shadow]` on search input; `transition-[color,background-color,border-color,transform]` on chips) prevents redundant layout recalculations.
   - Adding `ease-md-standard` (`cubic-bezier(0.2, 0, 0, 1)`) provides natural tactile feedback.
3. **AnimeCard Hover Preview Asymmetry**:
   - The Netflix-style preview card is an elevated surface. In MD3, elevated surfaces entering view must use Emphasized Decelerate (`cubic-bezier(0.05, 0.7, 0.1, 1)`) with a duration of 250ms to give the impression of physical inertia slowing down as it reaches the foreground.
   - When closing on mouse leave, the surface must dismiss rapidly using Emphasized Accelerate (`cubic-bezier(0.3, 0, 0.8, 0.15)`) with a 150ms duration.
   - Restricting transitions strictly to `opacity` and `transform` guarantees 60fps compositor-only performance on both desktop and mobile web.
   - Removing conflicting `transition-all duration-200` from the card's root div ensures Vue's transition classes take full authority.
4. **HeroBillboard Rhythm & Accessibility**:
   - The 70ms stagger cascade (`0ms`, `70ms`, `140ms`, `210ms`) creates a refined cinematic entrance for headline, meta, and CTAs.
   - Binding the cascade to `var(--md-sys-motion-easing-emphasized-decelerate)` and `var(--md-sys-motion-duration-long3, 550ms)` harmonizes it with global theme tokens.
   - Explicitly overriding `transition-delay: 0ms !important;` in `@media (prefers-reduced-motion: reduce)` is necessary so users requesting reduced motion receive immediate content without delayed dead-time.
5. **GSAP Harmonization & Accessibility**:
   - By importing and registering `CustomEase` from `'gsap/CustomEase'`, all 6 canonical MD3 curves can be compiled directly into GSAP's ease registry.
   - Assigning `EASE_OUT = 'md3EmphasizedDecelerate'` and `EASE_IN_OUT = 'md3Emphasized'` retains backwards compatibility for existing imports while adopting MD3 curves.
   - Introducing an SSR-safe `isReducedMotion()` helper enables `animateCardHover`, `animateFadeIn`, and `animateRailSlide` to bypass motion tweens and apply immediate layout states when reduced motion is preferred.

---

## 3. Caveats

1. **Dependency on CSS Custom Properties**:
   Scoped CSS rules in Vue components reference `var(--md-sys-motion-*)`. Milestone 1 Worker must ensure Explorer M1-1's CSS tokens in `style.css` (or fallback values provided in the snippets below) are present on `:root`. Fallback values are explicitly included in all proposed CSS snippets to guarantee zero regressions even if tokens are loaded out of order.
2. **Tailwind Config Extensions**:
   Tailwind utility classes such as `ease-md-standard` and `duration-md-short-4` depend on Explorer M1-1's configuration in `web/tailwind.config.js`. Where standard Tailwind classes or explicit arbitrary classes (`ease-md-standard`, `duration-200`) are used, they fall back gracefully.
3. **Teleported Elements in AnimeCard**:
   `AnimeCard.vue` teleports the preview popover to `<body>`. Vue's `<Transition name="preview-pop">` works properly inside `<Teleport to="body">`, but the popup's positioning is calculated via `getBoundingClientRect()`. Transitioning `transform` (scale) does not affect bounding rect calculations on initial mount.

---

## 4. Conclusion & Actionable Code Recommendations

### 4.1 Changes to `web/src/components/TopAppBar.vue`

#### Rationale
- Wrap provider menu and user menu in `<Transition name="md3-menu">`.
- Apply `origin-top-right` to both popover elements.
- Remove obsolete `animate-scale-up` from user menu.
- Standardize search bar focus and filter chips to use targeted transitions and MD3 curves.

#### Proposed Code Replacement

##### Chunk 1: Provider Popover & User Menu Transition Wrappers
**File**: `web/src/components/TopAppBar.vue`  
**Target lines**: ~117–147 (Provider Menu) and ~184–225 (User Menu)

```html
<<<< BEFORE (Provider Menu, Line 117)
        <!-- Dropdown Menu -->
        <div
          v-if="showProviderMenu"
          class="absolute right-0 mt-2 w-64 rounded-2xl bg-md-surface-container-high border border-md-outline-variant/40 p-2 shadow-elevation-4 flex flex-col gap-1 z-50 backdrop-blur-2xl"
        >
==== AFTER
        <!-- Dropdown Menu -->
        <Transition name="md3-menu">
          <div
            v-if="showProviderMenu"
            class="absolute right-0 mt-2 w-64 origin-top-right rounded-2xl bg-md-surface-container-high border border-md-outline-variant/40 p-2 shadow-elevation-4 flex flex-col gap-1 z-50 backdrop-blur-2xl"
          >
            <!-- menu contents -->
          </div>
        </Transition>
>>>>
```

```html
<<<< BEFORE (User Menu, Line 185)
        <!-- User Dropdown Menu -->
        <div
          v-if="showUserMenu && authStatus?.loggedIn"
          class="absolute right-0 mt-2 w-64 rounded-2xl bg-md-surface-container-high border border-md-outline-variant/40 p-2 shadow-elevation-4 flex flex-col gap-1 z-50 backdrop-blur-2xl animate-scale-up"
        >
==== AFTER
        <!-- User Dropdown Menu -->
        <Transition name="md3-menu">
          <div
            v-if="showUserMenu && authStatus?.loggedIn"
            class="absolute right-0 mt-2 w-64 origin-top-right rounded-2xl bg-md-surface-container-high border border-md-outline-variant/40 p-2 shadow-elevation-4 flex flex-col gap-1 z-50 backdrop-blur-2xl"
          >
            <!-- menu contents -->
          </div>
        </Transition>
>>>>
```

##### Chunk 2: Search Bar Focus & Chips Motion Standardization
**File**: `web/src/components/TopAppBar.vue`  
**Target lines**: Lines 76–83 (Search bar), 105, 155, 177 (Chips), 243, 255, 279, 291 (Genre chips)

```html
<<<< BEFORE (Search Bar, Line 78)
        :class="[
          'flex items-center gap-3 px-4 py-2.5 rounded-full transition-all duration-200',
          isSearchFocused
            ? 'bg-md-surface-container-highest border border-md-primary shadow-elevation-2'
            : 'bg-md-surface-container-high border border-md-outline-variant/30 hover:bg-md-surface-container-highest'
        ]"
==== AFTER
        :class="[
          'flex items-center gap-3 px-4 py-2.5 rounded-full transition-[background-color,border-color,box-shadow] duration-200 ease-md-standard',
          isSearchFocused
            ? 'bg-md-surface-container-highest border border-md-primary shadow-elevation-2'
            : 'bg-md-surface-container-high border border-md-outline-variant/30 hover:bg-md-surface-container-highest'
        ]"
>>>>
```

For genre chips (Lines 243, 255, 279, 291):  
Replace `'transition-all duration-200 ... active:scale-95'` with:  
`'transition-[color,background-color,border-color,transform] duration-200 ease-md-standard ... active:scale-95'`

##### Chunk 3: Scoped Styles for `md3-menu` in `TopAppBar.vue`
Add at bottom of `web/src/components/TopAppBar.vue`:
```vue
<style scoped>
/* MD3 Popover / Menu Enter & Exit Transitions */
.md3-menu-enter-active {
  transition:
    opacity 250ms var(--md-sys-motion-easing-emphasized-decelerate, cubic-bezier(0.05, 0.7, 0.1, 1)),
    transform 250ms var(--md-sys-motion-easing-emphasized-decelerate, cubic-bezier(0.05, 0.7, 0.1, 1));
  transform-origin: top right;
}

.md3-menu-leave-active {
  transition:
    opacity 150ms var(--md-sys-motion-easing-emphasized-accelerate, cubic-bezier(0.3, 0, 0.8, 0.15)),
    transform 150ms var(--md-sys-motion-easing-emphasized-accelerate, cubic-bezier(0.3, 0, 0.8, 0.15));
  transform-origin: top right;
}

.md3-menu-enter-from {
  opacity: 0;
  transform: scale(0.85);
}

.md3-menu-leave-to {
  opacity: 0;
  transform: scale(0.9);
}

@media (prefers-reduced-motion: reduce) {
  .md3-menu-enter-active,
  .md3-menu-leave-active {
    transition: opacity 150ms linear !important;
    transform: none !important;
  }
  .md3-menu-enter-from,
  .md3-menu-leave-to {
    opacity: 0 !important;
    transform: none !important;
  }
}
</style>
```

---

### 4.2 Changes to `web/src/components/AnimeCard.vue`

#### Rationale
- Convert `.preview-pop-*` from symmetric 220ms `cubic-bezier(0.16, 1, 0.3, 1)` to MD3 Emphasized Decelerate (250ms enter) and Emphasized Accelerate (150ms exit).
- Eliminate conflicting `transition-all duration-200` on the preview card root element.
- Standardize cover poster zoom with `transition-transform duration-500 ease-md-emphasized`.
- Upgrade action button micro-interactions with MD3 easing and press states.

#### Proposed Code Replacement

##### Chunk 1: Scoped Styles Refactoring
**File**: `web/src/components/AnimeCard.vue`  
**Target lines**: Lines 330–341

```css
<<<< BEFORE (Lines 330-341)
<style scoped>
.preview-pop-enter-active,
.preview-pop-leave-active {
  transition: all 0.22s cubic-bezier(0.16, 1, 0.3, 1);
}

.preview-pop-enter-from,
.preview-pop-leave-to {
  opacity: 0;
  transform: scale(0.92);
}
</style>
==== AFTER
<style scoped>
.preview-pop-enter-active {
  transition:
    opacity 250ms var(--md-sys-motion-easing-emphasized-decelerate, cubic-bezier(0.05, 0.7, 0.1, 1)),
    transform 250ms var(--md-sys-motion-easing-emphasized-decelerate, cubic-bezier(0.05, 0.7, 0.1, 1));
}

.preview-pop-leave-active {
  transition:
    opacity 150ms var(--md-sys-motion-easing-emphasized-accelerate, cubic-bezier(0.3, 0, 0.8, 0.15)),
    transform 150ms var(--md-sys-motion-easing-emphasized-accelerate, cubic-bezier(0.3, 0, 0.8, 0.15));
}

.preview-pop-enter-from {
  opacity: 0;
  transform: scale(0.85);
}

.preview-pop-leave-to {
  opacity: 0;
  transform: scale(0.9);
}

@media (prefers-reduced-motion: reduce) {
  .preview-pop-enter-active,
  .preview-pop-leave-active {
    transition: opacity 150ms linear !important;
    transform: none !important;
  }
  .preview-pop-enter-from,
  .preview-pop-leave-to {
    opacity: 0 !important;
    transform: none !important;
  }
}
</style>
>>>>
```

##### Chunk 2: Preview Root, Poster Zoom & Buttons
**File**: `web/src/components/AnimeCard.vue`

1. **Card Container (Line 197)**:
```html
<<<< BEFORE
'relative cursor-pointer select-none rounded-2xl overflow-hidden bg-md-surface-container border border-md-outline-variant/30 transition-all duration-300 hover:scale-[1.03] hover:shadow-elevation-3 hover:border-md-primary/50 group'
==== AFTER
'relative cursor-pointer select-none rounded-2xl overflow-hidden bg-md-surface-container border border-md-outline-variant/30 transition-[transform,border-color,box-shadow] duration-300 ease-md-emphasized hover:scale-[1.03] hover:shadow-elevation-3 hover:border-md-primary/50 group'
>>>>
```

2. **Poster Image (Line 214)**:
```html
<<<< BEFORE
class="w-full h-full object-cover transition-transform duration-500 ease-out group-hover:scale-105"
==== AFTER
class="w-full h-full object-cover transition-transform duration-500 ease-md-emphasized group-hover:scale-105"
>>>>
```

3. **Preview Popover Root Div (Line 253)**:
```html
<<<< BEFORE
class="fixed z-[999] rounded-2xl overflow-hidden bg-md-surface-container-high border border-md-outline-variant/60 shadow-elevation-5 cursor-pointer transition-all duration-200 select-none flex flex-col justify-between"
==== AFTER
class="fixed z-[999] rounded-2xl overflow-hidden bg-md-surface-container-high border border-md-outline-variant/60 shadow-elevation-5 cursor-pointer select-none flex flex-col justify-between"
>>>>
```

4. **Action Buttons (Lines 280, 289)**:
```html
<<<< BEFORE (Play Button)
class="w-10 h-10 rounded-full bg-md-primary text-md-on-primary flex items-center justify-center shadow-elevation-3 transition-transform duration-200 hover:scale-110 active:scale-95 cursor-pointer"
==== AFTER
class="w-10 h-10 rounded-full bg-md-primary text-md-on-primary flex items-center justify-center shadow-elevation-3 transition-[transform,box-shadow] duration-200 ease-md-emphasized hover:scale-110 active:scale-95 hover:shadow-elevation-4 cursor-pointer"
>>>>
```
```html
<<<< BEFORE (Info Button)
class="w-9 h-9 rounded-full bg-md-surface-container-highest border border-md-outline-variant/40 text-md-on-surface flex items-center justify-center hover:bg-md-primary hover:text-md-on-primary transition-all duration-200 hover:scale-105 cursor-pointer"
==== AFTER
class="w-9 h-9 rounded-full bg-md-surface-container-highest border border-md-outline-variant/40 text-md-on-surface flex items-center justify-center hover:bg-md-primary hover:text-md-on-primary transition-[background-color,color,border-color,transform] duration-200 ease-md-standard hover:scale-105 active:scale-95 cursor-pointer"
>>>>
```

---

### 4.3 Changes to `web/src/components/HeroBillboard.vue`

#### Rationale
- Replace arbitrary transitions on slide containers and Ken Burns with MD3 standard tokens.
- Refactor slide text cascade CSS to use MD3 tokens.
- Add `transition-delay: 0ms !important;` in reduced motion query to prevent delayed staggered appearance when motion is reduced.

#### Proposed Code Replacement

##### Chunk 1: Scoped Styles Refactoring
**File**: `web/src/components/HeroBillboard.vue`  
**Target lines**: Lines 308–340

```css
<<<< BEFORE (Lines 308-340)
<style scoped>
/* Slide text cascade: each line enters on its own beat (MD3 emphasized decel). */
.hero-content-enter-active {
  transition: none;
}
.hero-content-enter-active > * {
  transition:
    opacity 0.55s cubic-bezier(0.05, 0.7, 0.1, 1),
    transform 0.55s cubic-bezier(0.05, 0.7, 0.1, 1);
}
.hero-content-enter-active > *:nth-child(1) { transition-delay: 0ms; }
.hero-content-enter-active > *:nth-child(2) { transition-delay: 70ms; }
.hero-content-enter-active > *:nth-child(3) { transition-delay: 140ms; }
.hero-content-enter-active > *:nth-child(4) { transition-delay: 210ms; }
.hero-content-leave-active {
  transition: all 0.25s cubic-bezier(0.3, 0, 0.8, 0.15);
}
.hero-content-enter-from > * {
  opacity: 0;
  transform: translateY(26px);
}
.hero-content-enter-from > *:nth-child(2) { transform: translateY(34px); }
.hero-content-leave-to {
  opacity: 0;
  transform: translateY(-12px);
}
@media (prefers-reduced-motion: reduce) {
  .hero-content-enter-active > *,
  .hero-content-leave-active {
    transition: opacity 0.2s ease;
    transform: none;
  }
}
</style>
==== AFTER
<style scoped>
/* Slide text cascade: each line enters on its own beat (MD3 emphasized decel). */
.hero-content-enter-active {
  transition: none;
}
.hero-content-enter-active > * {
  transition:
    opacity var(--md-sys-motion-duration-long3, 550ms) var(--md-sys-motion-easing-emphasized-decelerate, cubic-bezier(0.05, 0.7, 0.1, 1)),
    transform var(--md-sys-motion-duration-long3, 550ms) var(--md-sys-motion-easing-emphasized-decelerate, cubic-bezier(0.05, 0.7, 0.1, 1));
}
.hero-content-enter-active > *:nth-child(1) { transition-delay: 0ms; }
.hero-content-enter-active > *:nth-child(2) { transition-delay: 70ms; }
.hero-content-enter-active > *:nth-child(3) { transition-delay: 140ms; }
.hero-content-enter-active > *:nth-child(4) { transition-delay: 210ms; }

.hero-content-leave-active {
  transition:
    opacity var(--md-sys-motion-duration-medium1, 250ms) var(--md-sys-motion-easing-emphasized-accelerate, cubic-bezier(0.3, 0, 0.8, 0.15)),
    transform var(--md-sys-motion-duration-medium1, 250ms) var(--md-sys-motion-easing-emphasized-accelerate, cubic-bezier(0.3, 0, 0.8, 0.15));
}
.hero-content-enter-from > * {
  opacity: 0;
  transform: translateY(26px);
}
.hero-content-enter-from > *:nth-child(2) { transform: translateY(34px); }
.hero-content-leave-to {
  opacity: 0;
  transform: translateY(-12px);
}

@media (prefers-reduced-motion: reduce) {
  .hero-content-enter-active > *,
  .hero-content-leave-active {
    transition: opacity 150ms linear !important;
    transform: none !important;
    transition-delay: 0ms !important;
  }
  .hero-content-enter-from > *,
  .hero-content-leave-to {
    opacity: 0 !important;
    transform: none !important;
  }
}
</style>
>>>>
```

##### Chunk 2: Slide and Controls Standardization
**File**: `web/src/components/HeroBillboard.vue`
- Line 169: Replace `transition-opacity duration-1000 ease-in-out` with `transition-opacity duration-1000 ease-md-standard`.
- Line 174: Replace `transition-transform duration-[8000ms] ease-out` with `transition-transform duration-[8000ms] ease-md-standard-decelerate`.
- Line 246 (Play Button): Replace `transition-all duration-200 hover:scale-105 active:scale-95 shadow-elevation-2 cursor-pointer` with `transition-[transform,box-shadow] duration-200 ease-md-emphasized hover:scale-105 active:scale-95 shadow-elevation-2 hover:shadow-elevation-3 cursor-pointer`.
- Line 255 (Detail Button): Replace `transition-all duration-200 hover:scale-105 active:scale-95 backdrop-blur-md shadow-elevation-1 cursor-pointer` with `transition-[transform,background-color,border-color,box-shadow] duration-200 ease-md-emphasized hover:scale-105 active:scale-95 backdrop-blur-md shadow-elevation-1 hover:shadow-elevation-2 cursor-pointer`.
- Line 282 (Indicator Pills): Replace `transition-all duration-500` with `transition-[width,background-color,box-shadow] duration-500 ease-md-emphasized`.
- Lines 269, 294 (Chevron buttons): Replace `transition-all duration-200` with `transition-[opacity,transform,background-color,color] duration-200 ease-md-standard hover:scale-105 active:scale-95`.

---

### 4.4 Changes to `web/src/lib/gsap.ts`

#### Rationale
- Import `CustomEase` and register the 6 MD3 canonical curves.
- Update `EASE_OUT` to `'md3EmphasizedDecelerate'` and `EASE_IN_OUT` to `'md3Emphasized'`.
- Implement SSR-safe `isReducedMotion()` check.
- Bypass animations or apply zero-duration transforms when `prefers-reduced-motion` is active.

#### Proposed Full File Replacement for `web/src/lib/gsap.ts`

```typescript
import gsap from 'gsap'
import { CustomEase } from 'gsap/CustomEase'

// Register CustomEase plugin unconditionally (safe in Node.js and browser)
gsap.registerPlugin(CustomEase)

// MD3 Canonical Easing Curves registered with CustomEase
export const MD3_EMPHASIZED = CustomEase.create('md3Emphasized', '0.2, 0.0, 0.0, 1.0')
export const MD3_EMPHASIZED_DECELERATE = CustomEase.create('md3EmphasizedDecelerate', '0.05, 0.7, 0.1, 1.0')
export const MD3_EMPHASIZED_ACCELERATE = CustomEase.create('md3EmphasizedAccelerate', '0.3, 0.0, 0.8, 0.15')
export const MD3_STANDARD = CustomEase.create('md3Standard', '0.2, 0.0, 0.0, 1.0')
export const MD3_STANDARD_DECELERATE = CustomEase.create('md3StandardDecelerate', '0.0, 0.0, 0.2, 1.0')
export const MD3_STANDARD_ACCELERATE = CustomEase.create('md3StandardAccelerate', '0.4, 0.0, 1.0, 1.0')

// Harmonized Easing Constants (MD3 aliases)
export const EASE_OUT = 'md3EmphasizedDecelerate'
export const EASE_IN_OUT = 'md3Emphasized'

/**
 * SSR-safe utility to check if the user prefers reduced motion.
 */
export function isReducedMotion(): boolean {
  if (typeof window === 'undefined' || typeof window.matchMedia !== 'function') return false
  return window.matchMedia('(prefers-reduced-motion: reduce)').matches
}

export function animateCardHover(element: HTMLElement, isHovering: boolean) {
  if (isReducedMotion()) {
    gsap.set(element, {
      scale: 1,
      y: 0,
      boxShadow: isHovering
        ? '0 20px 30px -10px rgba(0, 0, 0, 0.7), 0 0 25px -5px rgba(255, 92, 147, 0.25)'
        : '0 4px 6px -1px rgba(0, 0, 0, 0.1)',
    })
    return
  }

  gsap.to(element, {
    scale: isHovering ? 1.06 : 1,
    y: isHovering ? -6 : 0,
    duration: 0.35,
    ease: EASE_OUT,
    boxShadow: isHovering
      ? '0 20px 30px -10px rgba(0, 0, 0, 0.7), 0 0 25px -5px rgba(255, 92, 147, 0.25)'
      : '0 4px 6px -1px rgba(0, 0, 0, 0.1)',
  })
}

export function animateFadeIn(element: HTMLElement | null, delay = 0) {
  if (!element) return
  if (isReducedMotion()) {
    gsap.set(element, { opacity: 1, y: 0 })
    return
  }

  gsap.fromTo(
    element,
    { opacity: 0, y: 16 },
    { opacity: 1, y: 0, duration: 0.5, delay, ease: EASE_OUT }
  )
}

export function animateRailSlide(container: HTMLElement, direction: 'left' | 'right') {
  const scrollAmount = container.clientWidth * 0.75
  const target = direction === 'left' ? container.scrollLeft - scrollAmount : container.scrollLeft + scrollAmount

  if (isReducedMotion()) {
    container.scrollLeft = target
    return
  }

  gsap.to(container, {
    scrollLeft: target,
    duration: 0.6,
    ease: EASE_OUT,
  })
}

export { gsap }
```

---

## 5. Verification Method

### 5.1 Static Verification
1. **TypeScript Type Check**:
   ```powershell
   cd "c:\Users\heiznerd nguyen\Documents\NekoStream-CLI\web"
   npx vue-tsc --noEmit
   ```
   *Expected outcome*: Exits with code 0. No type errors on `CustomEase` or component imports.

2. **Web Production Build**:
   ```powershell
   cd "c:\Users\heiznerd nguyen\Documents\NekoStream-CLI\web"
   npm run build
   ```
   *Expected outcome*: Vite compiles all Vue components, scoped CSS, and assets into `web/dist` with 0 errors.

3. **Root Build Check**:
   ```powershell
   cd "c:\Users\heiznerd nguyen\Documents\NekoStream-CLI"
   npm run build
   ```
   *Expected outcome*: Exits with code 0.

### 5.2 Dynamic & Runtime Verification
1. **TopAppBar Dropdown Popover Interaction**:
   - Click the provider chip (`Server` icon). Confirm popover scales smoothly outward from `top right` (250ms). Click another provider or click outside; confirm smooth rapid contraction to `top right` (150ms).
   - Click the user chip (AVS account). Confirm identical 250ms enter / 150ms exit motion. Verify no jarring 0ms disappearance.
2. **AnimeCard Hover Preview**:
   - Hover over an anime card. Wait 280ms hover threshold. Confirm preview modal zooms and fades smoothly into place over 250ms (`ease-md-emphasized-decelerate`).
   - Move mouse out of preview. Confirm preview collapses smoothly in 150ms (`ease-md-emphasized-accelerate`).
3. **HeroBillboard Text Cascade & Carousel**:
   - Observe billboard auto-slide change or click next chevron.
   - Confirm metadata row, title, synopsis, and CTAs stagger into place with 70ms intervals (`0ms`, `70ms`, `140ms`, `210ms`).
4. **Accessibility / Reduced Motion Emulation**:
   - In Chrome DevTools: open Command Menu (`Ctrl+Shift+P`) -> Run `Emulate CSS prefers-reduced-motion: reduce`.
   - Inspect TopAppBar dropdowns and AnimeCard preview: confirm instant/simple opacity fade with `transform: none` and no scale.
   - Inspect HeroBillboard text: confirm zero stagger delay (`transition-delay: 0ms`) and instant fade-in without Y translation.
   - In Console, invoke `import('../lib/gsap').then(m => m.animateRailSlide(document.querySelector('.no-scrollbar'), 'right'))`: confirm instant scroll position jump with 0ms tween.

### 5.3 Invalidation Conditions
- Any component fails to build under `vite build` or `vue-tsc`.
- Popover or preview modal displays keyframe animation artifacts or sudden 0ms cutoff when unmounted.
- `gsap.ts` throws `Cannot find module 'gsap/CustomEase'` in browser runtime.
- Elements continue staggering or scaling when `prefers-reduced-motion: reduce` is active.
