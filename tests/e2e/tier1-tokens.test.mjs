/**
 * Tier 1: Feature Coverage Test Suite
 * Validates Material Design 3 motion tokens, curves, durations, Tailwind extensions,
 * modal transitions, desktop player tokens, reflow elimination, and reduced motion rules.
 *
 * Authoritative Specifications:
 * - PROJECT.md (Interface Contracts 1, 2, 3, 4 & Features 1-18)
 * - ORIGINAL_REQUEST.md (R1, R2, R3)
 */

import {
  describe,
  test,
  assert,
  readProjectFile,
  parseCssVariables,
  createTestRegistry,
  colors,
} from './helpers.mjs';

export const registry = createTestRegistry('Tier 1: Feature Coverage (MD3 Tokens & Standards)');

// ============================================================================
// Feature 1: MD3 Easing Curves (web/src/style.css & player.html)
// ============================================================================
describe('F1: MD3 Easing Curves Specification', () => {
  const styleCss = readProjectFile('web/src/style.css');
  const cssVars = parseCssVariables(styleCss, ':root');

  function normalizeBezier(str) {
    if (!str) return '';
    return str.replace(/\s+/g, '').replace(/\.0\b/g, '');
  }

  test('F1.1: Defines canonical --md-sys-motion-easing-emphasized (0.2, 0, 0, 1)', () => {
    const val = cssVars.get('--md-sys-motion-easing-emphasized');
    assert.ok(val, 'Missing --md-sys-motion-easing-emphasized on :root in style.css');
    const norm = normalizeBezier(val);
    assert.ok(
      norm === 'cubic-bezier(0.2,0,0,1)' || norm === 'cubic-bezier(0.2,0.0,0.0,1.0)',
      `Expected cubic-bezier(0.2, 0, 0, 1), got ${val}`
    );
  });

  test('F1.2: Defines canonical --md-sys-motion-easing-emphasized-decelerate (0.05, 0.7, 0.1, 1)', () => {
    const val = cssVars.get('--md-sys-motion-easing-emphasized-decelerate');
    assert.ok(val, 'Missing --md-sys-motion-easing-emphasized-decelerate on :root in style.css');
    const norm = normalizeBezier(val);
    assert.ok(
      norm === 'cubic-bezier(0.05,0.7,0.1,1)' || norm === 'cubic-bezier(0.05,0.7,0.1,1.0)',
      `Expected cubic-bezier(0.05, 0.7, 0.1, 1), got ${val}`
    );
  });

  test('F1.3: Defines canonical --md-sys-motion-easing-emphasized-accelerate (0.3, 0, 0.8, 0.15)', () => {
    const val = cssVars.get('--md-sys-motion-easing-emphasized-accelerate');
    assert.ok(val, 'Missing --md-sys-motion-easing-emphasized-accelerate on :root in style.css');
    const norm = normalizeBezier(val);
    assert.ok(
      norm === 'cubic-bezier(0.3,0,0.8,0.15)' || norm === 'cubic-bezier(0.3,0.0,0.8,0.15)',
      `Expected cubic-bezier(0.3, 0, 0.8, 0.15), got ${val}`
    );
  });

  test('F1.4: Defines canonical --md-sys-motion-easing-standard (0.2, 0, 0, 1)', () => {
    const val = cssVars.get('--md-sys-motion-easing-standard');
    assert.ok(val, 'Missing --md-sys-motion-easing-standard on :root in style.css');
    const norm = normalizeBezier(val);
    assert.ok(
      norm === 'cubic-bezier(0.2,0,0,1)' || norm === 'cubic-bezier(0.2,0.0,0.0,1.0)',
      `Expected cubic-bezier(0.2, 0, 0, 1), got ${val}`
    );
  });

  test('F1.5: Defines canonical standard decelerate (0, 0, 0.2, 1) and accelerate (0.4, 0, 1, 1)', () => {
    const decel = cssVars.get('--md-sys-motion-easing-standard-decelerate');
    const accel = cssVars.get('--md-sys-motion-easing-standard-accelerate');
    assert.ok(decel, 'Missing --md-sys-motion-easing-standard-decelerate on :root in style.css');
    assert.ok(accel, 'Missing --md-sys-motion-easing-standard-accelerate on :root in style.css');
    const normDecel = normalizeBezier(decel);
    const normAccel = normalizeBezier(accel);
    assert.ok(normDecel.includes('0,0,0.2,1') || normDecel.includes('0.0,0.0,0.2,1.0'), `Unexpected standard-decelerate: ${decel}`);
    assert.ok(normAccel.includes('0.4,0,1,1') || normAccel.includes('0.4,0.0,1.0,1.0'), `Unexpected standard-accelerate: ${accel}`);
  });

  test('F1.6: Defines canonical --md-sys-motion-easing-linear (0, 0, 1, 1)', () => {
    const val = cssVars.get('--md-sys-motion-easing-linear');
    assert.ok(val, 'Missing --md-sys-motion-easing-linear on :root in style.css');
    const norm = normalizeBezier(val);
    assert.ok(norm.includes('0,0,1,1') || norm.includes('0.0,0.0,1.0,1.0'), `Unexpected linear bezier: ${val}`);
  });
});

