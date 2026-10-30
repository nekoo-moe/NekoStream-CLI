/**
 * Tier 2: Boundary & Corner Cases Test Suite
 * Validates edge cases: zero durations, extreme durations, missing CSS variables fallback,
 * rapid unmount/ESC during active transitions, class name integrity, and resource cleanup.
 *
 * Authoritative Specifications:
 * - PROJECT.md (Interface Contracts 1-4, Feature Inventory)
 * - ORIGINAL_REQUEST.md (R1, R2, R3)
 */

import {
  describe,
  test,
  assert,
  readProjectFile,
  parseCssVariables,
  createTestRegistry,
} from './helpers.mjs';

export const registry = createTestRegistry('Tier 2: Boundary & Corner Cases');

// ============================================================================
// Boundary 1: Zero Durations & Instant Transition Boundaries
// ============================================================================
describe('B1: Zero Duration & Instant Transition Boundaries', () => {
  const styleCss = readProjectFile('web/src/style.css');

  test('B1.1: Reduced motion uses exactly 0.01ms (safe non-zero value avoiding browser division-by-zero)', () => {
    // 0.01ms is standard MD3 / W3C technique to ensure transitionend events still fire
    assert.includes(
      styleCss,
      'transition-duration: 0.01ms !important',
      'Must use 0.01ms to preserve transition event firing while appearing instantaneous'
    );
    assert.includes(
      styleCss,
      'animation-duration: 0.01ms !important',
      'Must use 0.01ms for animation-duration'
    );
  });

  test('B1.2: Instant transitions do not produce syntax errors in calc or var expressions', () => {
    // Check that no calc() expression divides by duration
    const invalidCalc = /calc\([^)]*\/[ ]*var\(--md-sys-motion-duration[^)]*\)/i.test(styleCss);
    assert.isFalse(invalidCalc, 'CSS must not divide by motion duration in calc(), which fails at 0ms');
  });

  test('B1.3: GSAP helper gracefully handles duration: 0 under reduced-motion without stalling', () => {
    const gsapTs = readProjectFile('web/src/lib/gsap.ts');
    assert.match(
      gsapTs,
      /prefers-reduced-motion/i,
      'gsap.ts must branch on reduced-motion to set duration to 0 or skip animation'
    );
  });
});

// ============================================================================
// Boundary 2: Extreme Durations & Duration Ladder Boundaries
// ============================================================================
describe('B2: Extreme Durations & Ladder Boundaries', () => {
  const styleCss = readProjectFile('web/src/style.css');
  const cssVars = parseCssVariables(styleCss, ':root');

  test('B2.1: Upper bound of MD3 duration ladder does not exceed 1000ms', () => {
    const xl4 = cssVars.get('--md-sys-motion-duration-extra-long4');
    assert.ok(xl4, 'Missing --md-sys-motion-duration-extra-long4');
    const valMs = parseInt(xl4, 10);
    assert.ok(valMs <= 1000, `MD3 maximum duration ladder should not exceed 1000ms, got: ${xl4}`);
  });

  test('B2.2: Lower bound of MD3 duration ladder is non-zero (50ms minimum micro-interaction)', () => {
    const s1 = cssVars.get('--md-sys-motion-duration-short1');
    assert.ok(s1, 'Missing --md-sys-motion-duration-short1');
    const valMs = parseInt(s1, 10);
    assert.ok(valMs >= 50, `MD3 minimum duration ladder must be >= 50ms for human visual perception, got: ${s1}`);
  });

  test('B2.3: No interactive component transition duration exceeds 700ms (prevent sluggish UI)', () => {
    // Scan web components for excessively long transitions (> 700ms) on interactive buttons/cards
    const animeCard = readProjectFile('web/src/components/AnimeCard.vue');
    const detailModal = readProjectFile('web/src/components/DetailModal.vue');
    const hasSluggishCard = /duration-(?:800|900|1000)\b/.test(animeCard);
    assert.isFalse(hasSluggishCard, 'AnimeCard has excessively long duration (>700ms)');
    const hasSluggishModal = /duration-(?:800|900|1000)\b/.test(detailModal);
    assert.isFalse(hasSluggishModal, 'DetailModal has excessively long duration (>700ms)');
  });

  test('B2.4: VideoPlayerModal auto-next countdown banner decouples timer logic from frame transition', () => {
    const videoModal = readProjectFile('web/src/components/VideoPlayerModal.vue');
    // Timer interval is 1s / 1000ms, but motion should be driven by CSS scaleX
    assert.match(videoModal, /autoNextCountdown/, 'autoNextCountdown reactive state must exist');
    assert.doesNotMatch(videoModal, /transition-\[width\]\s+duration-1000/, 'Countdown animation must not tie layout width to 1s duration');
  });
});

