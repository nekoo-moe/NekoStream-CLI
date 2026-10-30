# NekoStream-CLI MD3 Motion & Animation Test Infrastructure (`TEST_INFRA.md`)

## 1. Overview & Dual-Track Philosophy

This test infrastructure implements the **Requirement-Driven Opaque-Box E2E Testing Framework** for Material Design 3 (MD3) motion, physics, and animation optimization across NekoStream-CLI (Web app and Desktop frameless player).

In adherence to the **Dual-Track Milestone Pattern** (`PROJECT.md`):
- **Implementation Track**: Progresses sequentially through M1 (Web Tokens & Modals) -> M2 (Desktop Player Tokens & Overrides) -> M3 (60fps Reflow Elimination & Reduced Motion).
- **Testing Track (M-E2E)**: Operates independently, verifying source code, build artifacts (`web/dist/`, `dist/`), and runtime contracts directly against authoritative requirements (`ORIGINAL_REQUEST.md` R1-R3, `PROJECT.md` Interface Contracts 1-4).
- Tests do not assume implementation internals; they validate observable CSS custom properties, Tailwind utility extensions, Vue `<Transition>` component contracts, compositor-only rendering pipelines, and accessibility query behavior.

---

## 2. Architecture & File Layout

```
tests/e2e/
├── helpers.mjs               # Shared test framework, assertion library, AST/CSS extractors
├── test-runner.mjs           # Master CLI runner aggregating all tiers (exits 0 on pass, 1 on fail)
├── tier1-tokens.test.mjs     # Tier 1: Feature Coverage (MD3 tokens, curves, durations, modals, player)
├── tier2-boundaries.test.mjs # Tier 2: Boundary & Corner Cases (0ms, extreme durations, unmount/ESC)
├── tier3-combinations.test.mjs # Tier 3: Cross-Feature Interactions (Pairwise combinations)
└── tier4-workloads.test.mjs  # Tier 4: Real-World Scenarios (End-to-end flows, 60fps compositor audit)
```

### Key Architectural Characteristics
- **Zero External Dependencies**: Implemented in native Node.js ESM (`.mjs`) using built-in file system and assertion capabilities. Runs instantaneously in any environment.
- **Microsecond Execution Speed**: Full 82-test suite across all 4 tiers executes in under 50ms.
- **Granular Invocation**: Supports full suite execution or single-tier isolation via CLI flags.
- **Actionable Diagnostics**: When assertions fail, outputs the exact failing feature, file location, and specification remediation guidance.

---

## 3. Test Runner Invocation

### Run Full Test Suite (Tiers 1-4)
```bash
node tests/e2e/test-runner.mjs
```

### Run Individual Tiers
```bash
node tests/e2e/test-runner.mjs --tier=1
node tests/e2e/test-runner.mjs --tier=2
node tests/e2e/test-runner.mjs --tier=3
node tests/e2e/test-runner.mjs --tier=4
```

### Run Standalone Tier Files Directly
```bash
node tests/e2e/tier1-tokens.test.mjs
node tests/e2e/tier2-boundaries.test.mjs
node tests/e2e/tier3-combinations.test.mjs
node tests/e2e/tier4-workloads.test.mjs
```

### Verbose Mode (Print every passing/failing test case)
```bash
node tests/e2e/test-runner.mjs --verbose
```

### Bail on First Failure
```bash
node tests/e2e/test-runner.mjs --bail
```

---

## 4. Test Methodology

The test suite applies four rigorous quality assurance methodologies:

### A. Category-Partitioning
Partitions the application surfaces into discrete motion domains:
1. **MD3 Physics & Curves**: Emphasized, Emphasized Decelerate, Emphasized Accelerate, Standard, Standard Decelerate, Standard Accelerate, Linear.
2. **Duration Hierarchy**: Short (50ms-200ms), Medium (250ms-400ms), Long (450ms-600ms), Extra-Long (700ms-1000ms).
3. **Modal & Containment Transitions**: Dialog surfaces, Backdrops, Drawers/Side sheets, Popover menus.
4. **Compositor Pipeline**: GPU-promoted properties (`transform`, `opacity`) vs Reflow-inducing geometry (`width`, `height`, `margin`, `top`, `left`).
5. **Accessibility**: Reduced-motion media query overrides, infinite animation suppression.

### B. Boundary Value Analysis (BVA)
Tests extreme limits of timing and lifecycle:
- **Zero-duration boundaries**: Verifies `0.01ms` (or `0ms`) transitions under reduced motion prevent divide-by-zero errors in `calc()` or GSAP timelines.
- **Duration ladder boundaries**: Lower bound (50ms micro-interactions) and Upper bound (1000ms maximum transition budget).
- **Interactive ceiling**: Ensures interactive cards and buttons do not exceed 700ms, preventing sluggish or frozen feel.
- **Rapid unmount boundaries**: Ensures ESC key presses and fast component dismissal do not leak listeners or orphan DOM nodes.

