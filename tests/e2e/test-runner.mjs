#!/usr/bin/env node

/**
 * NekoStream-CLI E2E Test Runner
 *
 * Executes the complete Material Design 3 motion & animation test suite:
 * - Tier 1: Feature Coverage (MD3 Easing, Durations, Tailwind, Modals, Player, Reflow, Reduced Motion)
 * - Tier 2: Boundary & Corner Cases (Zero, Extreme, Missing Fallbacks, Rapid Unmount, Typo Prevention)
 * - Tier 3: Cross-Feature Interactions (Pairwise Combinations)
 * - Tier 4: Real-World Application Workloads & 60fps Compositor Audit
 *
 * Invocation:
 *   node tests/e2e/test-runner.mjs
 *   node tests/e2e/test-runner.mjs --tier=1
 *   node tests/e2e/test-runner.mjs --verbose
 *   node tests/e2e/test-runner.mjs --bail
 *
 * Exits with code 0 on all tests passing, non-zero (1) on failure.
 */

import { colors } from './helpers.mjs';

const TIERS = [
  { id: 1, name: 'Tier 1: Feature Coverage', file: './tier1-tokens.test.mjs' },
  { id: 2, name: 'Tier 2: Boundary & Corner Cases', file: './tier2-boundaries.test.mjs' },
  { id: 3, name: 'Tier 3: Cross-Feature Interactions', file: './tier3-combinations.test.mjs' },
  { id: 4, name: 'Tier 4: Real-World Workloads', file: './tier4-workloads.test.mjs' },
];

function parseArgs() {
  const args = process.argv.slice(2);
  const options = {
    tiers: [1, 2, 3, 4],
    verbose: false,
    bail: false,
    json: false,
  };

  for (const arg of args) {
    if (arg === '--verbose' || arg === '-v') {
      options.verbose = true;
    } else if (arg === '--bail' || arg === '-b') {
      options.bail = true;
    } else if (arg === '--json') {
      options.json = true;
    } else if (arg.startsWith('--tier=')) {
      const tierVal = arg.split('=')[1];
      options.tiers = tierVal.split(',').map((n) => parseInt(n.trim(), 10)).filter(Boolean);
    } else if (/^[1-4]$/.test(arg)) {
      options.tiers = [parseInt(arg, 10)];
    }
  }

  return options;
}

function pad(str, len, align = 'left') {
  const s = String(str);
  if (s.length >= len) return s.slice(0, len);
  const diff = len - s.length;
  return align === 'right' ? ' '.repeat(diff) + s : s + ' '.repeat(diff);
}

