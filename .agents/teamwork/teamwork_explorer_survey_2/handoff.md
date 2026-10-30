# Web App Animation, Transition, & Micro-Interaction Survey Report

**Explorer**: teamwork_explorer_survey_2 (Web App Animation Explorer)  
**Date**: 2026-10-30  
**Target Scope**: `web/` (Vue 3 + TypeScript + Vite + Tailwind CSS)

---

## 1. Observation

### 1.1 Styling Architecture & File Inventory in `web/`
The web application is built on **Vue 3 (Composition API, `<script setup>`) + Vite 6 + Tailwind CSS 3.4.17 + PostCSS + GSAP 3.12.7**.

| File Path | Role & Content |
|---|---|
| `web/src/style.css` | Global styling, MD3 CSS custom property definitions, custom keyframes (`md3-shimmer`, `md3-fade-slide-up`, `md3-fade-in`, `md3-scale-up`), utility animation classes, focus rings, and partial `@media (prefers-reduced-motion)` block. |
| `web/tailwind.config.js` | Tailwind theme extensions: colors (`md-surface`, `md-primary`, `md-secondary`, etc.), border radii (`md-xs` to `md-full`), typography, and elevation box shadows (`elevation-1` to `elevation-5`). **Completely lacks motion easing and duration tokens.** |
| `web/src/lib/gsap.ts` | GSAP helper module declaring custom curves `EASE_OUT = 'power3.out'`, `EASE_IN_OUT = 'power3.inOut'` and imperative animations (`animateCardHover`, `animateFadeIn`, `animateRailSlide`). |
| `web/src/lib/reveal.ts` | Custom Vue directive `v-reveal` using `IntersectionObserver` to trigger `.revealed` on scroll. Contains a JS check for `prefers-reduced-motion`. |
| `web/src/App.vue` | Root application layout with tab router (`home`, `trending`, `latest`, `schedule`, `favorites`, `history`), search mode, pagination, and modal coordinators. |
| `web/src/components/AmbientBackground.vue` | Ambient backdrop with two large blurred blooms (`blur-[150px]`) listening to mousemove events and applying continuous 700ms `transition-transform`. |
| `web/src/components/AnimeCard.vue` | Poster card component with zoom hover, Netflix-style hover preview popover with `<style scoped>` `.preview-pop-*` transition. |
| `web/src/components/AnimeRail.vue` | Horizontal scroll rail with smooth scrolling chevron buttons and card layout. |
| `web/src/components/ContinueWatchingRail.vue` | Landscape resume watching rail with play action buttons. |
| `web/src/components/DetailModal.vue` | Full detail dialog modal with episode picker grid, server list, and metadata display. |
| `web/src/components/FavoritesView.vue` | Synced AnimeVietsub favorites bookcase with sort tabs, search bar, skeleton loading, and card grid. |
| `web/src/components/Footer.vue` | Application footer with quick navigation links, smooth-scroll to top, and disclaimer. |
| `web/src/components/GenrePickerModal.vue` | Modal dialog for exploring 35+ anime genres with search input and category chips. |
| `web/src/components/HeroBillboard.vue` | Netflix-style top hero banner with cross-fading slides, Ken Burns 8-second zoom, cascade enter text transition (`hero-content-*`). |
| `web/src/components/HistoryView.vue` | Viewing history grid with resume episode quick buttons and pagination. |
| `web/src/components/LoginModal.vue` | Interactive browser login and cookie paste dialog modal with tab switcher and loading states. |
| `web/src/components/NavigationRail.vue` | Fixed 80px left navigation rail for desktop and fixed 64px bottom bar for mobile (<768px). |
| `web/src/components/ProviderWarning.vue` | Advisory toast/banner for deprecated providers (Anime47, AnimeHay). |
| `web/src/components/ScheduleView.vue` | Interactive EPG TV Guide grid (24h+ horizontal timeline) with drag-to-scroll pan and alternative daily card view. |
| `web/src/components/TopAppBar.vue` | Cinema-glass header with search bar, provider popover menu, user account menu, and featured genre chips. |
| `web/src/components/VideoPlayerModal.vue` | Fullscreen Artplayer HLS / Iframe video playback overlay, top auto-hiding controls, side sheet episode drawer, and autoplay next countdown. |