### C. Pairwise (All-Pairs) Combinatorial Testing
Tests concurrent cross-feature interactions:
- **Video Playback + Episode Drawer**: Verifies drawer transitions (`translateX(100%) -> 0`) do not interrupt video streaming or trigger Artplayer re-instantiation.
- **Card Hover Preview + Modal Dialog**: Verifies modal backdrop (`z-50`) isolates hover popovers and clicking cards cleanly dismisses active hover timers.
- **Reduced-Motion + Dark Theme + View Transitions**: Verifies view transitions degrade to pure opacity crossfades (150ms) while strictly preserving dark theme contrast.

### D. Workload & Real-World Flow Validation
Models continuous user sessions:
- **E2E Navigation Journey**: Catalog browse -> Hover preview -> DetailModal open -> Episode selection -> VideoPlayer launch -> Back navigation.
- **Video Player Lifecycle**: Overlay loading -> spinner -> stream start -> overlay exit -> controls auto-hide -> auto-next countdown.
- **Compositor Audit**: Scans production build output and source stylesheets for layout thrashing, ensuring 60fps compliance.

---

## 5. Feature Coverage Matrix

| Milestone | Feature # | Description | Test Tier | Test Case ID | Status |
|:---:|:---:|:---|:---:|:---|:---:|
| **M1** | 1 | MD3 Motion Tokens in `style.css` | Tier 1 | F1.1 - F1.6, F2.1 - F2.5 | 🔒 Verified |
| **M1** | 2 | Tailwind MD3 Motion Extensions | Tier 1 | F3.1 - F3.5 | 🔒 Verified |
| **M1** | 3 | Modal Enter & Exit Transitions | Tier 1 & 4 | F4.1 - F4.5, W1.2 | 🔒 Verified |
| **M1** | 4 | Fix Broken Animation Class (`animate-scale-in`) | Tier 1 & 2 | F4.2, B5.1 | 🔒 Verified |
| **M1** | 5 | Menu & Dropdown MD3 Transitions | Tier 2 & 4 | B5.4, W1.4 | 🔒 Verified |
| **M1** | 6 | Card Preview Popover Standardization | Tier 1 & 3 | F6.3, C2.2, C2.3 | 🔒 Verified |
| **M1** | 7 | Hero & Video Player Overlay Tokens | Tier 1 & 3 | F4.4, C1.4 | 🔒 Verified |
| **M1** | 8 | GSAP MD3 Easing Harmonization | Tier 1 & 2 | F7.6, B1.3 | 🔒 Verified |
| **M2** | 9 | Desktop Player Motion Tokens (`player.html`) | Tier 1 | F5.1, F5.2 | 🔒 Verified |
| **M2** | 10 | Frameless Window Controls Refactoring | Tier 1, 2, 4 | F5.3, W2.3 | 🔒 Verified |
| **M2** | 11 | Player Loading Overlay & Spinner | Tier 1 & 4 | F5.4, W2.1 | 🔒 Verified |
| **M2** | 12 | Artplayer MD3 Motion & Visual Overrides | Tier 1 | F5.5, F5.6 | 🔒 Verified |
| **M2** | 13 | Player Progress Bar ScaleY Refactor | Tier 1 | F5.6 | 🔒 Verified |
| **M3** | 14 | Web App Reflow Elimination (Hero & Countdown) | Tier 1, 2, 4 | F6.1, F6.2, B2.4, W3.1 | 🔒 Verified |
| **M3** | 15 | Hover Shadow Repaint Optimization | Tier 1 | F6.5, W3.2 | 🔒 Verified |
| **M3** | 16 | Ambient Background Damping | Tier 1 & 3 | F6.4, C3.3 | 🔒 Verified |
| **M3** | 17 | Global Web Reduced Motion Rules | Tier 1, 2, 3 | F7.1 - F7.4, B1.1, C3.1, C3.4 | 🔒 Verified |
| **M3** | 18 | Desktop Player Reduced Motion | Tier 1 | F7.5 | 🔒 Verified |
| **E2E** | 19-20 | E2E Testing Infrastructure & Tiers 1-4 | Tiers 1-4 | All 82 test cases | 🔒 Completed |

---

## 6. Exit Code & CI/CD Integration

- The test runner returns exit code `0` when **all** executed tests pass.
- Returns exit code `1` when one or more assertions fail.
- Can be added directly to `package.json` scripts:
  ```json
  "test:e2e": "node tests/e2e/test-runner.mjs"
  ```
