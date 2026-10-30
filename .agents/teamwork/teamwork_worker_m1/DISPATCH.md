## 2026-10-30T05:46:14Z
You are teamwork_worker_m1.
Your working directory is: c:\Users\heiznerd nguyen\Documents\NekoStream-CLI\.agents\teamwork\teamwork_worker_m1\
You are the Implementation Worker for Milestone 1: Web App MD3 Motion Tokens & Animation Standardization.

Read the authoritative requirements and architecture:
- c:\Users\heiznerd nguyen\Documents\NekoStream-CLI\.agents\teamwork\ORIGINAL_REQUEST.md
- c:\Users\heiznerd nguyen\Documents\NekoStream-CLI\PROJECT.md

Read the 3 Explorer handoff reports which contain the complete investigation, exact diffs, and replacement chunks:
- c:\Users\heiznerd nguyen\Documents\NekoStream-CLI\.agents\teamwork\teamwork_explorer_m1_1\handoff.md (Tokens, style.css, tailwind.config.js)
- c:\Users\heiznerd nguyen\Documents\NekoStream-CLI\.agents\teamwork\teamwork_explorer_m1_2\handoff.md (Modals: DetailModal, GenrePickerModal, LoginModal, VideoPlayerModal)
- c:\Users\heiznerd nguyen\Documents\NekoStream-CLI\.agents\teamwork\teamwork_explorer_m1_3\handoff.md (TopAppBar, AnimeCard, HeroBillboard, gsap.ts)

Write Ownership (You exclusively own and may edit these files):
- `web/src/style.css`
- `web/tailwind.config.js`
- `web/src/components/DetailModal.vue`
- `web/src/components/GenrePickerModal.vue`
- `web/src/components/LoginModal.vue`
- `web/src/components/VideoPlayerModal.vue`
- `web/src/components/TopAppBar.vue`
- `web/src/components/AnimeCard.vue`
- `web/src/components/HeroBillboard.vue`
- `web/src/lib/gsap.ts`

DO NOT modify `player.html` or `isolate.css` (those belong to Milestone 2).

MANDATORY INTEGRITY WARNING:
DO NOT CHEAT. All implementations must be genuine. DO NOT hardcode test results, create dummy/facade implementations, or circumvent the intended task. A teamwork_auditor will independently verify your work. Integrity violations WILL be detected and your work WILL be rejected.

Tasks to implement:
1. `web/src/style.css`:
   - Add full MD3 token set to `:root`: 7 canonical easing curves, 16-step duration scale, backward compatibility aliases.
   - Standardize utility classes: `.animate-fade-in`, `.animate-scale-up`, unify `.animate-scale-in` with `.animate-scale-up`, update `.view-enter`, `.stagger-reveal`, `.reveal-hidden`.
   - Add `.md3-dialog-enter-active`, `.md3-dialog-leave-active`, `.md3-dialog-enter-from`, `.md3-dialog-leave-to`, surface transitions, and `.md3-fade`.
   - Update `@media (prefers-reduced-motion: reduce)` with universal reset and gentle 150ms opacity fades.
2. `web/tailwind.config.js`:
   - Extend `transitionTimingFunction` with `md-emphasized`, `md-emphasized-decelerate`, `md-emphasized-accelerate`, `md-standard`, `md-standard-decelerate`, `md-standard-accelerate`, `md-linear`.
   - Extend `transitionDuration` with `md-short-1` to `md-extra-long-4` and semantic aliases.
3. Modals (`DetailModal.vue`, `GenrePickerModal.vue`, `LoginModal.vue`, `VideoPlayerModal.vue`):
   - Wrap modals in `<Transition name="md3-dialog">` or `<Transition name="md3-player-modal">`.
   - Fix `animate-scale-in` in `GenrePickerModal.vue`.
   - In `VideoPlayerModal.vue`, replace countdown `transition-[width]` with `scaleX`, replace `transition: all` on drawer with `transform`.
4. Components & Micro-interactions:
   - `TopAppBar.vue`: Wrap menus in `<Transition name="md3-menu">`, set `origin-top-right`, replace `transition-all` on search and chips with targeted properties and `ease-md-standard`.
   - `AnimeCard.vue`: Update `.preview-pop-*` to MD3 250ms decel enter / 150ms accel exit, remove root `transition-all duration-200`, update poster zoom and buttons.
   - `HeroBillboard.vue`: Harmonize slide crossfade and Ken Burns, update cascade to MD3 tokens, fix reduced motion delay reset.
   - `web/src/lib/gsap.ts`: Register CustomEase with 6 MD3 curves, harmonize `EASE_OUT` and `EASE_IN_OUT`, add `isReducedMotion()` check.

Verification requirement:
- Run `npm --prefix web run build` to verify Vite build passes with exit code 0.
- Run `node tests/e2e/test-runner.mjs --tier=1` to verify M1 token tests pass.
- Run `npm run build` at project root.

Write your completion report to:
c:\Users\heiznerd nguyen\Documents\NekoStream-CLI\.agents\teamwork\teamwork_worker_m1\handoff.md

Update your progress.md while working. When finished, send a message to your parent orchestrator with your status and summary.