// ============================================================================
// Boundary 3: Missing CSS Variables & Fallbacks
// ============================================================================
describe('B3: Missing CSS Variables & Fallbacks', () => {
  const styleCss = readProjectFile('web/src/style.css');
  const isolateCss = readProjectFile('isolate.css');

  test('B3.1: style.css declares all motion variables unconditionally on :root', () => {
    const requiredVars = [
      '--md-sys-motion-easing-emphasized',
      '--md-sys-motion-easing-emphasized-decelerate',
      '--md-sys-motion-easing-emphasized-accelerate',
      '--md-sys-motion-easing-standard',
      '--md-sys-motion-duration-short1',
      '--md-sys-motion-duration-medium1',
      '--md-sys-motion-duration-long1',
      '--md-sys-motion-duration-extra-long1',
    ];
    for (const v of requiredVars) {
      assert.includes(styleCss, `${v}:`, `Missing declaration for ${v} on :root in style.css`);
    }
  });

  test('B3.2: isolate.css is self-contained and does not rely on missing host CSS variables', () => {
    // isolate.css runs inside untrusted 3rd party anime player iframes
    // It should not depend on undefined variables that could break video containment
    const usesUndefinedHostVar = /var\(--(?!md-sys|art)[\w-]+\)/i.test(isolateCss);
    assert.isFalse(usesUndefinedHostVar, 'isolate.css contains unverified host variables');
  });

  test('B3.3: Semantic duration aliases provide fallback references', () => {
    const cssVars = parseCssVariables(styleCss, ':root');
    const s = cssVars.get('--md-sys-motion-duration-short');
    assert.ok(s, '--md-sys-motion-duration-short must be defined');
    const m = cssVars.get('--md-sys-motion-duration-medium');
    assert.ok(m, '--md-sys-motion-duration-medium must be defined');
    const l = cssVars.get('--md-sys-motion-duration-long');
    assert.ok(l, '--md-sys-motion-duration-long must be defined');
  });
});

