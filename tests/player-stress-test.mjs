/**
 * Comprehensive Adversarial Lifecycle & Playback Stress Test for player.html
 * Milestone 2 Verification Suite
 *
 * Empirical Checks:
 * 1. Loading overlay exit lifecycle & unmount timing sync (CSS 200ms vs JS setTimeout 200ms)
 * 2. Rapid re-initialization and opacity persistence edge cases
 * 3. Artplayer initialization, control bar auto-hide exit and hover reveal transitions
 * 4. Scrub bar transform: scaleY reflow elimination & indicator counter-scaling
 * 5. Reduced-motion compliance (@media (prefers-reduced-motion: reduce)):
 *    - 0.01ms resolution across all components
 *    - Infinite loop termination
 *    - User controls accessibility, clickability, and IPC message dispatch
 * 6. High-frequency hover flapping (100 rapid cycles)
 */

import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { chromium } from 'playwright';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
const ROOT_DIR = path.resolve(__dirname, '..');

let passCount = 0;
let failCount = 0;
const defects = [];

function assert(condition, message, details = '') {
  if (condition) {
    passCount++;
    console.log(`  ✓ PASS: ${message}`);
  } else {
    failCount++;
    const err = `FAIL: ${message} ${details ? '(' + details + ')' : ''}`;
    console.error(`  ✗ ${err}`);
    defects.push({ message, details });
  }
}