---

### 1.2 Existing Motion Tokens, Curves, and Durations

#### A. CSS Custom Properties in `web/src/style.css` (lines 44–51)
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
*Missing MD3 standard tokens*:
- `--md-sys-motion-easing-standard-decelerate: cubic-bezier(0, 0, 0, 1)`
- `--md-sys-motion-easing-standard-accelerate: cubic-bezier(0.3, 0, 1, 1)`
- Granular duration tokens (`50ms`, `100ms`, `150ms`, `250ms`, `300ms`, `400ms`).

#### B. CSS `@keyframes` in `web/src/style.css`
1. `md3-shimmer` (lines 154–161):
   - 0% to 100% `background-position` shift (`-200% 0` to `200% 0`).
   - Used by `.skeleton-shimmer`: `animation: md3-shimmer 1.8s infinite ease-in-out`.
2. `md3-fade-slide-up` (lines 176–185):
   - From `opacity: 0; transform: translateY(18px)` to `opacity: 1; transform: translateY(0)`.
   - Used by `.view-enter`: `animation: md3-fade-slide-up 0.4s var(--md-sys-motion-easing-emphasized-decelerate) both`.
   - Used by `.stagger-reveal > *`: `animation: md3-fade-slide-up 0.45s var(--md-sys-motion-easing-emphasized-decelerate) both; animation-delay: calc(min(var(--stagger-i, 0), 12) * 40ms)`.
3. `md3-fade-in` (lines 187–194):
   - From `opacity: 0` to `opacity: 1`.
   - Used by `.animate-fade-in`: `animation: md3-fade-in 0.3s var(--md-sys-motion-easing-emphasized-decelerate) both`.
4. `md3-scale-up` (lines 196–205):
   - From `opacity: 0; transform: scale(0.94) translateY(18px)` to `opacity: 1; transform: scale(1) translateY(0)`.
   - Used by `.animate-scale-up`: `animation: md3-scale-up 0.42s var(--md-sys-motion-easing-emphasized-decelerate) both`.

#### C. Scoped CSS Transitions in `.vue` Files
1. **`AnimeCard.vue` (lines 330–341)**:
   ```css
   .preview-pop-enter-active,
   .preview-pop-leave-active {
     transition: all 0.22s cubic-bezier(0.16, 1, 0.3, 1);
   }
   .preview-pop-enter-from,
   .preview-pop-leave-to {
     opacity: 0;
     transform: scale(0.92);
   }
   ```
   *Issue*: Uses arbitrary non-MD3 cubic-bezier `(0.16, 1, 0.3, 1)` and non-standard duration `0.22s`. Enter and exit curves are identical instead of asymmetric (decelerate enter / accelerate exit).
2. **`HeroBillboard.vue` (lines 307–340)**:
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
   *Status*: Applies MD3 Emphasized Decelerate enter and Emphasized Accelerate exit. Duration (550ms enter, 250ms exit) slightly deviates from the standard 500ms/200ms scale.
3. **`VideoPlayerModal.vue` (lines 551–576)**:
   ```css
   .auto-next-enter-active {
     transition: all 0.4s cubic-bezier(0.05, 0.7, 0.1, 1);
   }
   .auto-next-leave-active {
     transition: all 0.2s cubic-bezier(0.3, 0, 0.8, 0.15);
   }
   .drawer-enter-active {
     transition: all 0.35s cubic-bezier(0.05, 0.7, 0.1, 1);
   }
   .drawer-leave-active {
     transition: all 0.2s cubic-bezier(0.3, 0, 0.8, 0.15);
   }
   ```
   *Status*: Proper MD3 Emphasized Decelerate/Accelerate easing, but uses `transition: all` instead of `transition: transform, opacity`.

#### D. GSAP Motion in `web/src/lib/gsap.ts`
- Line 4: `export const EASE_OUT = 'power3.out'` (equivalent to `cubic-bezier(0.215, 0.61, 0.355, 1)`)
- Line 5: `export const EASE_IN_OUT = 'power3.inOut'`
- Line 11: `animateCardHover`: `duration: 0.35, ease: EASE_OUT, scale: 1.06, y: -6, boxShadow: ...`
- Line 24: `animateFadeIn`: `duration: 0.5, delay, ease: EASE_OUT, opacity: 1, y: 0`
- Line 33: `animateRailSlide`: `duration: 0.6, ease: EASE_OUT, scrollLeft: target`
- *Observation*: None of these match MD3 standard or emphasized curves, and there is no reduced motion fallback.

