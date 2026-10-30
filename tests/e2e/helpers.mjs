import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
export const ROOT_DIR = path.resolve(__dirname, '../..');

// ============================================================================
// ANSI Color Formatting
// ============================================================================
export const colors = {
  reset: '\x1b[0m',
  bold: '\x1b[1m',
  dim: '\x1b[2m',
  italic: '\x1b[3m',
  red: '\x1b[31m',
  green: '\x1b[32m',
  yellow: '\x1b[33m',
  blue: '\x1b[34m',
  magenta: '\x1b[35m',
  cyan: '\x1b[36m',
  white: '\x1b[37m',
  gray: '\x1b[90m',
  bgRed: '\x1b[41m',
  bgGreen: '\x1b[42m',
  bgYellow: '\x1b[43m',
  bgCyan: '\x1b[46m',
};

// ============================================================================
// Lightweight Test Registry & Runner Harness
// ============================================================================
class TestContext {
  constructor(name) {
    this.name = name;
    this.suites = [];
    this.currentSuite = null;
  }

  describe(name, fn) {
    const suite = {
      name,
      tests: [],
      beforeAll: [],
      afterAll: [],
    };
    this.suites.push(suite);
    const prev = this.currentSuite;
    this.currentSuite = suite;
    fn();
    this.currentSuite = prev;
  }

  test(name, fn) {
    if (!this.currentSuite) {
      this.describe('Default Suite', () => {
        this.currentSuite.tests.push({ name, fn });
      });
    } else {
      this.currentSuite.tests.push({ name, fn });
    }
  }

  async run(options = {}) {
    const { verbose = false, bail = false } = options;
    const results = {
      name: this.name,
      total: 0,
      passed: 0,
      failed: 0,
      duration: 0,
      failures: [],
    };

    const startOverall = Date.now();

    for (const suite of this.suites) {
      if (verbose) {
        console.log(`\n  ${colors.bold}${colors.cyan}${suite.name}${colors.reset}`);
      }

      for (const t of suite.tests) {
        results.total++;
        const testStart = Date.now();
        try {
          await t.fn();
          const duration = Date.now() - testStart;
          results.passed++;
          if (verbose) {
            console.log(`    ${colors.green}✓${colors.reset} ${t.name} ${colors.gray}(${duration}ms)${colors.reset}`);
          }
        } catch (err) {
          const duration = Date.now() - testStart;
          results.failed++;
          const failureInfo = {
            suite: suite.name,
            test: t.name,
            error: err.message || String(err),
            stack: err.stack,
            duration,
          };
          results.failures.push(failureInfo);
          if (verbose) {
            console.log(`    ${colors.red}✗${colors.reset} ${t.name} ${colors.gray}(${duration}ms)${colors.reset}`);
            console.log(`      ${colors.red}${err.message}${colors.reset}`);
          }
          if (bail) {
            results.duration = Date.now() - startOverall;
            return results;
          }
        }
      }
    }

    results.duration = Date.now() - startOverall;
    return results;
  }
}

let activeRegistry = null;

export function createTestRegistry(name = 'Test Suite') {
  activeRegistry = new TestContext(name);
  return activeRegistry;
}

export function getActiveRegistry() {
  if (!activeRegistry) {
    activeRegistry = new TestContext('Default Test Suite');
  }
  return activeRegistry;
}

export function describe(name, fn) {
  getActiveRegistry().describe(name, fn);
}

export function test(name, fn) {
  getActiveRegistry().test(name, fn);
}

export const it = test;

// ============================================================================
// Assertion Utilities
// ============================================================================
export const assert = {
  ok(val, message) {
    if (!val) {
      throw new Error(message || `Expected truthy value, but received: ${JSON.stringify(val)}`);
    }
  },
  equal(actual, expected, message) {
    if (actual !== expected) {
      throw new Error(message || `Expected ${JSON.stringify(expected)}, but got ${JSON.stringify(actual)}`);
    }
  },
  notEqual(actual, expected, message) {
    if (actual === expected) {
      throw new Error(message || `Expected value not to equal ${JSON.stringify(expected)}`);
    }
  },
  match(actual, regex, message) {
    if (typeof actual !== 'string' || !regex.test(actual)) {
      throw new Error(message || `Value does not match regex ${regex}: ${actual?.slice ? actual.slice(0, 100) : actual}`);
    }
  },
  doesNotMatch(actual, regex, message) {
    if (typeof actual === 'string' && regex.test(actual)) {
      throw new Error(message || `Value should NOT match regex ${regex}: ${actual.slice(0, 100)}`);
    }
  },
  includes(actual, substr, message) {
    if (!actual || !actual.includes(substr)) {
      throw new Error(message || `Expected substring ${JSON.stringify(substr)} not found in target content`);
    }
  },
  doesNotInclude(actual, substr, message) {
    if (actual && actual.includes(substr)) {
      throw new Error(message || `Target content unexpectedly contains substring ${JSON.stringify(substr)}`);
    }
  },
  isTrue(val, message) {
    if (val !== true) {
      throw new Error(message || `Expected true, received ${val}`);
    }
  },
  isFalse(val, message) {
    if (val !== false) {
      throw new Error(message || `Expected false, received ${val}`);
    }
  },
  throws(fn, message) {
    let threw = false;
    try {
      fn();
    } catch {
      threw = true;
    }
    if (!threw) {
      throw new Error(message || 'Expected function to throw error, but it did not throw');
    }
  },
};