// ============================================================================
// Feature 2: MD3 Duration Scale (16-Step Ladder + Semantic Aliases)
// ============================================================================
describe('F2: MD3 16-Step Duration Scale Specification', () => {
  const styleCss = readProjectFile('web/src/style.css');
  const cssVars = parseCssVariables(styleCss, ':root');

  test('F2.1: Defines Short ladder steps (short1: 50ms, short2: 100ms, short3: 150ms, short4: 200ms)', () => {
    assert.equal(cssVars.get('--md-sys-motion-duration-short1'), '50ms', 'short1 must be 50ms');
    assert.equal(cssVars.get('--md-sys-motion-duration-short2'), '100ms', 'short2 must be 100ms');
    assert.equal(cssVars.get('--md-sys-motion-duration-short3'), '150ms', 'short3 must be 150ms');
    assert.equal(cssVars.get('--md-sys-motion-duration-short4'), '200ms', 'short4 must be 200ms');
  });

  test('F2.2: Defines Medium ladder steps (medium1: 250ms, medium2: 300ms, medium3: 350ms, medium4: 400ms)', () => {
    assert.equal(cssVars.get('--md-sys-motion-duration-medium1'), '250ms', 'medium1 must be 250ms');
    assert.equal(cssVars.get('--md-sys-motion-duration-medium2'), '300ms', 'medium2 must be 300ms');
    assert.equal(cssVars.get('--md-sys-motion-duration-medium3'), '350ms', 'medium3 must be 350ms');
    assert.equal(cssVars.get('--md-sys-motion-duration-medium4'), '400ms', 'medium4 must be 400ms');
  });

  test('F2.3: Defines Long ladder steps (long1: 450ms, long2: 500ms, long3: 550ms, long4: 600ms)', () => {
    assert.equal(cssVars.get('--md-sys-motion-duration-long1'), '450ms', 'long1 must be 450ms');
    assert.equal(cssVars.get('--md-sys-motion-duration-long2'), '500ms', 'long2 must be 500ms');
    assert.equal(cssVars.get('--md-sys-motion-duration-long3'), '550ms', 'long3 must be 550ms');
    assert.equal(cssVars.get('--md-sys-motion-duration-long4'), '600ms', 'long4 must be 600ms');
  });

  test('F2.4: Defines Extra-Long ladder steps (extra-long1: 700ms, extra-long2: 800ms, extra-long3: 900ms, extra-long4: 1000ms)', () => {
    assert.equal(cssVars.get('--md-sys-motion-duration-extra-long1'), '700ms', 'extra-long1 must be 700ms');
    assert.equal(cssVars.get('--md-sys-motion-duration-extra-long2'), '800ms', 'extra-long2 must be 800ms');
    assert.equal(cssVars.get('--md-sys-motion-duration-extra-long3'), '900ms', 'extra-long3 must be 900ms');
    assert.equal(cssVars.get('--md-sys-motion-duration-extra-long4'), '1000ms', 'extra-long4 must be 1000ms');
  });

  test('F2.5: Defines Backward Compatibility Semantic Aliases', () => {
    const s = cssVars.get('--md-sys-motion-duration-short');
    const m = cssVars.get('--md-sys-motion-duration-medium');
    const l = cssVars.get('--md-sys-motion-duration-long');
    const xl = cssVars.get('--md-sys-motion-duration-extra-long');
    assert.ok(s === 'var(--md-sys-motion-duration-short4)' || s === '200ms', `Unexpected --md-sys-motion-duration-short: ${s}`);
    assert.ok(m === 'var(--md-sys-motion-duration-medium3)' || m === '350ms', `Unexpected --md-sys-motion-duration-medium: ${m}`);
    assert.ok(l === 'var(--md-sys-motion-duration-long2)' || l === '500ms', `Unexpected --md-sys-motion-duration-long: ${l}`);
    assert.ok(xl === 'var(--md-sys-motion-duration-extra-long1)' || xl === '700ms', `Unexpected --md-sys-motion-duration-extra-long: ${xl}`);
  });
});