---

### 1.3 Interactive UI Elements Catalog

| Element Category | Component & File Location | Current Transition/Animation Classes | Observed Issue |
|---|---|---|---|
| **Primary Buttons** | `HeroBillboard.vue:246` ("Xem ngay")<br>`DetailModal.vue:346` ("Phát ngay")<br>`FavoritesView.vue:98` ("Đăng nhập")<br>`LoginModal.vue:161, 194`<br>`ScheduleView.vue:614`<br>`VideoPlayerModal.vue:475` | `transition-all duration-200 hover:scale-105 active:scale-95 shadow-elevation-2` | Uses `transition-all` with default Tailwind easing (`ease-out`). Lacks MD3 state-layer micro-interactions. |
| **Outlined / Tonal Buttons** | `HeroBillboard.vue:255` ("Chi tiết")<br>`DetailModal.vue:95` ("Quay lại")<br>`ScheduleView.vue:623` ("Chi tiết") | `transition-all duration-200 hover:scale-105 active:scale-95` | Uses `transition-all`. |
| **Icon Buttons** | `DetailModal.vue:104` (Close)<br>`GenrePickerModal.vue:90` (Close)<br>`LoginModal.vue:111` (Close)<br>`VideoPlayerModal.vue:307` (Back), `412` (Close)<br>`AnimeCard.vue:280` (Play), `289` (Info) | `transition-all duration-200 hover:scale-105 active:scale-95` / `transition-colors` | Discrepant transitions: some use `transition-all`, others `transition-colors`, others `transition-transform`. |
| **Carousel / Rail Nav Chevrons** | `AnimeRail.vue:50, 76`<br>`HeroBillboard.vue:269, 294` | `opacity-0 group-hover:opacity-100 transition-all duration-200 shadow-elevation-3 backdrop-blur-md` | Uses `transition-all` instead of `transition-opacity`. |
| **Filter Chips / Segments** | `TopAppBar.vue:243, 255, 279, 291` (Genres)<br>`GenrePickerModal.vue:119` (Categories), `142` (Genre pills)<br>`ScheduleView.vue:461, 473` (View mode), `828` (Day chips)<br>`LoginModal.vue:122, 135` (Tabs) | `transition-all duration-200 active:scale-95 border` | Default Tailwind easing; lacks MD3 standard decelerate. |
| **Search Bars & Inputs** | `TopAppBar.vue:78`<br>`FavoritesView.vue:139`<br>`GenrePickerModal.vue:100`<br>`DetailModal.vue:245` | `transition-all duration-200` on wrapper with `focus-within:border-md-primary` | `transition-all` used for container border and shadow; inputs have default browser focus rings overridden in `style.css:260` with `:focus-visible`. |
| **Modals & Dialogs** | `DetailModal.vue:84, 88`<br>`GenrePickerModal.vue:64, 70`<br>`LoginModal.vue:85, 89`<br>`VideoPlayerModal.vue:269, 272` | Backdrop: `animate-fade-in`<br>Content: `animate-scale-up` / `animate-scale-in` | **All 4 modals lack Vue `<Transition>` wrappers.** When closed (`v-if` set to false), they vanish abruptly without exit animation. `GenrePickerModal.vue:70` references non-existent `animate-scale-in`. |
| **Drawers & Side Sheets** | `VideoPlayerModal.vue:500` (Episode Drawer) | `<Transition name="drawer">` with `transition: all 0.35s / 0.2s` | Smooth slide-X, but uses `transition: all` instead of `transition: transform`. |
| **Dropdown Menus & Popovers** | `TopAppBar.vue:118` (Provider menu)<br>`TopAppBar.vue:187` (User account menu)<br>`NavigationRail.vue:196` (Provider popover)<br>`VideoPlayerModal.vue:380` (Server menu) | `v-if="showMenu"` with NO transition, or `hidden group-hover:flex` (abrupt pop). `TopAppBar.vue:187` has `animate-scale-up` but no `<Transition>` wrapper. | Popups appear/disappear abruptly with zero enter/exit easing. |
| **Hover Cards & List Items** | `AnimeCard.vue:197, 214`<br>`ContinueWatchingRail.vue:33`<br>`FavoritesView.vue:216, 224`<br>`HistoryView.vue:157, 169`<br>`ScheduleView.vue:783` | `transition-all duration-300 hover:scale-[1.03] hover:shadow-elevation-3 hover:border-md-primary/50` + `transition-transform duration-500 ease-out group-hover:scale-105` on image | Dual transitions (`transition-all` on card, `transition-transform` on image) with default Tailwind easing. |
| **Hover Preview Popover** | `AnimeCard.vue:253` | `<Transition name="preview-pop">` + `transition-all duration-200` on card container | Animated inline `top`, `left`, `width`, `minHeight` via `transition-all` triggers layout thrashing. |
| **Loading Skeletons** | `style.css:163` (`.skeleton-shimmer`)<br>`App.vue:525, 823, 837`<br>`DetailModal.vue:257`<br>`ScheduleView.vue:590, 634` | `.skeleton-shimmer`: `animation: md3-shimmer 1.8s infinite ease-in-out`<br>Tailwind `animate-pulse` | Tailwind `animate-pulse` is not disabled under prefers-reduced-motion. |
| **Spinners & Live Indicators** | `FavoritesView.vue:132`, `HistoryView.vue:99`, `LoginModal.vue:163` (`animate-spin`)<br>`ScheduleView.vue:428` (`animate-pulse`)<br>`TopAppBar.vue:111` (`animate-ping`)<br>`VideoPlayerModal.vue:292` (`animate-bounce`) | Tailwind `animate-spin`, `animate-pulse`, `animate-ping`, `animate-bounce` | Continuous motion animations not suppressed by reduced motion queries. |
| **View / Page Transitions** | `App.vue:503, 556, 565, 573, 636, 701, 710` | `.view-enter`: `animation: md3-fade-slide-up 0.4s var(--md-sys-motion-easing-emphasized-decelerate) both` | Works on initial render, but tab changes do not use Vue `<Transition mode="out-in">`, causing sudden replacement. |