// ============================================================================
// Boundary 4: Rapid Unmount / ESC During Active Transitions
// ============================================================================
describe('B4: Rapid Unmount & Lifecycle Listener Cleanup', () => {
  const detailModal = readProjectFile('web/src/components/DetailModal.vue');
  const genreModal = readProjectFile('web/src/components/GenrePickerModal.vue');
  const videoModal = readProjectFile('web/src/components/VideoPlayerModal.vue');
  const animeCard = readProjectFile('web/src/components/AnimeCard.vue');
  const ambientBg = readProjectFile('web/src/components/AmbientBackground.vue');

  test('B4.1: DetailModal cleans up keydown listener in onUnmounted', () => {
    assert.match(detailModal, /onUnmounted\s*\(\s*\(\)\s*=>\s*\{[\s\S]*?removeEventListener\('keydown'/, 'DetailModal must remove keydown listener in onUnmounted');
  });

  test('B4.2: GenrePickerModal cleans up keydown listener in onUnmounted', () => {
    assert.match(genreModal, /onUnmounted\s*\(\s*\(\)\s*=>\s*\{[\s\S]*?removeEventListener\('keydown'/, 'GenrePickerModal must remove keydown listener in onUnmounted');
  });

  test('B4.3: VideoPlayerModal cleans up timers and player instance on unmount', () => {
    assert.match(videoModal, /onUnmounted\s*\(/, 'VideoPlayerModal must declare onUnmounted hook');
    assert.match(videoModal, /clearTimeout|destroy/i, 'VideoPlayerModal must clean up timers or player instance in onUnmounted');
  });

  test('B4.4: AnimeCard cleans up hover timers on unmount', () => {
    assert.match(animeCard, /onUnmounted\s*\(/, 'AnimeCard must declare onUnmounted hook');
    assert.match(animeCard, /clearTimeout\(hoverTimer\)/, 'AnimeCard must clear hoverTimer in onUnmounted');
  });

  test('B4.5: AmbientBackground cleans up mousemove listener in onUnmounted', () => {
    assert.match(ambientBg, /onUnmounted\s*\(\s*\(\)\s*=>\s*\{[\s\S]*?removeEventListener\('mousemove'/, 'AmbientBackground must remove mousemove listener in onUnmounted');
  });
});

// ============================================================================
// Boundary 5: Class Name Integrity & Orphaned / Typo Classes
// ============================================================================
describe('B5: Class Name Integrity & Typo Prevention', () => {
  const genreModal = readProjectFile('web/src/components/GenrePickerModal.vue');
  const detailModal = readProjectFile('web/src/components/DetailModal.vue');
  const topAppBar = readProjectFile('web/src/components/TopAppBar.vue');
  const tailwindConfig = readProjectFile('web/tailwind.config.js');

  test('B5.1: GenrePickerModal eliminates orphaned animate-scale-in class', () => {
    assert.doesNotMatch(
      genreModal,
      /\banimate-scale-in\b/,
      'Bug discovered: animate-scale-in is undefined in Tailwind config and CSS keyframes'
    );
  });

  test('B5.2: No conflicting duration classes on single element in modal components', () => {
    // Check that no element has both e.g. duration-200 and duration-300
    const conflictingDurationRegex = /class="[^"]*\bduration-\d+\b[^"]*\bduration-\d+\b[^"]*"/;
    assert.doesNotMatch(detailModal, conflictingDurationRegex, 'DetailModal contains conflicting duration classes on same element');
    assert.doesNotMatch(genreModal, conflictingDurationRegex, 'GenrePickerModal contains conflicting duration classes on same element');
  });

  test('B5.3: Tailwind config motion keys match kebab-case conventions for HTML class generation', () => {
    // Verify keys in transitionTimingFunction are valid class tokens (e.g. md-emphasized, not mdEmphasized)
    if (tailwindConfig.includes('transitionTimingFunction')) {
      const match = /transitionTimingFunction\s*:\s*\{([^}]+)\}/s.exec(tailwindConfig);
      if (match) {
        const block = match[1];
        assert.doesNotMatch(block, /'mdEmphasized'/, 'Should use kebab-case "md-emphasized" in Tailwind config');
      }
    }
  });

  test('B5.4: TopAppBar menus use proper transition wrappers without raw un-animated v-if', () => {
    // Dropdowns must use animated transition rather than abrupt un-animated v-if popping
    assert.match(
      topAppBar,
      /<Transition\b[\s\S]*?showProviderMenu/i,
      'TopAppBar provider menu dropdown must be wrapped in <Transition>'
    );
  });
});

// Run if executed directly
if (process.argv[1] && process.argv[1].endsWith('tier2-boundaries.test.mjs')) {
  registry.run({ verbose: true }).then((res) => {
    console.log(`\nTier 2 Finished: ${res.passed}/${res.total} passed (${res.failed} failed) in ${res.duration}ms`);
    process.exit(res.failed > 0 ? 1 : 0);
  });
}
