## 2026-10-30T05:31:40Z
You are teamwork_explorer_m1_3.
Your working directory is: c:\Users\heiznerd nguyen\Documents\NekoStream-CLI\.agents\teamwork\teamwork_explorer_m1_3\
You are an Explorer for Milestone 1 (Components & Micro-interactions).

Read:
- c:\Users\heiznerd nguyen\Documents\NekoStream-CLI\.agents\teamwork\ORIGINAL_REQUEST.md
- c:\Users\heiznerd nguyen\Documents\NekoStream-CLI\PROJECT.md
- Examine `web/src/components/TopAppBar.vue`, `web/src/components/AnimeCard.vue`, `web/src/components/HeroBillboard.vue`, `web/src/lib/gsap.ts`.

Task:
Formulate the exact technical implementation strategy for interactive components and micro-interactions:
1. `TopAppBar.vue`:
   - Design smooth MD3 enter/exit transitions for the user account menu and provider selection popover (scale 0.85 -> 1 with opacity, `transform-origin: top right`, 250ms enter / 150ms exit).
   - Standardize search bar focus transition and genre chip hover/press states.
2. `AnimeCard.vue`:
   - Refactor `.preview-pop-*` transition from arbitrary `cubic-bezier(0.16, 1, 0.3, 1)` and 220ms to MD3 Emphasized Decelerate (250ms) enter and Emphasized Accelerate (150ms) exit.
   - Standardize poster zoom and action button micro-interactions.
3. `HeroBillboard.vue`:
   - Standardize slide text cascade delays (70ms stagger) and slide transition curves with MD3 tokens.
4. `web/src/lib/gsap.ts`:
   - Harmonize GSAP easing constants (`EASE_OUT`, `EASE_IN_OUT`) to match MD3 Emphasized and Standard curves.
   - Ensure GSAP helpers check `window.matchMedia('(prefers-reduced-motion: reduce)')`.
5. Do NOT implement the code yourself (Explorers are read-only). Formulate exact code recommendations, diffs, and verification methods for the Worker.

Write your report to:
c:\Users\heiznerd nguyen\Documents\NekoStream-CLI\.agents\teamwork\teamwork_explorer_m1_3\handoff.md

Update your progress.md while working. When finished, send a message to your parent orchestrator with your status and summary.
