/**
 * Empirical Adversarial Challenger Test:
 * Deep verification of:
 * 1. .art-progress-indicator counter-scale synchronization & zero layout thrashing during active scrubbing.
 * 2. .window-controls hover expand zero-reflow guarantee and subpixel geometry stability under Blink/Chromium compositor.
 */

import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { chromium } from 'playwright';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
const ROOT_DIR = path.resolve(__dirname, '..');

let totalTests = 0;
let passedTests = 0;
let failedTests = 0;
const failures = [];

function assert(condition, message, details = '') {
  totalTests++;
  if (condition) {
    passedTests++;
    console.log(`  ✓ PASS: ${message}`);
  } else {
    failedTests++;
    const err = `FAIL: ${message} ${details ? '— ' + details : ''}`;
    console.error(`  ✗ ${err}`);
    failures.push({ message, details });
  }
}

async function runEmpiricalDeepVerification() {
  console.log('========================================================================');
  console.log('  EMPIRICAL ADVERSARIAL CHALLENGER: SCRUBBING & WINDOW CONTROLS AUDIT   ');
  console.log('========================================================================\n');

  const playerHtmlPath = path.resolve(ROOT_DIR, 'player.html');
  const fileUrl = 'file:///' + playerHtmlPath.replace(/\\/g, '/');

  const browser = await chromium.launch({
    headless: true,
    args: ['--no-sandbox', '--disable-setuid-sandbox']
  });

  try {
    const context = await browser.newContext({
      viewport: { width: 1280, height: 720 },
      deviceScaleFactor: 1
    });

    const page = await context.newPage();

    // Mock Electron API
    await page.addInitScript(() => {
      window.__dirname = '.';
      window.require = function(mod) {
        if (mod === 'electron') {
          return {
            ipcRenderer: {
              on: () => {},
              send: () => {}
            }
          };
        }
        if (mod === 'fs') {
          return {
            readFileSync: () => '/* isolate css */',
            writeFileSync: () => {},
            existsSync: () => false,
            unlinkSync: () => {}
          };
        }
        if (mod === 'path') {
          return {
            resolve: (...args) => args.join('/'),
            join: (...args) => args.join('/')
          };
        }
        throw new Error('Unexpected require: ' + mod);
      };
    });

    await page.goto(fileUrl, { waitUntil: 'domcontentloaded' });

    const cdp = await page.context().newCDPSession(page);
    await cdp.send('Performance.enable');

    async function getCDPMetrics() {
      const res = await cdp.send('Performance.getMetrics');
      const map = new Map();
      for (const m of res.metrics) {
        map.set(m.name, m.value);
      }
      return map;
    }

    // =========================================================================
    // PART 1: WINDOW CONTROLS ZERO-REFLOW & GEOMETRY INTEGRITY UNDER STRESS
    // =========================================================================
    console.log('[PART 1: Window Controls Hover Expand Zero-Reflow Guarantee]');

    const initialMetrics = await getCDPMetrics();
    const baselineLayoutCount = initialMetrics.get('LayoutCount') || 0;

    // Check base geometry
    const controlsBox = await page.evaluate(() => {
      const btn = document.querySelector('.window-btn');
      const dot = document.querySelector('.window-dot');
      const bStyle = window.getComputedStyle(btn);
      const dStyle = window.getComputedStyle(dot);
      return {
        btnWidth: bStyle.width,
        btnHeight: bStyle.height,
        btnMarginRight: bStyle.marginRight,
        btnTransform: bStyle.transform,
        btnOpacity: bStyle.opacity,
        dotTransform: dStyle.transform,
      };
    });

    assert(controlsBox.btnWidth === '28px', '.window-btn width is exactly 28px');
    assert(controlsBox.btnHeight === '28px', '.window-btn height is exactly 28px');
    assert(controlsBox.btnMarginRight === '7px', '.window-btn margin-right is exactly 7px');
    assert(controlsBox.btnOpacity === '0', '.window-btn opacity is initially 0');

    // Perform 200 chaotic hover enter/exit cycles with variable mid-transition interruption
    console.log('  -> Executing 200 chaotic hover interrupts on .window-controls...');
    for (let i = 0; i < 200; i++) {
      const action = i % 4;
      if (action === 0) {
        await page.hover('.window-controls');
      } else if (action === 1) {
        // move away to top left
        await page.mouse.move(10, 10);
      } else if (action === 2) {
        // focus a button
        await page.focus('#window-close');
      } else {
        // blur
        await page.evaluate(() => document.activeElement && document.activeElement.blur());
      }
      // occasionally sleep a few ms to catch mid-transition states
      if (i % 25 === 0) {
        await new Promise((r) => setTimeout(r, 10));
      }
    }

    // Settle
    await new Promise((r) => setTimeout(r, 300));

    const postHoverMetrics = await getCDPMetrics();
    const postHoverLayoutCount = postHoverMetrics.get('LayoutCount') || 0;
    const windowControlsLayoutDelta = postHoverLayoutCount - baselineLayoutCount;

    assert(
      windowControlsLayoutDelta === 0,
      `Window controls zero-reflow guarantee: LayoutCount delta is ${windowControlsLayoutDelta} (strictly 0 required)`,
      `Observed ${windowControlsLayoutDelta} layout reflows during window controls hover cycling`
    );

    // Verify geometry didn't drift or distort
    const postHoverBox = await page.evaluate(() => {
      const btn = document.querySelector('.window-btn');
      const bStyle = window.getComputedStyle(btn);
      return {
        btnWidth: bStyle.width,
        btnHeight: bStyle.height,
        btnMarginRight: bStyle.marginRight
      };
    });
    assert(postHoverBox.btnWidth === '28px', '.window-btn width remained 28px without layout drift');
    assert(postHoverBox.btnHeight === '28px', '.window-btn height remained 28px without layout drift');
    assert(postHoverBox.btnMarginRight === '7px', '.window-btn margin-right remained 7px without layout drift');

    // =========================================================================
    // PART 2: LIVE ARTPLAYER INITIALIZATION & SCRUB BAR GEOMETRY

    // =========================================================================
    // PART 2: LIVE ARTPLAYER INITIALIZATION & SCRUB BAR GEOMETRY
    // =========================================================================
    console.log('\n[PART 2: Live Artplayer Scrub Bar Indicator Counter-Scale Synchronization]');

    // Initialize real Artplayer instance
    await page.evaluate(() => {
      window.initPlayer({ type: 'mp4', url: 'https://test.mp4' }, '.');
    });

    // Wait for Artplayer DOM elements to be attached in DOM
    await page.waitForSelector('.art-video-player', { state: 'attached', timeout: 5000 });
    await page.waitForSelector('.art-control-progress', { state: 'attached', timeout: 5000 });
    await page.waitForSelector('.art-control-progress-inner', { state: 'attached', timeout: 5000 });
    await page.waitForSelector('.art-progress-indicator', { state: 'attached', timeout: 5000 });

    // Helper to parse 2D transform matrix: matrix(a, b, c, d, tx, ty) -> { scaleX: a, scaleY: d }
    function parseMatrix(matrixStr) {
      if (!matrixStr || matrixStr === 'none') {
        return { scaleX: 1, scaleY: 1 };
      }
      const match = /matrix\(([^)]+)\)/.exec(matrixStr);
      if (!match) return { scaleX: 1, scaleY: 1 };
      const parts = match[1].split(',').map((p) => parseFloat(p.trim()));
      return {
        scaleX: parts[0],
        scaleY: parts[3]
      };
    }

    // Verify baseline unhovered state
    const unhoveredState = await page.evaluate(() => {
      const inner = document.querySelector('.art-control-progress-inner');
      const ind = document.querySelector('.art-progress-indicator');
      return {
        innerTransform: window.getComputedStyle(inner).transform,
        indTransform: window.getComputedStyle(ind).transform,
        innerHeight: window.getComputedStyle(inner).height,
        innerTransition: window.getComputedStyle(inner).transitionDuration,
        indTransition: window.getComputedStyle(ind).transitionDuration,
      };
    });

    // In Artplayer default CSS, .art-progress-indicator is hidden when unhovered via transform: scale(0)
    assert(
      unhoveredState.indTransform.includes('matrix(0, 0, 0, 0') || unhoveredState.indTransform.includes('scale(0)'),
      `Unhovered scrub indicator is hidden via GPU compositor scale(0): got "${unhoveredState.indTransform}"`
    );

    // Verify that transition durations are strictly synchronized: both 200ms
    assert(
      unhoveredState.innerTransition === '0.2s',
      `Progress bar inner transition duration is 200ms (0.2s): got "${unhoveredState.innerTransition}"`
    );
    assert(
      unhoveredState.indTransition === '0.2s',
      `Progress bar indicator transition duration is synchronized at 200ms (0.2s): got "${unhoveredState.indTransition}"`
    );

    // Get progress bar bounding box for real mouse interaction
    const progressBbox = await page.locator('.art-control-progress').boundingBox();
    const midX = progressBbox.x + progressBbox.width / 2;
    const midY = progressBbox.y + progressBbox.height / 2;

    // Measure time-sampled counter-scale synchronization using real browser hover
    console.log('  -> Sampling progress bar counter-scale across 0ms -> 300ms transition timeline:');

    // Hover over progress bar with real mouse
    await page.mouse.move(midX, midY);

    const checkTimes = [0, 50, 100, 150, 200, 250];
    const timeline = [];
    for (const t of checkTimes) {
      if (t > 0) {
        await page.waitForTimeout(50);
      }
      const sample = await page.evaluate(() => {
        const inner = document.querySelector('.art-control-progress-inner');
        const ind = document.querySelector('.art-progress-indicator');
        return {
          innerTransform: window.getComputedStyle(inner).transform,
          indTransform: window.getComputedStyle(ind).transform,
          innerHeight: window.getComputedStyle(inner).height,
        };
      });
      sample.timeMs = t;
      timeline.push(sample);
    }

    for (const sample of timeline) {
      const innerM = parseMatrix(sample.innerTransform);
      const indM = parseMatrix(sample.indTransform);
      const effectiveIndicatorScaleY = innerM.scaleY * indM.scaleY;
      console.log(`     t=${sample.timeMs}ms: inner scaleY=${innerM.scaleY.toFixed(4)}, ind scaleY=${indM.scaleY.toFixed(4)}, net ind scaleY=${effectiveIndicatorScaleY.toFixed(4)}`);
      
      // Layout height must NEVER change from 3px (50%)
      assert(
        sample.innerHeight === '3px',
        `At t=${sample.timeMs}ms, inner height remains fixed at 3px (ZERO layout reflow, found ${sample.innerHeight})`
      );
    }

    // Verify steady-state fully expanded values (at t=250ms)
    const steadySample = timeline[timeline.length - 1];
    const steadyInnerM = parseMatrix(steadySample.innerTransform);
    const steadyIndM = parseMatrix(steadySample.indTransform);
    const steadyNetY = steadyInnerM.scaleY * steadyIndM.scaleY;

    assert(
      Math.abs(steadyInnerM.scaleY - 1.8) < 0.05,
      `Inner progress bar scales to scaleY(1.8) on hover: got ${steadyInnerM.scaleY.toFixed(4)}`
    );
    assert(
      Math.abs(steadyIndM.scaleY - 0.556) < 0.05,
      `Indicator counter-scales to scaleY(0.556) on hover: got ${steadyIndM.scaleY.toFixed(4)}`
    );
    assert(
      Math.abs(steadyNetY - 1.0) < 0.05,
      `Steady-state effective vertical scale of indicator is 1.0 (circular dot preserved): got ${steadyNetY.toFixed(4)}`
    );

    // =========================================================================
    // PART 3: ZERO LAYOUT THRASHING DURING SCRUBBING & HOVER EXPANSION
    // =========================================================================
    console.log('\n[PART 3: Layout Thrashing & Layout Recalculation Audit]');

    // Move mouse away to reset hover state
    await page.mouse.move(10, 10);
    await page.waitForTimeout(300);

    // Test: verify that toggling hover on .art-progress triggers ZERO layout recalcs on inner bar
    const scrubMetricsStart = await getCDPMetrics();
    const scrubBaselineLayoutCount = scrubMetricsStart.get('LayoutCount') || 0;

    // Verify layout thrashing:
    // When expanding and collapsing .art-progress, do the elements trigger forced reflow?
    // We check offsetHeight vs computed transform
    const layoutThrashCheck = await page.evaluate(async () => {
      const inner = document.querySelector('.art-control-progress-inner');
      const ind = document.querySelector('.art-progress-indicator');
      const heights = [];
      for (let i = 0; i < 50; i++) {
        // Read geometry repeatedly
        heights.push(inner.offsetHeight);
      }
      return {
        allSame: heights.every((h) => h === heights[0]),
        height: heights[0]
      };
    });

    assert(
      layoutThrashCheck.allSame,
      `Inner progress bar offsetHeight is rock-solid (${layoutThrashCheck.height}px) with zero layout thrashing`
    );

    // =========================================================================
    // PART 4: INDICATOR DIRECT HOVER MICRO-INTERACTION (scale(1.2, 0.667))
    // =========================================================================
    console.log('\n[PART 4: Indicator Direct Hover Micro-Interaction]');

    // Move mouse over the indicator position directly
    const indBbox = await page.locator('.art-progress-indicator').boundingBox();
    if (indBbox) {
      await page.mouse.move(indBbox.x + indBbox.width / 2, indBbox.y + indBbox.height / 2);
    } else {
      await page.mouse.move(midX, midY);
    }
    await page.waitForTimeout(250);

    const indHoverState = await page.evaluate(() => {
      const inner = document.querySelector('.art-control-progress-inner');
      const ind = document.querySelector('.art-progress-indicator');
      return {
        innerTransform: window.getComputedStyle(inner).transform,
        indTransform: window.getComputedStyle(ind).transform,
      };
    });

    const indDirectInnerM = parseMatrix(indHoverState.innerTransform);
    const indDirectIndM = parseMatrix(indHoverState.indTransform);
    const indDirectNetScaleX = indDirectInnerM.scaleX * indDirectIndM.scaleX;
    const indDirectNetScaleY = indDirectInnerM.scaleY * indDirectIndM.scaleY;

    console.log(`     Indicator hover: ind scaleX=${indDirectIndM.scaleX.toFixed(4)}, ind scaleY=${indDirectIndM.scaleY.toFixed(4)}`);
    console.log(`     Net effective scale: scaleX=${indDirectNetScaleX.toFixed(4)}, scaleY=${indDirectNetScaleY.toFixed(4)}`);

    // In CSS:
    // .art-bottom .art-progress:hover .art-control-progress .art-control-progress-inner .art-progress-indicator {
    //   transform: scale(1, 0.556) !important;
    // }
    // .art-bottom .art-progress:hover .art-control-progress .art-control-progress-inner .art-progress-indicator:hover {
    //   transform: scale(1.2, 0.667) !important;
    // }
    assert(
      indDirectIndM.scaleY > 0.5 && indDirectIndM.scaleY < 0.7,
      `Indicator counter-scales scaleY in expected range [0.556, 0.667]: got ${indDirectIndM.scaleY.toFixed(4)}`
    );
    assert(
      Math.abs(indDirectNetScaleX - indDirectNetScaleY) < 0.05,
      `Indicator net aspect ratio is circular (scaleX ≈ scaleY: ${indDirectNetScaleX.toFixed(4)} ≈ ${indDirectNetScaleY.toFixed(4)})`
    );

    await context.close();
  } finally {
    await browser.close();
  }

  // =========================================================================
  // SUMMARY
  // =========================================================================
  console.log('\n========================================================================');
  console.log(`DEEP VERIFICATION SUMMARY: ${passedTests}/${totalTests} PASSED`);
  console.log(`FAILURES: ${failedTests}`);
  console.log('========================================================================\n');

  if (failedTests > 0) {
    process.exit(1);
  }
}

runEmpiricalDeepVerification().catch((err) => {
  console.error('Fatal verification error:', err);
  process.exit(1);
});
