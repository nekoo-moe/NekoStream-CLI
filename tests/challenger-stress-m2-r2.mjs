import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { chromium } from 'playwright';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
const ROOT_DIR = path.resolve(__dirname, '..');

let passes = 0;
let fails = 0;
const failureList = [];

function check(condition, desc, errorDetail = '') {
  if (condition) {
    passes++;
    console.log(`  [PASS] ${desc}`);
  } else {
    fails++;
    console.error(`  [FAIL] ${desc} -> ${errorDetail}`);
    failureList.push({ desc, errorDetail });
  }
}

async function runEmpiricalStress() {
  console.log('--- STARTING ADVERSARIAL EMPIRICAL VERIFICATION (M2 R2) ---');

  const playerPath = path.resolve(ROOT_DIR, 'player.html');
  const browser = await chromium.launch({ headless: true });
  const context = await browser.newContext({ viewport: { width: 1280, height: 720 } });
  const page = await context.newPage();

  // Mock electron & node modules
  await page.addInitScript(() => {
    window.__dirname = '.';
    window.__ipcMessages = [];
    window.require = function(mod) {
      if (mod === 'electron') {
        return {
          ipcRenderer: {
            on: () => {},
            send: (ch, ...args) => { window.__ipcMessages.push({ ch, args }); }
          }
        };
      }
      if (mod === 'fs') {
        return {
          readFileSync: () => '/* mock */',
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
      throw new Error('Unknown mod: ' + mod);
    };
  });

  const fileUrl = 'file:///' + playerPath.replace(/\\/g, '/');
  await page.goto(fileUrl, { waitUntil: 'domcontentloaded' });

  // =========================================================================
  // TEST SUITE 1: Loading overlay re-initialization and click blocking
  // =========================================================================
  console.log('\n[Suite 1: Loading Overlay Re-initialization & Click Blocking]');

  // Test 1.1: Verify initial state
  const initialOverlay = await page.evaluate(() => {
    const o = document.getElementById('loading-overlay');
    return {
      display: window.getComputedStyle(o).display,
      opacity: window.getComputedStyle(o).opacity,
      pointerEvents: window.getComputedStyle(o).pointerEvents
    };
  });
  check(initialOverlay.display === 'none', 'Initial overlay display is none');

  // Test 1.2: Trigger rapid re-inits (10 cycles) of iframe loading
  const reinitCycles = await page.evaluate(async () => {
    const results = [];
    const overlay = document.getElementById('loading-overlay');

    for (let i = 0; i < 10; i++) {
      // Simulate initPlayer iframe
      window.initPlayer({ type: 'iframe', url: `https://test.com/ep/${i}` }, '.');

      results.push({
        cycle: i,
        display: overlay.style.display,
        computedDisplay: window.getComputedStyle(overlay).display,
        opacity: overlay.style.opacity,
        computedOpacity: window.getComputedStyle(overlay).opacity
      });

      // Advance clock / fade out
      overlay.style.opacity = '0';
      overlay.style.display = 'none';
    }
    return results;
  });

  for (const r of reinitCycles) {
    check(
      r.computedDisplay === 'flex' && parseFloat(r.computedOpacity) > 0,
      `Cycle ${r.cycle}: Overlay displayed with opacity > 0 (computed: ${r.computedOpacity}, inline: ${r.opacity})`
    );
  }

  // Test 1.3: Click blocking verification
  // When overlay is display: none, buttons underneath MUST be clickable
  await page.evaluate(() => {
    const o = document.getElementById('loading-overlay');
    o.style.opacity = '0';
    o.style.display = 'none';
    window.__ipcMessages = [];
  });
  await page.hover('.window-controls');
  await page.waitForTimeout(100);
  await page.click('#window-minimize');
  const clickedWhenHidden = await page.evaluate(() => window.__ipcMessages.length > 0);
  check(clickedWhenHidden, 'When overlay is hidden (display: none), clicks pass through to window controls');

  // When overlay is display: flex and opacity: 1, it covers screen and blocks clicks underneath
  await page.evaluate(() => {
    const o = document.getElementById('loading-overlay');
    o.style.display = 'flex';
    o.style.opacity = '1';
    window.__ipcMessages = [];
  });
  // Try clicking window controls; should be blocked or hit overlay
  const clickBlocked = await page.evaluate(() => {
    const elAtPoint = document.elementFromPoint(100, 100);
    return elAtPoint.id === 'loading-overlay' || elAtPoint.closest('#loading-overlay') !== null;
  });
  check(clickBlocked, 'When overlay is visible (display: flex, opacity: 1), it legitimately covers viewport as expected');

  // Reset overlay
  await page.evaluate(() => {
    const o = document.getElementById('loading-overlay');
    o.style.display = 'none';
    o.style.opacity = '0';
  });

  // =========================================================================
  // TEST SUITE 2: Live DOM --art-transition-duration with Artplayer injected styles
  // =========================================================================
  console.log('\n[Suite 2: Live DOM --art-transition-duration Resolution]');

  // Initialize live Artplayer
  await page.evaluate(() => {
    window.initPlayer({ type: 'mp4', url: 'https://test.mp4' }, '.');
  });

  const artplayerStyles = await page.evaluate(() => {
    const player = document.querySelector('.art-video-player');
    const computedDur = window.getComputedStyle(player).getPropertyValue('--art-transition-duration').trim();
    
    // Check all style tags in head to inspect Artplayer's injected sheet vs author styles
    const styleTags = Array.from(document.querySelectorAll('style')).map((s, idx) => ({
      idx,
      textPreview: s.textContent.slice(0, 100),
      hasArtDur: s.textContent.includes('--art-transition-duration')
    }));

    return {
      computedDur,
      styleTagsCount: styleTags.length,
      hasPlayer: !!player
    };
  });

  check(artplayerStyles.hasPlayer, 'Artplayer instance created in DOM');
  check(
    artplayerStyles.computedDur === '300ms' || artplayerStyles.computedDur === 'var(--md-sys-motion-duration-medium2, 300ms)',
    `Live DOM --art-transition-duration resolves to 300ms (got: ${artplayerStyles.computedDur})`
  );

  // =========================================================================
  // TEST SUITE 3: Live DOM .art-bottom and .art-controls under reduced motion
  // =========================================================================
  console.log('\n[Suite 3: Live DOM Computed Transitions under Reduced Motion]');

  // Emulate reduced motion
  await page.emulateMedia({ reducedMotion: 'reduce' });

  // Test states:
  // State A: default state
  // State B: hover (.art-hover)
  // State C: controls shown (.art-control-show)
  // State D: both (.art-control-show AND .art-hover)
  const states = [
    { name: 'default', add: [], remove: ['art-hover', 'art-control-show'] },
    { name: 'art-hover', add: ['art-hover'], remove: ['art-control-show'] },
    { name: 'art-control-show', add: ['art-control-show'], remove: ['art-hover'] },
    { name: 'both-hover-and-show', add: ['art-hover', 'art-control-show'], remove: [] }
  ];

  for (const st of states) {
    const res = await page.evaluate((stInfo) => {
      const p = document.querySelector('.art-video-player');
      stInfo.remove.forEach(c => p.classList.remove(c));
      stInfo.add.forEach(c => p.classList.add(c));

      const parseDur = (val) => {
        if (!val) return 0;
        return Math.max(...val.split(',').map(s => {
          s = s.trim();
          if (s.endsWith('ms')) return parseFloat(s);
          if (s.endsWith('s')) return parseFloat(s) * 1000;
          return parseFloat(s);
        }));
      };

      const bottom = document.querySelector('.art-bottom');
      const controls = document.querySelector('.art-controls');
      const progress = document.querySelector('.art-progress');
      const inner = document.querySelector('.art-control-progress-inner');

      const bottomDur = window.getComputedStyle(bottom).transitionDuration;
      const controlsDur = window.getComputedStyle(controls).transitionDuration;
      const progressDur = window.getComputedStyle(progress).transitionDuration;
      const innerDur = window.getComputedStyle(inner).transitionDuration;

      return {
        bottomRaw: bottomDur,
        bottomMs: parseDur(bottomDur),
        controlsRaw: controlsDur,
        controlsMs: parseDur(controlsDur),
        progressRaw: progressDur,
        progressMs: parseDur(progressDur),
        innerRaw: innerDur,
        innerMs: parseDur(innerDur)
      };
    }, st);

    check(
      res.bottomMs <= 0.01,
      `State [${st.name}]: .art-bottom transition-duration <= 0.01ms (computed: ${res.bottomRaw} = ${res.bottomMs}ms)`
    );
    check(
      res.controlsMs <= 0.01,
      `State [${st.name}]: .art-controls transition-duration <= 0.01ms (computed: ${res.controlsRaw} = ${res.controlsMs}ms)`
    );
    check(
      res.progressMs <= 0.01,
      `State [${st.name}]: .art-progress transition-duration <= 0.01ms (computed: ${res.progressRaw} = ${res.progressMs}ms)`
    );
    check(
      res.innerMs <= 0.01,
      `State [${st.name}]: .art-control-progress-inner transition-duration <= 0.01ms (computed: ${res.innerRaw} = ${res.innerMs}ms)`
    );
  }

  // =========================================================================
  // TEST SUITE 4: Standard motion transition verification (Regression check)
  // =========================================================================
  console.log('\n[Suite 4: Standard Motion Transitions (Verify proper non-zero transitions restored)]');

  await page.emulateMedia({ reducedMotion: 'no-preference' });

  const stdTransitions = await page.evaluate(() => {
    const p = document.querySelector('.art-video-player');
    p.classList.remove('art-hover');
    p.classList.add('art-control-show');

    const bottom = document.querySelector('.art-bottom');
    const controls = document.querySelector('.art-controls');
    return {
      bottomDur: window.getComputedStyle(bottom).transitionDuration,
      controlsDur: window.getComputedStyle(controls).transitionDuration
    };
  });

  check(
    stdTransitions.bottomDur.includes('0.4s'),
    `Standard motion: .art-bottom transition restores to 400ms (got: ${stdTransitions.bottomDur})`
  );
  check(
    stdTransitions.controlsDur.includes('0.4s'),
    `Standard motion: .art-controls transition restores to 400ms (got: ${stdTransitions.controlsDur})`
  );

  await context.close();
  await browser.close();

  console.log('\n========================================================================');
  console.log(`Challenger Summary: ${passes} Passed, ${fails} Failed`);
  console.log('========================================================================');

  if (fails > 0) {
    console.error('CHALLENGER ADVERSARIAL FAILURES:');
    failureList.forEach(f => console.error(`  - ${f.desc}: ${f.errorDetail}`));
  }
}

runEmpiricalStress().catch(err => {
  console.error('Fatal challenger error:', err);
  process.exit(1);
});