async function main() {
  const options = parseArgs();

  if (!options.json) {
    console.log(`\n${colors.bold}${colors.cyan}========================================================================${colors.reset}`);
    console.log(`${colors.bold}${colors.white}       NekoStream-CLI MD3 Motion & Animation E2E Test Suite            ${colors.reset}`);
    console.log(`${colors.bold}${colors.cyan}========================================================================${colors.reset}`);
    console.log(`${colors.gray}Active Tiers: ${options.tiers.join(', ')} | Verbose: ${options.verbose} | Bail: ${options.bail}${colors.reset}\n`);
  }

  const overall = {
    total: 0,
    passed: 0,
    failed: 0,
    duration: 0,
    tierResults: [],
    allFailures: [],
  };

  const startAll = Date.now();

  for (const tierMeta of TIERS) {
    if (!options.tiers.includes(tierMeta.id)) {
      continue;
    }

    try {
      const mod = await import(tierMeta.file);
      const registry = mod.registry;
      if (!registry) {
        throw new Error(`Module ${tierMeta.file} does not export a test registry`);
      }

      if (!options.json) {
        process.stdout.write(`${colors.bold}Running ${tierMeta.name}...${colors.reset} `);
      }

      const res = await registry.run({ verbose: options.verbose, bail: options.bail });

      overall.total += res.total;
      overall.passed += res.passed;
      overall.failed += res.failed;
      overall.tierResults.push({
        id: tierMeta.id,
        name: registry.name || tierMeta.name,
        total: res.total,
        passed: res.passed,
        failed: res.failed,
        duration: res.duration,
      });

      if (res.failures && res.failures.length > 0) {
        for (const f of res.failures) {
          overall.allFailures.push({
            tier: tierMeta.name,
            ...f,
          });
        }
      }

      if (!options.json) {
        if (res.failed === 0) {
          console.log(`${colors.green}${colors.bold}PASSED${colors.reset} (${res.passed}/${res.total} in ${res.duration}ms)`);
        } else {
          console.log(`${colors.red}${colors.bold}FAILED${colors.reset} (${res.passed}/${res.total} passed, ${res.failed} failed in ${res.duration}ms)`);
        }
      }

      if (options.bail && res.failed > 0) {
        break;
      }
    } catch (err) {
      console.error(`${colors.red}Error executing ${tierMeta.file}:${colors.reset}`, err);
      overall.failed++;
      if (options.bail) break;
    }
  }

  overall.duration = Date.now() - startAll;

  if (options.json) {
    console.log(JSON.stringify(overall, null, 2));
    process.exit(overall.failed > 0 ? 1 : 0);
  }

  // Render Aggregate Summary Table
  console.log(`\n${colors.bold}${colors.white}Aggregate Test Execution Summary:${colors.reset}`);
  console.log('┌' + '─'.repeat(47) + '┬' + '─'.repeat(9) + '┬' + '─'.repeat(10) + '┬' + '─'.repeat(10) + '┬' + '─'.repeat(12) + '┐');
  console.log(`│ ${pad('Test Tier', 45)} │ ${pad('Total', 7, 'right')} │ ${pad('Passed', 8, 'right')} │ ${pad('Failed', 8, 'right')} │ ${pad('Duration', 10, 'right')} │`);
  console.log('├' + '─'.repeat(47) + '┼' + '─'.repeat(9) + '┼' + '─'.repeat(10) + '┼' + '─'.repeat(10) + '┼' + '─'.repeat(12) + '┤');

  for (const tr of overall.tierResults) {
    const statusColor = tr.failed === 0 ? colors.green : colors.yellow;
    console.log(
      `│ ${statusColor}${pad(tr.name, 45)}${colors.reset} │ ${pad(tr.total, 7, 'right')} │ ${colors.green}${pad(tr.passed, 8, 'right')}${colors.reset} │ ${tr.failed > 0 ? colors.red : colors.gray}${pad(tr.failed, 8, 'right')}${colors.reset} │ ${pad(tr.duration + 'ms', 10, 'right')} │`
    );
  }

  console.log('├' + '─'.repeat(47) + '┼' + '─'.repeat(9) + '┼' + '─'.repeat(10) + '┼' + '─'.repeat(10) + '┼' + '─'.repeat(12) + '┤');
  console.log(
    `│ ${colors.bold}${pad('TOTAL OVERALL', 45)}${colors.reset} │ ${colors.bold}${pad(overall.total, 7, 'right')}${colors.reset} │ ${colors.bold}${colors.green}${pad(overall.passed, 8, 'right')}${colors.reset} │ ${colors.bold}${overall.failed > 0 ? colors.red : colors.green}${pad(overall.failed, 8, 'right')}${colors.reset} │ ${colors.bold}${pad(overall.duration + 'ms', 10, 'right')}${colors.reset} │`
  );
  console.log('└' + '─'.repeat(47) + '┴' + '─'.repeat(9) + '┴' + '─'.repeat(10) + '┴' + '─'.repeat(10) + '┴' + '─'.repeat(12) + '┘');

  // Print failure details if any
  if (overall.allFailures.length > 0) {
    console.log(`\n${colors.bold}${colors.red}Discovered Non-Conformances & Implementation Gaps (${overall.allFailures.length} total):${colors.reset}`);
    overall.allFailures.forEach((f, idx) => {
      console.log(`\n  ${colors.red}${idx + 1}. [${f.tier}] ${f.suite} > ${f.test}${colors.reset}`);
      console.log(`     ${colors.gray}Reason:${colors.reset} ${f.error}`);
    });
    console.log(`\n${colors.yellow}${colors.bold}Remediation note:${colors.reset} The above failures define the exact acceptance requirements to be implemented across Milestones M1, M2, and M3.`);
  } else {
    console.log(`\n${colors.bold}${colors.green}✓ ALL TESTS PASSED! Material Design 3 motion & animation suite 100% compliant.${colors.reset}\n`);
  }

  process.exit(overall.failed > 0 ? 1 : 0);
}

main().catch((err) => {
  console.error('Fatal runner error:', err);
  process.exit(1);
});