export function expect(actual) {
  return {
    toBe(expected) {
      assert.equal(actual, expected);
    },
    toEqual(expected) {
      assert.equal(actual, expected);
    },
    toBeTruthy() {
      assert.ok(actual);
    },
    toBeFalsy() {
      assert.ok(!actual);
    },
    toContain(substr) {
      assert.includes(actual, substr);
    },
    toNotContain(substr) {
      assert.doesNotInclude(actual, substr);
    },
    toMatch(regex) {
      assert.match(actual, regex);
    },
    toNotMatch(regex) {
      assert.doesNotMatch(actual, regex);
    },
  };
}

// ============================================================================
// File & Project Introspection Helpers
// ============================================================================
export function readProjectFile(relPath) {
  const fullPath = path.resolve(ROOT_DIR, relPath);
  if (!fs.existsSync(fullPath)) {
    throw new Error(`File not found: ${relPath} (full: ${fullPath})`);
  }
  return fs.readFileSync(fullPath, 'utf-8');
}

export function projectFileExists(relPath) {
  const fullPath = path.resolve(ROOT_DIR, relPath);
  return fs.existsSync(fullPath);
}

export function getWebDistCss() {
  const distAssetsDir = path.resolve(ROOT_DIR, 'web/dist/assets');
  if (!fs.existsSync(distAssetsDir)) {
    return null;
  }
  const files = fs.readdirSync(distAssetsDir);
  const cssFile = files.find((f) => f.endsWith('.css'));
  if (!cssFile) return null;
  return fs.readFileSync(path.join(distAssetsDir, cssFile), 'utf-8');
}

export function getWebDistJs() {
  const distAssetsDir = path.resolve(ROOT_DIR, 'web/dist/assets');
  if (!fs.existsSync(distAssetsDir)) {
    return null;
  }
  const files = fs.readdirSync(distAssetsDir);
  const jsFile = files.find((f) => f.endsWith('.js'));
  if (!jsFile) return null;
  return fs.readFileSync(path.join(distAssetsDir, jsFile), 'utf-8');
}

// Extract CSS variable definitions from a block (e.g. :root { ... })
export function parseCssVariables(cssContent, selector = ':root') {
  const vars = new Map();
  // Strip CSS comments first
  const cleanCss = cssContent.replace(/\/\*[\s\S]*?\*\//g, '');
  const escapedSel = selector.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
  const blockRegex = new RegExp(`${escapedSel}\\s*\\{([^}]+)\\}`, 'g');
  let match;
  while ((match = blockRegex.exec(cleanCss)) !== null) {
    const blockContent = match[1];
    const lines = blockContent.split(';');
    for (const line of lines) {
      const trimmed = line.trim();
      if (trimmed.startsWith('--')) {
        const colonIdx = trimmed.indexOf(':');
        if (colonIdx > 0) {
          const varName = trimmed.slice(0, colonIdx).trim();
          const varVal = trimmed.slice(colonIdx + 1).trim();
          vars.set(varName, varVal);
        }
      }
    }
  }
  return vars;
}

// Extract all @media (prefers-reduced-motion: reduce) blocks
export function extractReducedMotionBlocks(cssContent) {
  const blocks = [];
  const regex = /@media[^{]*prefers-reduced-motion\s*:\s*reduce[^{]*\{([\s\S]*?\})\s*\}/gi;
  let match;
  while ((match = regex.exec(cssContent)) !== null) {
    blocks.push(match[1]);
  }
  return blocks;
}

// Reflow-triggering CSS properties
export const REFLOW_PROPERTIES = [
  'width',
  'height',
  'top',
  'left',
  'right',
  'bottom',
  'margin',
  'margin-top',
  'margin-left',
  'margin-right',
  'margin-bottom',
  'padding',
  'padding-top',
  'padding-left',
  'padding-right',
  'padding-bottom',
  'border-width',
];

// Detect reflow animation in transition / animate properties
export function detectReflowInTransitions(cssText) {
  const reflowFindings = [];
  // Match `transition: ...` declarations
  const transitionRegex = /transition(?:-property)?\s*:\s*([^;}]+)/gi;
  let match;
  while ((match = transitionRegex.exec(cssText)) !== null) {
    const val = match[1].toLowerCase();
    for (const prop of REFLOW_PROPERTIES) {
      const regex = new RegExp(`(^|[\\s,])${prop}([\\s,]|$)`);
      if (regex.test(val)) {
        reflowFindings.push({ type: 'transition', property: prop, raw: val });
      }
    }
  }
  return reflowFindings;
}