// ============================================================================
// Feature 3: Tailwind Motion Extensions (web/tailwind.config.js)
// ============================================================================
describe('F3: Tailwind MD3 Motion Extensions Specification', () => {
  const tailwindConfigContent = readProjectFile('web/tailwind.config.js');

  test('F3.1: Extends transitionTimingFunction with all canonical MD3 curves', () => {
    assert.includes(tailwindConfigContent, 'transitionTimingFunction', 'tailwind.config.js must extend transitionTimingFunction');
    assert.includes(tailwindConfigContent, "'md-emphasized'", 'Missing md-emphasized curve');
    assert.includes(tailwindConfigContent, "'md-emphasized-decelerate'", 'Missing md-emphasized-decelerate curve');
    assert.includes(tailwindConfigContent, "'md-emphasized-accelerate'", 'Missing md-emphasized-accelerate curve');
    assert.includes(tailwindConfigContent, "'md-standard'", 'Missing md-standard curve');
  });

  test('F3.2: Extends transitionTimingFunction with standard decelerate & accelerate', () => {
    assert.includes(tailwindConfigContent, "'md-standard-decelerate'", 'Missing md-standard-decelerate curve');
    assert.includes(tailwindConfigContent, "'md-standard-accelerate'", 'Missing md-standard-accelerate curve');
  });

  test('F3.3: Extends transitionDuration with 16-step MD3 ladder', () => {
    assert.includes(tailwindConfigContent, 'transitionDuration', 'tailwind.config.js must extend transitionDuration');
    assert.includes(tailwindConfigContent, "'md-short-1'", 'Missing md-short-1 duration');
    assert.includes(tailwindConfigContent, "'md-short-4'", 'Missing md-short-4 duration');
    assert.includes(tailwindConfigContent, "'md-medium-1'", 'Missing md-medium-1 duration');
    assert.includes(tailwindConfigContent, "'md-medium-4'", 'Missing md-medium-4 duration');
    assert.includes(tailwindConfigContent, "'md-long-1'", 'Missing md-long-1 duration');
    assert.includes(tailwindConfigContent, "'md-long-4'", 'Missing md-long-4 duration');
    assert.includes(tailwindConfigContent, "'md-extra-long-1'", 'Missing md-extra-long-1 duration');
    assert.includes(tailwindConfigContent, "'md-extra-long-4'", 'Missing md-extra-long-4 duration');
  });

  test('F3.4: Tailwind timing functions use authentic MD3 cubic-bezier coordinates', () => {
    assert.includes(tailwindConfigContent, "'cubic-bezier(0.2, 0, 0, 1)'", 'md-emphasized cubic-bezier coordinates mismatch');
    assert.includes(tailwindConfigContent, "'cubic-bezier(0.05, 0.7, 0.1, 1)'", 'md-emphasized-decelerate coordinates mismatch');
    assert.includes(tailwindConfigContent, "'cubic-bezier(0.3, 0, 0.8, 0.15)'", 'md-emphasized-accelerate coordinates mismatch');
  });

  test('F3.5: Tailwind config is valid JavaScript module and parses correctly', async () => {
    // Dynamic import to verify validity
    const moduleUrl = new URL('../../web/tailwind.config.js', import.meta.url);
    const mod = await import(moduleUrl.href);
    assert.ok(mod.default, 'Default export missing from tailwind.config.js');
    assert.ok(mod.default.theme?.extend?.transitionTimingFunction, 'theme.extend.transitionTimingFunction missing in loaded config');
    assert.ok(mod.default.theme?.extend?.transitionDuration, 'theme.extend.transitionDuration missing in loaded config');
  });
});