---

### 1.4 Performance Anti-Patterns Directly Observed

1. **Geometry Property Animation: Slide Indicators (`HeroBillboard.vue:282`)**:
   ```html
   <button
     v-for="(_, idx) in spotlightList.length"
     :key="idx"
     @click="selectSlide(idx)"
     :class="[
       'h-2 rounded-full transition-all duration-500 cursor-pointer',
       currentIndex === idx
         ? 'w-9 bg-md-primary shadow-sm shadow-md-primary/50'
         : 'w-2.5 bg-md-surface-container-highest/80 hover:bg-md-on-surface-variant'
     ]"
   />
   ```
   *Impact*: Animate `width` from `w-2.5` (10px) to `w-9` (36px) via `transition-all`. Changes layout geometry every slide change, triggering reflow.

2. **Geometry Property Animation: Autoplay Countdown Progress Bar (`VideoPlayerModal.vue:490`)**:
   ```html
   <div
     class="h-full bg-md-primary transition-[width] duration-1000 ease-linear"
     :style="{ width: `${(autoNextCountdown / 10) * 100}%` }"
   />
   ```
   *Impact*: Mutates `width` every second with `transition-[width] duration-1000 ease-linear`. Triggers recurring layout recalculations during video completion.

3. **Multi-Geometry Layout Thrashing: Expandable Hover Preview Card (`AnimeCard.vue:253`)**:
   ```html
   <div
     v-if="showPreview"
     class="fixed z-[999] rounded-2xl overflow-hidden bg-md-surface-container-high border border-md-outline-variant/60 shadow-elevation-5 cursor-pointer transition-all duration-200 select-none flex flex-col justify-between"
     :style="{
       top: `${previewPos.top}px`,
       left: `${previewPos.left}px`,
       width: `${previewPos.width}px`,
       minHeight: `${previewPos.minHeight}px`
     }"
   >
   ```
   *Impact*: `transition-all duration-200` combined with dynamic inline `top`, `left`, `width`, and `minHeight`. If the user hovers across multiple cards rapidly, the browser calculates geometry transitions across 4 layout-inducing properties simultaneously.

