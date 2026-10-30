# BRIEFING — 2026-10-30T05:38:00Z

## Mission
Formulate exact technical implementation strategy and specifications for interactive components and micro-interactions (TopAppBar, AnimeCard, HeroBillboard, gsap.ts) adhering to Material Design 3 motion standards.

## 🔒 My Identity
- Archetype: explorer
- Roles: investigation, synthesis, technical strategy formulation
- Working directory: c:\Users\heiznerd nguyen\Documents\NekoStream-CLI\.agents\teamwork\teamwork_explorer_m1_3
- Original parent: 5ffafcbc-570a-401b-94dd-3e51016ed39b
- Milestone: Milestone 1 (Components & Micro-interactions)

## 🔒 Key Constraints
- Read-only investigation — do NOT implement
- Produce structured 5-component handoff report (handoff.md)
- Reference exact line numbers, code snippets, and before/after diffs

## Current Parent
- Conversation ID: 5ffafcbc-570a-401b-94dd-3e51016ed39b
- Updated: not yet

## Investigation State
- **Explored paths**: `web/src/components/TopAppBar.vue`, `web/src/components/AnimeCard.vue`, `web/src/components/HeroBillboard.vue`, `web/src/lib/gsap.ts`, `web/src/lib/reveal.ts`, `web/src/style.css`, `web/tailwind.config.js`, `PROJECT.md`
- **Key findings**:
  - `TopAppBar.vue`: Provider popover has no `<Transition>` at all; User popover has `animate-scale-up` but no `<Transition>` wrapper (abrupt 0ms exit); neither uses `origin-top-right`. Search input and chips use unconstrained `transition-all duration-200` without MD3 curves.
  - `AnimeCard.vue`: `.preview-pop-*` uses arbitrary symmetric 220ms and `cubic-bezier(0.16, 1, 0.3, 1)`. Inline `transition-all duration-200` conflicts on root. Cover zoom uses generic `duration-500 ease-out`. Action buttons lack MD3 easing and press scale.
  - `HeroBillboard.vue`: Slide transitions use generic `ease-in-out` and `ease-out`. Slide text cascade delays are hardcoded without MD3 CSS tokens, and reduced-motion block forgot to reset `transition-delay: 0ms !important;`.
  - `gsap.ts`: `EASE_OUT` and `EASE_IN_OUT` are legacy GSAP Power3 curves. No reduced motion checks are in place. Verified that `gsap/CustomEase` can register canonical MD3 curves seamlessly in both Node and browser.
- **Unexplored areas**: None within the assigned milestone 1 component scope.

## Key Decisions Made
- Use `<Transition name="md3-menu">` with `origin-top-right` on popovers: 250ms enter (`scale(0.85) -> 1, opacity: 0 -> 1`) / 150ms exit (`scale(1) -> 0.9, opacity: 1 -> 0`).
- Refactor `AnimeCard` preview popover to asymmetric MD3 Emphasized Decelerate (250ms enter) and Emphasized Accelerate (150ms exit), removing conflicting inline `transition-all`.
- Standardize `HeroBillboard` cascade to use MD3 tokens and ensure `transition-delay: 0ms !important;` in reduced motion.
- Register all 6 MD3 canonical curves in `gsap.ts` via `CustomEase` and implement SSR-safe `isReducedMotion()`.

## Artifact Index
- DISPATCH.md — incoming dispatch instructions
- progress.md — liveness heartbeat and execution log
- handoff.md — final 5-component handoff report