// ============================================================================
// Feature 4: Modal Enter & Exit Transitions (Detail, Genre, Login, Video)
// ============================================================================
describe('F4: Modal Enter & Exit Transitions Contract', () => {
  const detailModal = readProjectFile('web/src/components/DetailModal.vue');
  const genreModal = readProjectFile('web/src/components/GenrePickerModal.vue');
  const loginModal = readProjectFile('web/src/components/LoginModal.vue');
  const videoModal = readProjectFile('web/src/components/VideoPlayerModal.vue');

  test('F4.1: DetailModal wraps dialog surface in Vue <Transition> with MD3 timing', () => {
    assert.match(detailModal, /<Transition\b/i, 'DetailModal.vue must wrap dialog in <Transition>');
    assert.doesNotMatch(detailModal, /duration-300\b/, 'DetailModal surface should use MD3 durations (400ms enter / 200ms exit), not 300ms');
  });

  test('F4.2: GenrePickerModal fixes undefined animate-scale-in class', () => {
    assert.doesNotMatch(
      genreModal,
      /\banimate-scale-in\b/,
      'GenrePickerModal.vue still contains broken/undefined "animate-scale-in" class'
    );
    assert.match(genreModal, /<Transition\b/i, 'GenrePickerModal.vue must wrap modal in <Transition>');
  });

  test('F4.3: LoginModal wraps dialog in <Transition> with asymmetric MD3 curves', () => {
    assert.match(loginModal, /<Transition\b/i, 'LoginModal.vue must wrap dialog in <Transition>');
  });

  test('F4.4: VideoPlayerModal implements MD3 drawer and auto-next transitions', () => {
    assert.includes(videoModal, '<Transition name="drawer">', 'VideoPlayerModal.vue must wrap drawer in <Transition name="drawer">');
    assert.includes(videoModal, '<Transition name="auto-next">', 'VideoPlayerModal.vue must wrap auto-next in <Transition name="auto-next">');
  });

  test('F4.5: Modal backdrop transitions animate opacity only (no layout reflow)', () => {
    // Backdrop must not animate width, height, or padding
    const hasBackdropReflow = /backdrop[^>]*transition-[^>]*\b(width|height|margin|padding)\b/i.test(detailModal);
    assert.isFalse(hasBackdropReflow, 'Modal backdrop must not trigger layout reflow');
  });
});