4. **Continuous Mousemove with 700ms CSS Transition & Heavy Blurs (`AmbientBackground.vue:27, 31`)**:
   ```html
   <div
     class="absolute -top-40 -left-24 w-[620px] h-[620px] rounded-full blur-[150px] opacity-[0.07] bg-accent transition-transform duration-700 ease-out"
     :style="{ transform: `translate3d(${pointerX * 0.8}px, ${pointerY * 0.8}px, 0)` }"
   />
   ```
   *Impact*: Every raw `mousemove` event mutates reactive variables, queuing continuous 700ms transform transitions on two `blur-[150px]` elements of 620px and 560px diameter. This induces compositor overhead and raster paint cache invalidation during rapid pointer movement.

5. **Indiscriminate Overuse of `transition-all` Across 40+ UI Components**:
   - `transition-all` forces style recalculation for all interpolatable CSS properties instead of explicit properties (`transform`, `opacity`, `background-color`, `border-color`, `box-shadow`).
   - Line 482 of `App.vue`: `<div class="md:pl-20 min-h-screen flex flex-col transition-all duration-300 pb-16 md:pb-0">` animates the entire page container with `transition-all`.

6. **Conflict Between CSS `scroll-smooth` and GSAP Tween (`AnimeRail.vue:58`)**:
   - Container has class `scroll-smooth`.
   - Chevron click triggers GSAP `animateRailSlide(container, ...)` which animates `container.scrollLeft` with duration `0.6s`.
   - Having CSS `scroll-smooth` active while an imperative JS tween modifies `scrollLeft` can cause jitter in WebKit/Blink browsers.

---

### 1.5 Current Accessibility & Reduced Motion State

#### A. Existing Rules in `web/`
Only two locations have `@media (prefers-reduced-motion: reduce)` in CSS, plus one JS check:

1. **`web/src/style.css` (lines 242–255)**:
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
2. **`web/src/components/HeroBillboard.vue` (lines 333–339)**:
   ```css
   @media (prefers-reduced-motion: reduce) {
     .hero-content-enter-active > *,
     .hero-content-leave-active {
       transition: opacity 0.2s ease;
       transform: none;
     }
   }
   ```
3. **`web/src/lib/reveal.ts` (line 11)**:
   ```ts
   const reduced = typeof window !== 'undefined' && window.matchMedia('(prefers-reduced-motion: reduce)').matches
   ```

#### B. Accessibility Gaps & Violations
- **Zero coverage for Tailwind utility transitions**: All `hover:scale-105`, `active:scale-95`, `transition-all`, `transition-transform` across all buttons, cards, rails, and headers remain fully active even when reduced motion is preferred.
- **Continuous looping animations ignored**:
  - `animate-bounce` on `VideoPlayerModal.vue:292` (jumping arrow)
  - `animate-ping` on `TopAppBar.vue:111` (expanding radar ping)
  - `animate-pulse` on skeleton loaders (`App.vue`, `DetailModal.vue`, `ScheduleView.vue`)
  - `animate-spin` on refresh and loading buttons
- **Continuous 8-second Ken Burns Zoom**: In `HeroBillboard.vue:174`, `transition-transform duration-[8000ms]` continues zooming background imagery regardless of user vestibular settings.
- **Mousemove parallax**: `AmbientBackground.vue` continues translating background blooms on mousemove.
- **GSAP Tweens**: `gsap.ts` has no `window.matchMedia('(prefers-reduced-motion: reduce)')` checks; card hovers and rail sliding still animate smoothly.
- **Programmatic Smooth Scrolling**: `window.scrollTo({ top: 0, behavior: 'smooth' })` in `App.vue:207, 249`, `Footer.vue:9`, and `ScheduleView.vue:251, 274` does not branch on reduced motion preferences.

---

### 1.6 Build and Test Verification Command
- Verified with command:
  ```powershell
  npm --prefix web run build
  ```
- Result: **Exited with code 0**.
  ```
  vite v6.4.4 building for production...
  transforming...
  ✓ 1617 modules transformed.
  rendering chunks...
  computing gzip size...
  dist/index.html                     1.23 kB │ gzip:   0.72 kB
  dist/assets/index-CrfAE4Fa.css     59.25 kB │ gzip:  10.14 kB
  dist/assets/index-Bz4BjC9K.js   1,062.99 kB │ gzip: 324.61 kB
  ✓ built in 26.81s
  ```