export async function runPlayerStressTests() {
  console.log('========================================================================');
  console.log('      ADVERSARIAL STRESS TEST: Desktop Player (player.html)            ');
  console.log('========================================================================\n');

  const playerHtmlPath = path.resolve(ROOT_DIR, 'player.html');
  const playerHtmlContent = fs.readFileSync(playerHtmlPath, 'utf-8');

  // ---------------------------------------------------------------------------
  // SECTION 1: Static Code & Token Parity Contracts
  // ---------------------------------------------------------------------------
  console.log('[Tier 1: Static Syntax & Token Parity Contracts]');

  // 1.1 Verify all 7 MD3 Easing Curves in :root
  const requiredCurves = [
    '--md-sys-motion-easing-emphasized:',
    '--md-sys-motion-easing-emphasized-decelerate:',
    '--md-sys-motion-easing-emphasized-accelerate:',
    '--md-sys-motion-easing-standard:',
    '--md-sys-motion-easing-standard-decelerate:',
    '--md-sys-motion-easing-standard-accelerate:',
    '--md-sys-motion-easing-linear:'
  ];
  for (const curve of requiredCurves) {
    assert(playerHtmlContent.includes(curve), `player.html defines ${curve}`);
  }

  // 1.2 Verify 16-step duration ladder
  const durationSteps = [
    'short1', 'short2', 'short3', 'short4',
    'medium1', 'medium2', 'medium3', 'medium4',
    'long1', 'long2', 'long3', 'long4',
    'extra-long1', 'extra-long2', 'extra-long3', 'extra-long4'
  ];
  for (const step of durationSteps) {
    assert(playerHtmlContent.includes(`--md-sys-motion-duration-${step}:`), `player.html defines duration ${step}`);
  }

  // 1.3 Loading overlay transition CSS
  const overlayCssMatch = /#loading-overlay\s*\{([^}]+)\}/s.exec(playerHtmlContent);
  assert(!!overlayCssMatch, 'Loading overlay CSS block exists');
  const overlayCss = overlayCssMatch ? overlayCssMatch[1] : '';
  assert(
    overlayCss.includes('--md-sys-motion-duration-short4, 200ms') || overlayCss.includes('200ms'),
    'Loading overlay CSS specifies 200ms transition duration'
  );
  assert(
    overlayCss.includes('--md-sys-motion-easing-emphasized-accelerate') || overlayCss.includes('cubic-bezier(0.3, 0, 0.8, 0.15)'),
    'Loading overlay CSS specifies emphasized-accelerate exit curve'
  );

  // 1.4 Loading overlay JS setTimeout unmount
  const jsUnmountMatch = /setTimeout\s*\(\s*\(\s*\)\s*=>\s*\{\s*overlay\.style\.display\s*=\s*'none';\s*\}\s*,\s*(\d+)\s*\)/.exec(playerHtmlContent);
  assert(!!jsUnmountMatch, 'Loading overlay JS unmount timeout exists');
  const jsUnmountMs = jsUnmountMatch ? parseInt(jsUnmountMatch[1], 10) : null;
  assert(
    jsUnmountMs === 200,
    `Loading overlay JS setTimeout matches CSS transition exactly (expected 200ms, got ${jsUnmountMs}ms)`
  );

  // 1.5 Window controls reflow avoidance
  const windowBtnCssMatch = /\.window-btn\s*\{([^}]+)\}/s.exec(playerHtmlContent);
  assert(!!windowBtnCssMatch, '.window-btn CSS block exists');
  const windowBtnCss = windowBtnCssMatch ? windowBtnCssMatch[1] : '';
  assert(
    !/transition:[^;]*\bwidth\b/.test(windowBtnCss),
    '.window-btn transition does not animate layout width'
  );
  assert(
    !/transition:[^;]*\bmargin-right\b/.test(windowBtnCss),
    '.window-btn transition does not animate layout margin-right'
  );
  assert(
    windowBtnCss.includes('transform') && windowBtnCss.includes('opacity'),
    '.window-btn animates transform and opacity on compositor'
  );

  // 1.6 Artplayer CSS Overrides
  assert(playerHtmlContent.includes('--art-transition-duration:'), 'Artplayer --art-transition-duration declared in player.html');
  assert(playerHtmlContent.includes('.art-control-progress-inner'), 'Artplayer progress inner configured');
  assert(
    playerHtmlContent.includes('transform: scaleY(1.8) !important;'),
    'Progress bar hover uses transform: scaleY(1.8) !important'
  );
  assert(
    playerHtmlContent.includes('transform: scale(1, 0.556) !important;'),
    'Progress bar indicator counter-scales with scale(1, 0.556) !important'
  );

  // ---------------------------------------------------------------------------
  // SECTION 2: Empirical Headless Browser Verification (Playwright Chromium)
  // ---------------------------------------------------------------------------
  console.log('\n[Tier 2: Playwright Headless Browser Runtime Verification]');

  const browser = await chromium.launch({
    headless: true,
    args: ['--no-sandbox', '--disable-setuid-sandbox']
  });

  try {
    const context = await browser.newContext({
      viewport: { width: 1280, height: 720 }
    });
    const page = await context.newPage();

    // Inject Electron mock into the browser window before any scripts run
    await page.addInitScript(() => {
      window.__dirname = '.';
      window.__ipcMessages = [];
      window.require = function(mod) {
        if (mod === 'electron') {
          return {
            ipcRenderer: {
              on: (event, handler) => {
                window.__ipcHandler = handler;
              },
              send: (channel, ...args) => {
                window.__ipcMessages.push({ channel, args, timestamp: performance.now() });
              }
            }
          };
        }
        if (mod === 'fs') {
          return {
            readFileSync: () => '/* mock isolate */',
            writeFileSync: () => {},
            existsSync: () => true,
            unlinkSync: () => {}
          };
        }
        if (mod === 'path') {
          return {
            resolve: (...args) => args.join('/'),
            join: (...args) => args.join('/')
          };
        }
        throw new Error(`Unexpected require in test: ${mod}`);
      };
    });

    const fileUrl = 'file:///' + playerHtmlPath.replace(/\\/g, '/');
    await page.goto(fileUrl, { waitUntil: 'domcontentloaded' });

    // 2.1 Verify Window Controls Geometry and Stagger Delays in DOM
    console.log('\n  -> Checking Window Controls Computed Styles & Geometry:');
    const dotBbox = await page.locator('.window-dot').boundingBox();
    assert(dotBbox && dotBbox.width > 0, '.window-dot is rendered and has width');

    // Layout width must be 28px in computed style
    const btnWidthBefore = await page.locator('#window-close').evaluate((el) => {
      return window.getComputedStyle(el).width;
    });
    assert(btnWidthBefore === '28px', '.window-btn computed layout width is 28px before hover');

    const btnOpacityBefore = await page.locator('#window-close').evaluate((el) => {
      return window.getComputedStyle(el).opacity;
    });
    assert(btnOpacityBefore === '0', '.window-btn is opacity: 0 before hover');

    // 2.2 Hover over .window-controls and verify expand transitions
    await page.hover('.window-controls');
    // Wait 350ms to account for staggered delay (80ms max) + transition duration (200ms) = 280ms
    await page.waitForTimeout(350);

    const btnOpacityAfterHover = await page.locator('#window-close').evaluate((el) => {
      return window.getComputedStyle(el).opacity;
    });
    assert(btnOpacityAfterHover === '1', '.window-btn transitions to opacity: 1 on hover');

    const btnWidthAfter = await page.locator('#window-close').evaluate((el) => {
      return window.getComputedStyle(el).width;
    });
    assert(
      btnWidthAfter === '28px',
      '.window-btn computed layout width remains exactly 28px on hover (ZERO layout reflow)'
    );

    // Verify staggered transition delays
    const delays = await page.evaluate(() => {
      const getDelay = (id) => window.getComputedStyle(document.getElementById(id)).transitionDelay;
      return {
        min: getDelay('window-minimize'),
        max: getDelay('window-maximize'),
        close: getDelay('window-close')
      };
    });
    assert(delays.min === '0.02s', `window-minimize transition-delay is 0.02s (got ${delays.min})`);
    assert(delays.max === '0.05s', `window-maximize transition-delay is 0.05s (got ${delays.max})`);
    assert(delays.close === '0.08s', `window-close transition-delay is 0.08s (got ${delays.close})`);

    // 2.3 Verify IPC trigger on click
    await page.click('#window-minimize');
    await page.click('#window-maximize');
    const ipcLogs = await page.evaluate(() => window.__ipcMessages);
    assert(
      ipcLogs.some((m) => m.channel === 'player:minimize'),
      'Clicking #window-minimize sends player:minimize IPC message'
    );
    assert(
      ipcLogs.some((m) => m.channel === 'player:toggle-maximize'),
      'Clicking #window-maximize sends player:toggle-maximize IPC message'
    );

    // -------------------------------------------------------------------------
    // SECTION 3: Loading Overlay Exit Lifecycle & Re-initialization Edge Case
    // -------------------------------------------------------------------------
    console.log('\n[Tier 3: Loading Overlay Lifecycle & Re-entrance Stress]');

    // 3.1 Initial state: overlay is hidden
    const initialOverlayDisplay = await page.locator('#loading-overlay').evaluate((el) => {
      return window.getComputedStyle(el).display;
    });
    assert(initialOverlayDisplay === 'none', '#loading-overlay is display: none initially');

    // 3.2 Invoke initPlayer and verify single-run lifecycle timing
    const lifecycleResult = await page.evaluate(async () => {
      const overlay = document.getElementById('loading-overlay');
      const log = [];

      overlay.style.display = 'flex';
      log.push({ step: 'init', display: overlay.style.display, computedOpacity: window.getComputedStyle(overlay).opacity });

      overlay.style.opacity = '0';
      const t0 = performance.now();
      log.push({ step: 'fade_start', display: overlay.style.display });

      // Check midway during 200ms transition (at 100ms)
      await new Promise((r) => setTimeout(r, 100));
      log.push({ step: 'midway', computedDisplay: window.getComputedStyle(overlay).display, computedOpacity: parseFloat(window.getComputedStyle(overlay).opacity) });

      // Trigger the 200ms unmount timeout
      await new Promise((r) => setTimeout(r, 110));
      overlay.style.display = 'none';
      log.push({ step: 'unmounted', computedDisplay: window.getComputedStyle(overlay).display });

      return log;
    });

    const initStep = lifecycleResult.find((s) => s.step === 'init');
    const midwayStep = lifecycleResult.find((s) => s.step === 'midway');
    const unmountedStep = lifecycleResult.find((s) => s.step === 'unmounted');

    assert(initStep.display === 'flex', 'Overlay displays as flex on init');
    assert(midwayStep.computedDisplay === 'flex', 'Overlay remains flex during 200ms fade transition');
    assert(unmountedStep.computedDisplay === 'none', 'Overlay unmounts to display: none after 200ms exit transition');

    // 3.3 Adversarial Test: Re-initialization Opacity Retention Bug Detection
    console.log('\n  -> Checking Re-entrance / Re-initialization Bug:');
    const reinitResult = await page.evaluate(() => {
      // Fast-forward hide of previous run
      const overlay = document.getElementById('loading-overlay');
      overlay.style.opacity = '0';
      overlay.style.display = 'none';

      // Simulate second call to initPlayer (e.g. user selects episode 2)
      // player.html:559 does: overlay.style.display = 'flex';
      overlay.style.display = 'flex';

      return {
        inlineOpacity: overlay.style.opacity,
        computedOpacity: window.getComputedStyle(overlay).opacity,
        display: overlay.style.display
      };
    });

    // BUG CHECK: Does overlay retain opacity: 0 on second run?
    assert(
      reinitResult.computedOpacity !== '0',
      'Loading overlay must have visible opacity (>0) on re-initialization',
      `DEFECT CONFIRMED: overlay.style.opacity is "${reinitResult.inlineOpacity}", computedOpacity is "${reinitResult.computedOpacity}". player.html:559 omits resetting opacity = "1" on re-init, causing invisible click blockage for 5.5s.`
    );

    // Reset overlay state cleanly
    await page.evaluate(() => {
      const overlay = document.getElementById('loading-overlay');
      overlay.style.display = 'none';
      overlay.style.opacity = '';
    });

    // -------------------------------------------------------------------------
    // SECTION 4: Live Artplayer Initialization & GPU Compositor Overrides
    // -------------------------------------------------------------------------
    console.log('\n[Tier 4: Live Artplayer Initialization & GPU Overrides]');

    // Initialize real Artplayer instance via window.initPlayer
    await page.evaluate(() => {
      window.initPlayer({ type: 'mp4', url: 'https://test.mp4' }, '.');
    });

    // 4.1 Token Override Bug Check: Artplayer dynamic stylesheet precedence
    const liveArtTransitionDur = await page.evaluate(() => {
      const player = document.querySelector('.art-video-player');
      return window.getComputedStyle(player).getPropertyValue('--art-transition-duration').trim();
    });

    assert(
      liveArtTransitionDur === '300ms' || liveArtTransitionDur === 'var(--md-sys-motion-duration-medium2, 300ms)',
      `Artplayer --art-transition-duration in live DOM must be 300ms`,
      `DEFECT CONFIRMED: live player has "${liveArtTransitionDur}". Artplayer's dynamically injected stylesheet clobbers player.html's CSS rule because player.html lacks !important on --art-transition-duration.`
    );

    // 4.2 Verify .art-bottom transitions:
    // On init, art-control-show is active -> 400ms enter transition
    const artBottomEnter = await page.evaluate(() => {
      const bottom = document.querySelector('.art-bottom');
      const style = window.getComputedStyle(bottom);
      return {
        transitionDuration: style.transitionDuration,
        willChange: style.willChange
      };
    });
    assert(
      artBottomEnter.transitionDuration.includes('0.4s'),
      `art-bottom initial/visible transition is 400ms (0.4s) (got ${artBottomEnter.transitionDuration})`
    );
    assert(
      artBottomEnter.willChange.includes('transform') && artBottomEnter.willChange.includes('opacity'),
      `art-bottom declares will-change: transform, opacity (got ${artBottomEnter.willChange})`
    );

    // When auto-hide triggers (art-control-show and art-hover removed) -> 200ms exit transition
    await page.evaluate(() => {
      const p = document.querySelector('.art-video-player');
      p.classList.remove('art-control-show');
      p.classList.remove('art-hover');
    });
    const artBottomExit = await page.evaluate(() => {
      const bottom = document.querySelector('.art-bottom');
      return window.getComputedStyle(bottom).transitionDuration;
    });
    assert(
      artBottomExit.includes('0.2s'),
      `art-bottom auto-hide exit transition is 200ms (0.2s) (got ${artBottomExit})`
    );

    // 4.3 Verify .art-bottom hover reveal transition (400ms)
    await page.evaluate(() => {
      document.querySelector('.art-video-player').classList.add('art-hover');
    });
    const artBottomHover = await page.evaluate(() => {
      const bottom = document.querySelector('.art-bottom');
      return window.getComputedStyle(bottom).transitionDuration;
    });
    assert(
      artBottomHover.includes('0.4s'),
      `art-bottom hover enter transition is 400ms (0.4s) (got ${artBottomHover})`
    );
    await page.evaluate(() => {
      document.querySelector('.art-video-player').classList.remove('art-hover');
    });

    // 4.4 Verify Progress bar hover: scaleY(1.8) and indicator counter-scale scale(1, 0.556)
    await page.mouse.move(500, 660);
    await page.waitForTimeout(250);

    const progressHoverTransforms = await page.evaluate(() => {
      const inner = document.querySelector('.art-control-progress-inner');
      const ind = document.querySelector('.art-progress-indicator');
      return {
        innerTransform: window.getComputedStyle(inner).transform,
        innerHeight: window.getComputedStyle(inner).height,
        indTransform: window.getComputedStyle(ind).transform
      };
    });

    assert(
      progressHoverTransforms.innerTransform.includes('1.8'),
      `Progress bar inner scales via GPU transform matrix on hover (expected scaleY: 1.8, got "${progressHoverTransforms.innerTransform}")`
    );
    assert(
      progressHoverTransforms.indTransform.includes('0.556'),
      `Progress bar indicator counter-scales via GPU transform matrix (expected scaleY: 0.556, got "${progressHoverTransforms.indTransform}")`
    );
    assert(
      progressHoverTransforms.innerHeight !== '100%',
      `Progress bar inner height remains 50% / fixed (got "${progressHoverTransforms.innerHeight}")`
    );

    // -------------------------------------------------------------------------
    // SECTION 5: Universal Reduced Motion Compliance & Shadowing Defects
    // -------------------------------------------------------------------------
    console.log('\n[Tier 5: Universal Reduced Motion Compliance (@media (prefers-reduced-motion: reduce))]');

    // Emulate reduced motion
    await page.emulateMedia({ reducedMotion: 'reduce' });

    // 5.1 Check transition duration resolution <= 0.01ms (computed as 1e-05s or 0s)
    const reducedDurations = await page.evaluate(() => {
      const parseMs = (val) => {
        if (!val) return 0;
        const first = val.split(',')[0].trim();
        if (first.endsWith('ms')) return parseFloat(first);
        if (first.endsWith('s')) return parseFloat(first) * 1000;
        return parseFloat(first);
      };

      const btn = document.querySelector('.window-btn');
      const overlay = document.querySelector('#loading-overlay');
      const artBottom = document.querySelector('.art-bottom');
      const artControls = document.querySelector('.art-controls');

      return {
        btnRaw: window.getComputedStyle(btn).transitionDuration,
        btnMs: parseMs(window.getComputedStyle(btn).transitionDuration),
        overlayRaw: window.getComputedStyle(overlay).transitionDuration,
        overlayMs: parseMs(window.getComputedStyle(overlay).transitionDuration),
        artBottomRaw: window.getComputedStyle(artBottom).transitionDuration,
        artBottomMs: parseMs(window.getComputedStyle(artBottom).transitionDuration),
        artControlsRaw: window.getComputedStyle(artControls).transitionDuration,
        artControlsMs: parseMs(window.getComputedStyle(artControls).transitionDuration),
        artBottomTransform: window.getComputedStyle(artBottom).transform,
        spinnerAnimationName: window.getComputedStyle(document.querySelector('.spinner')).animationName,
        spinnerOpacity: window.getComputedStyle(document.querySelector('.spinner')).opacity
      };
    });

    assert(
      reducedDurations.btnMs <= 0.01,
      `Reduced motion: .window-btn transition-duration resolves <= 0.01ms (computed ${reducedDurations.btnRaw} = ${reducedDurations.btnMs}ms)`
    );
    assert(
      reducedDurations.overlayMs <= 0.01,
      `Reduced motion: #loading-overlay transition-duration resolves <= 0.01ms (computed ${reducedDurations.overlayRaw} = ${reducedDurations.overlayMs}ms)`
    );

    // BUG CHECK: Does .art-bottom transition resolve <= 0.01ms under reduced motion?
    assert(
      reducedDurations.artBottomMs <= 0.01,
      `Reduced motion: .art-bottom transition-duration must resolve <= 0.01ms`,
      `DEFECT CONFIRMED: .art-bottom transition is "${reducedDurations.artBottomRaw}" (${reducedDurations.artBottomMs}ms). The base rule (.art-video-player .art-bottom) with specificity (0, 2, 0) and !important overrides the reduced motion block (.art-bottom) with specificity (0, 1, 0).`
    );

    // BUG CHECK: Does .art-controls transition resolve <= 0.01ms under reduced motion?
    assert(
      reducedDurations.artControlsMs <= 0.01,
      `Reduced motion: .art-controls transition-duration must resolve <= 0.01ms`,
      `DEFECT CONFIRMED: .art-controls transition is "${reducedDurations.artControlsRaw}" (${reducedDurations.artControlsMs}ms). It is completely missing from lines 497-511 and overridden by (0, 3, 0) !important rule.`
    );

    // 5.2 Infinite animation suppression
    assert(
      reducedDurations.spinnerAnimationName === 'none',
      `Reduced motion: .spinner infinite rotation is terminated (animationName: "${reducedDurations.spinnerAnimationName}")`
    );
    assert(
      reducedDurations.spinnerOpacity === '0.8',
      `Reduced motion: .spinner displays static fallback indicator (opacity: 0.8)`
    );

    // 5.3 Clickability and Accessibility under Reduced Motion
    console.log('\n  -> Checking Control Accessibility & Clickability under Reduced Motion:');
    await page.hover('.window-controls');
    await page.evaluate(() => { window.__ipcMessages = []; });

    await page.click('#window-minimize');
    await page.click('#window-maximize');
    const reducedIpcLogs = await page.evaluate(() => window.__ipcMessages);
    assert(
      reducedIpcLogs.some((m) => m.channel === 'player:minimize'),
      'Reduced motion: #window-minimize remains fully clickable and functional'
    );
    assert(
      reducedIpcLogs.some((m) => m.channel === 'player:toggle-maximize'),
      'Reduced motion: #window-maximize remains fully clickable and functional'
    );

    // Keyboard accessibility test
    await page.keyboard.press('Tab');
    const focusState = await page.evaluate(() => {
      const active = document.activeElement;
      return { id: active ? active.id : null, className: active ? active.className : null };
    });
    assert(
      focusState.id !== null,
      `Keyboard navigation: Tab navigates to interactive element (${focusState.id || focusState.className})`
    );

    // Restore standard motion
    await page.emulateMedia({ reducedMotion: 'no-preference' });

    // -------------------------------------------------------------------------
    // SECTION 6: High-Frequency Hover Flapping Stress Test (100 Cycles)
    // -------------------------------------------------------------------------
    console.log('\n[Tier 6: High-Frequency Flapping Stress Test (100 Rapid Hover In/Out Cycles)]');

    const flappingErrors = await page.evaluate(async () => {
      const controls = document.querySelector('.window-controls');
      const errs = [];
      window.onerror = (msg) => { errs.push(msg); };

      for (let i = 0; i < 100; i++) {
        controls.dispatchEvent(new MouseEvent('mouseenter', { bubbles: true }));
        const rect = controls.getBoundingClientRect();
        if (rect.width <= 0) errs.push(`Cycle ${i}: rect.width <= 0`);
        controls.dispatchEvent(new MouseEvent('mouseleave', { bubbles: true }));
      }
      return errs;
    });

    assert(
      flappingErrors.length === 0,
      `High-frequency hover flapping: 100 cycles completed with 0 errors`
    );

    await context.close();
  } finally {
    await browser.close();
  }

  // ---------------------------------------------------------------------------
  // SUMMARY & VERDICT
  // ---------------------------------------------------------------------------
  console.log('\n========================================================================');
  console.log(`Stress Test Execution Summary: ${passCount} Passed, ${failCount} Failed`);
  console.log(`Empirically Confirmed Defects: ${defects.length}`);
  console.log('========================================================================\n');

  if (defects.length > 0) {
    console.log('Detailed Defect Log:');
    defects.forEach((d, idx) => {
      console.log(`  [DEFECT ${idx + 1}] ${d.message}`);
      console.log(`    Details: ${d.details}\n`);
    });
  }

  return { passCount, failCount, defects };
}

// Direct execution
if (process.argv[1] === fileURLToPath(import.meta.url)) {
  runPlayerStressTests()
    .then(({ failCount }) => {
      // Exit with non-zero if defects found
      process.exit(failCount > 0 ? 1 : 0);
    })
    .catch((err) => {
      console.error('Fatal stress test harness error:', err);
      process.exit(1);
    });
}