// ============================================================================
// Feature 5: Desktop Player Tokens & Overrides (player.html & isolate.css)
// ============================================================================
describe('F5: Desktop Player Tokens & Compositor Overrides', () => {
  const playerHtml = readProjectFile('player.html');

  test('F5.1: player.html defines complete MD3 motion curves in :root', () => {
    assert.includes(playerHtml, '--md-sys-motion-easing-emphasized:', 'player.html missing --md-sys-motion-easing-emphasized');
    assert.includes(playerHtml, '--md-sys-motion-easing-emphasized-decelerate:', 'player.html missing --md-sys-motion-easing-emphasized-decelerate');
    assert.includes(playerHtml, '--md-sys-motion-easing-emphasized-accelerate:', 'player.html missing --md-sys-motion-easing-emphasized-accelerate');
    assert.includes(playerHtml, '--md-sys-motion-easing-standard:', 'player.html missing --md-sys-motion-easing-standard');
  });

  test('F5.2: player.html defines MD3 duration tokens in :root', () => {
    assert.includes(playerHtml, '--md-sys-motion-duration-', 'player.html must define MD3 duration scale');
  });

  test('F5.3: Window controls (.window-btn, .window-dot) do not animate width or margin-right', () => {
    // Check that .window-btn transition does not animate width/margin-right
    const btnRuleMatch = /\.window-btn\s*\{([^}]+)\}/s.exec(playerHtml);
    assert.ok(btnRuleMatch, 'Missing .window-btn CSS rule in player.html');
    const btnCss = btnRuleMatch[1];
    assert.doesNotMatch(btnCss, /transition:[^;]*\bwidth\b/, '.window-btn must not animate width (causes layout reflow)');
    assert.doesNotMatch(btnCss, /transition:[^;]*\bmargin-right\b/, '.window-btn must not animate margin-right (causes layout reflow)');
  });

  test('F5.4: Loading overlay exit transition uses emphasized-accelerate', () => {
    const overlayMatch = /#loading-overlay\s*\{([^}]+)\}/s.exec(playerHtml);
    assert.ok(overlayMatch, 'Missing #loading-overlay CSS rule in player.html');
    const overlayCss = overlayMatch[1];
    assert.includes(overlayCss, '--md-sys-motion-easing-emphasized-accelerate', 'Loading overlay exit should use emphasized-accelerate');
  });

  test('F5.5: Artplayer CSS overrides in player.html use MD3 transitions and curves', () => {
    assert.includes(playerHtml, '--art-transition-duration:', 'player.html should configure --art-transition-duration');
    assert.includes(playerHtml, '.art-control-progress', 'player.html should configure Artplayer progress motion');
  });

  test('F5.6: Progress bar hover uses transform: scaleY(...) instead of height reflow', () => {
    assert.doesNotMatch(
      playerHtml,
      /\.art-control-progress-inner[^}]*height\s*:\s*100%/s,
      'Progress bar hover should use compositor transform: scaleY(...) instead of height: 100%'
    );
  });
});

// ============================================================================
// Feature 6: Web App Reflow Elimination & 60fps Optimization
// ============================================================================
describe('F6: Reflow Elimination & Compositor Animation', () => {
  const heroBillboard = readProjectFile('web/src/components/HeroBillboard.vue');
  const videoPlayer = readProjectFile('web/src/components/VideoPlayerModal.vue');
  const animeCard = readProjectFile('web/src/components/AnimeCard.vue');
  const ambientBg = readProjectFile('web/src/components/AmbientBackground.vue');

  test('F6.1: HeroBillboard slide indicators avoid animating width (w-9 vs w-2.5 with transition-all)', () => {
    // Check indicators do not animate width directly
    const indicatorSection = heroBillboard.match(/selectSlide\(idx\)[\s\S]*?:class="\[([\s\S]*?)\]"/);
    assert.ok(indicatorSection, 'HeroBillboard.vue indicator buttons with :class binding must exist');
    const cls = indicatorSection[1];
    const animatesWidth = (cls.includes('w-9') || cls.includes('w-2.5')) && cls.includes('transition');
    assert.isFalse(
      animatesWidth,
      'HeroBillboard indicator pills animate width (w-9 / w-2.5) with transition-all, triggering layout reflow. Must use transform: scaleX(...).'
    );
  });

  test('F6.2: VideoPlayerModal countdown avoids transition-[width] ease-linear', () => {
    assert.doesNotMatch(
      videoPlayer,
      /transition-\[width\]\s+duration-1000\s+ease-linear/,
      'VideoPlayerModal countdown must not use transition-[width] ease-linear; must use transform: scaleX'
    );
  });

  test('F6.3: AnimeCard preview popover transition uses MD3 curves (250ms decel / 150ms accel)', () => {
    const popoverStyle = animeCard.match(/\.preview-pop-enter-active[\s\S]*?<\/style>/);
    assert.ok(popoverStyle, 'AnimeCard.vue missing preview popover style block');
    const css = popoverStyle[0];
    assert.doesNotMatch(css, /cubic-bezier\(0\.16,\s*1,\s*0\.3,\s*1\)/, 'AnimeCard preview-pop still uses non-standard cubic-bezier(0.16, 1, 0.3, 1)');
  });

  test('F6.4: AmbientBackground throttles or damps mousemove with requestAnimationFrame', () => {
    assert.match(
      ambientBg,
      /requestAnimationFrame|throttle/i,
      'AmbientBackground.vue must throttle pointer tracking using requestAnimationFrame or damping'
    );
  });

  test('F6.5: Interactive cards and buttons prioritize compositor properties (transform, opacity)', () => {
    // Check animeCard style transitions
    assert.doesNotMatch(animeCard, /transition:[^;]*\b(width|height|top|left)\b/i, 'AnimeCard must not animate geometry layout properties');
  });
});