- Root project build: `npm run build` compiles `dist/` with TypeScript compiler (`tsc`).

---

## 2. Logic Chain

1. **Premise 1 (Design System Standard)**: Requirement R1 mandates Material Design 3 motion tokens: Emphasized easing (`cubic-bezier(0.2, 0, 0, 1)`), Emphasized Decelerate (`cubic-bezier(0.05, 0.7, 0.1, 1)`), Emphasized Accelerate (`cubic-bezier(0.3, 0, 0.8, 0.15)`), Standard curves, and duration scales from 200ms to 500ms.
2. **Observation Step**: In `tailwind.config.js`, no motion tokens are defined. In `style.css`, only four tokens are declared, omitting `standard-decelerate`, `standard-accelerate`, and the standardized duration ladder. Components use Tailwind default easing (`cubic-bezier(0.4, 0, 0.2, 1)`) or ad-hoc cubic beziers (e.g. `cubic-bezier(0.16, 1, 0.3, 1)` in `AnimeCard.vue`).
3. **Inference 1**: The web application lacks a unified motion token baseline in both Tailwind configuration and CSS custom properties. Standardizing `tailwind.config.js` with `transitionTimingFunction` and `transitionDuration` mapped to MD3 values will automatically normalize utility classes project-wide.

4. **Premise 2 (60fps Performance Standard)**: Requirement R2 mandates compositor-only properties (`transform`, `opacity`) for animations, avoiding reflow and repaints (jank).
5. **Observation Step**:
   - `HeroBillboard.vue:282` animates `width` (`w-2.5` to `w-9`).
   - `VideoPlayerModal.vue:490` animates `width` (`transition-[width] duration-1000`).
   - `AnimeCard.vue:253` animates `top`, `left`, `width`, and `minHeight` simultaneously with `transition-all`.
   - `AmbientBackground.vue:27, 31` runs a 700ms transform transition on 600px `blur-[150px]` elements on raw `mousemove`.
   - More than 40 elements use `transition-all` indiscriminately.
6. **Inference 2**: These implementations trigger continuous layout recalculation and compositor thrashing. Refactoring width animations to `transform: scaleX(...)`, positioning the preview popover using transforms, throttling or damping ambient mouse tracking, and replacing `transition-all` with targeted transitions (`transition-[transform,opacity]`, `transition-colors`, `transition-shadow`) will guarantee smooth 60fps interaction.

7. **Premise 3 (Modal and Micro-Interaction Coherence)**: Material Design 3 specifies expressive enter and exit transitions for containment components (dialogs, bottom sheets, menus) and interactive state layers (`.state-layer`).
8. **Observation Step**: All four modals (`DetailModal`, `GenrePickerModal`, `LoginModal`, `VideoPlayerModal`) lack Vue `<Transition>` wrappers and vanish instantly on close. `GenrePickerModal.vue:70` has a broken class name `animate-scale-in`. Dropdowns in `TopAppBar.vue` and `VideoPlayerModal.vue` have no enter/exit transitions. Defined `.state-layer` in `style.css` is virtually unused.
9. **Inference 3**: Wrapping modal components in Vue `<Transition>` with asymmetric MD3 enter (`emphasized-decelerate`, 400ms) and exit (`emphasized-accelerate`, 200ms) will create a high-end showcase experience. Fixing the typo in `GenrePickerModal` and adding smooth dropdown transition wrappers will restore visual consistency.

10. **Premise 4 (Accessibility Standard)**: Requirement R3 mandates complete reduced-motion support across the entire interface via `@media (prefers-reduced-motion: reduce)`.
11. **Observation Step**: `style.css` only disables animations on 5 specific classes. All utility transitions, bounce, ping, pulse, GSAP tweens, Ken Burns zooms, and smooth scrolling remain active when reduced motion is requested.
12. **Inference 4**: A comprehensive global reduced-motion rule in `style.css` that resets animation and transition durations to `0.01ms` (or `step-start`) and sets `scroll-behavior: auto !important`, combined with runtime checks in `gsap.ts`, `AmbientBackground.vue`, and `HeroBillboard.vue`, will fully satisfy accessibility standards without breaking layout integrity.