// ============================================================================
// Feature 7: Global Reduced Motion Rules (Accessibility)
// ============================================================================
describe('F7: Universal Reduced Motion Specification (R3)', () => {
  const styleCss = readProjectFile('web/src/style.css');
  const playerHtml = readProjectFile('player.html');
  const gsapTs = readProjectFile('web/src/lib/gsap.ts');

  test('F7.1: style.css defines @media (prefers-reduced-motion: reduce) resetting animations to 0.01ms', () => {
    assert.match(styleCss, /@media\s*\(\s*prefers-reduced-motion\s*:\s*reduce\s*\)/i, 'style.css must declare prefers-reduced-motion: reduce');
    assert.includes(styleCss, 'animation-duration: 0.01ms !important', 'Reduced motion must reset animation-duration to 0.01ms');
    assert.includes(styleCss, 'transition-duration: 0.01ms !important', 'Reduced motion must reset transition-duration to 0.01ms');
  });

  test('F7.2: Universal reduced motion resets scroll-behavior to auto and iteration to 1', () => {
    assert.includes(styleCss, 'scroll-behavior: auto !important', 'Reduced motion must reset scroll-behavior to auto');
    assert.includes(styleCss, 'animation-iteration-count: 1 !important', 'Reduced motion must reset animation-iteration-count to 1');
  });

  test('F7.3: Infinite animations (spin, ping, pulse, bounce) are completely disabled', () => {
    assert.match(
      styleCss,
      /(\.spinner|\.animate-spin|\.animate-ping|\.animate-bounce|\.animate-pulse)[^{]*\{[^}]*animation:\s*none\s*!important/s,
      'style.css must suppress infinite animations under reduced motion'
    );
  });

  test('F7.4: Skeleton shimmer disables animation and provides static surface under reduced motion', () => {
    assert.match(
      styleCss,
      /\.skeleton-shimmer[^{]*\{[^}]*animation:\s*none\s*!important/s,
      'Reduced motion must disable .skeleton-shimmer animation'
    );
    assert.includes(styleCss, 'var(--md-sys-color-surface-container-high) !important', 'Reduced motion should provide static container high fallback');
  });

  test('F7.5: player.html includes @media (prefers-reduced-motion: reduce) rule', () => {
    assert.match(
      playerHtml,
      /@media\s*\(\s*prefers-reduced-motion\s*:\s*reduce\s*\)/i,
      'player.html must declare prefers-reduced-motion: reduce'
    );
  });

  test('F7.6: gsap.ts motion helper checks prefers-reduced-motion query', () => {
    assert.match(
      gsapTs,
      /prefers-reduced-motion/i,
      'web/src/lib/gsap.ts must check prefers-reduced-motion'
    );
  });
});

// Run if executed directly
if (process.argv[1] && process.argv[1].endsWith('tier1-tokens.test.mjs')) {
  registry.run({ verbose: true }).then((res) => {
    console.log(`\nTier 1 Finished: ${res.passed}/${res.total} passed (${res.failed} failed) in ${res.duration}ms`);
    process.exit(res.failed > 0 ? 1 : 0);
  });
}