---

## 3. Caveats

1. **ArtPlayer Internal UI**: The core video controls (play/pause overlay, seek bar scrubbing, settings menus) are managed internally by the ArtPlayer library (`artplayer` npm package). While the modal chrome, auto-next banner, and episode drawer can be fully styled with MD3 tokens, ArtPlayer's internal CSS uses its own canvas/DOM stylesheet.
2. **Iframe Streams**: Video streams running in `iframe` mode (DU / Abyss servers) execute third-party cross-origin code where mousemove events over the iframe cannot be captured by parent DOM listeners unless intercepted by the overlay header or transparent scrim triggers.
3. **GSAP Scope**: GSAP is currently imported only in `src/lib/gsap.ts` and used for card hover, fade in, and rail sliding. Most UI transitions rely on Tailwind CSS and Vue transitions rather than GSAP timelines.

---

## 4. Conclusion

The web application already possesses a solid Material Design 3 color and shape token foundation, but its **motion layer is incomplete and fragmented**:
1. **Token Inconsistency**: Easing curves are split between standard Tailwind defaults, arbitrary cubic-beziers (`0.16, 1, 0.3, 1`), and GSAP `power3.out`. MD3 motion tokens must be codified in `tailwind.config.js` and CSS variables.
2. **Performance Bottlenecks**: Animating `width` on slide indicators and countdowns, `top/left/width/minHeight` on the hover preview card, and raw mousemove transitions on heavy blurred blobs cause layout reflow and GPU paint spikes.
3. **Abrupt Modal & Menu Exits**: Modals and dropdowns pop out of existence instantly when closed due to missing Vue `<Transition>` wrappers; `GenrePickerModal` contains a broken animation class reference.
4. **Accessibility Holes**: `@media (prefers-reduced-motion: reduce)` covers less than 10% of interactive motion rules, omitting utility transitions, bouncing indicators, pulsing loaders, and GSAP tweens.
5. **Build Stability**: `npm --prefix web run build` builds cleanly and passes all bundle checks.

---

## 5. Verification Method

To verify all observations and test any subsequent implementation:

1. **Build Verification**:
   ```powershell
   npm --prefix web run build
   ```
   *Expected outcome*: Vite compiles `dist/` with code 0 and outputs `index.html`, `index-*.css`, and `index-*.js`.

2. **Root Verification**:
   ```powershell
   npm run check
   ```
   *Expected outcome*: Lints, typechecks, tests, and builds clean.

3. **Motion Token Inspection**:
   Inspect `web/tailwind.config.js` and `web/src/style.css` to verify that MD3 tokens are present:
   - Emphasized: `cubic-bezier(0.2, 0, 0, 1)`
   - Emphasized Decelerate: `cubic-bezier(0.05, 0.7, 0.1, 1)`
   - Emphasized Accelerate: `cubic-bezier(0.3, 0, 0.8, 0.15)`
   - Standard: `cubic-bezier(0.2, 0, 0, 1)`
   - Standard Decelerate: `cubic-bezier(0, 0, 0, 1)`
   - Standard Accelerate: `cubic-bezier(0.3, 0, 1, 1)`

4. **Performance & Compositor Inspection**:
   - Inspect `AnimeCard.vue`, `HeroBillboard.vue`, `VideoPlayerModal.vue`: verify no transitions animate `width`, `height`, `top`, or `left`.
   - Inspect Chrome DevTools Rendering tab -> check "Paint flashing" and "Layout Shift Regions" during hover and modal interactions to confirm 60fps rendering without reflow.

5. **Reduced Motion Emulation**:
   - In Chrome/Edge DevTools -> Rendering -> Emulate CSS media feature `prefers-reduced-motion: reduce`.
   - Verify that all transitions, modal scales, carousels, bouncing chevrons, and pulsing skeletons immediately resolve to static states without broken layouts.

6. **Invalidation Conditions**:
   - If `npm --prefix web run build` produces any syntax or CSS compilation error.
   - If any dialog or modal fails to display or freezes during closing.
   - If layout shifts (CLS) exceed 0.05 during interactive animations.
