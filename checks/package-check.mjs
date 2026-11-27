import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { existsSync, mkdtempSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'

const npmCli = process.env.npm_execpath
assert(npmCli, 'npm_execpath is required to inspect the npm package')

const output = execFileSync(process.execPath, [npmCli, 'pack', '--dry-run', '--json'], {
  encoding: 'utf8',
})

const reports = JSON.parse(output)
const files = new Set(reports[0]?.files?.map((file) => file.path) ?? [])

const requiredFiles = [
  'bin/nekostream.js',
  'player-main.js',
  'player-context.cjs',
  'player-proxy.cjs',
  'player-runtime/player-policy.cjs',
  'player-runtime/adblock-policy.cjs',
  'player.html',
  'webview-preload.js',
  'isolate.js',
  'isolate.css',
]

for (const file of requiredFiles) {
  assert(files.has(file), `Missing runtime file in npm package: ${file}`)
}

const staleServerFiles = [...files].filter((file) => file.startsWith('dist/server/'))
assert.deepEqual(
  staleServerFiles,
  [],
  `Stale server artifacts found: ${staleServerFiles.join(', ')}`
)

// Desktop shells and local web services must never return through stale builds.
const removedSurfaces = [...files].filter((file) =>
  /^(web\/|dist\/cli\/(web-server\.|party\/)|desktop-(main|preload)\.js|electron-builder\.json)/.test(file)
)
assert.deepEqual(removedSurfaces, [], `Removed UI assets in npm package: ${removedSurfaces.join(', ')}`)
assert(![...files].some((file) => file.startsWith('dist/')), 'Reference Node CLI must not ship as production runtime')

// Reference-only ranking harness remains verified without shipping the Node CLI.
const addon = 'rust/rank-search-results-rs/rank_search_results_rs.node'
if (existsSync(addon)) {
  execFileSync(process.execPath, ['-e', `
    const assert = require('node:assert/strict')
    const addon = require('./rust/rank-search-results-rs/index.cjs')
    const rank = addon.rankSearchResults
    let calls = 0
    addon.rankSearchResults = (...args) => { calls++; return rank(...args) }
    const { rankSearchResults } = require('./dist/scrapers/search-utils.js')
    const item = { id: 'compiled', title: 'One Piece' }
    assert.equal(rankSearchResults([item], 'one piece', 10)[0], item)
    assert.equal(calls, 1, 'the compiled CommonJS app must call Rust')
  `], {
    env: { ...process.env, RUST_ANYTHING_MODE: 'new', RUST_ANYTHING_UNIT_RANK_SEARCH_RESULTS: '' },
    stdio: 'pipe',
  })
}

// Exercise an ordinary installation without a native module in a separate process.
execFileSync(process.execPath, ['-e', `
  const assert = require('node:assert/strict')
  const Module = require('node:module')
  const load = Module._load
  Module._load = function (request, ...args) {
    if (request.includes('rank-search-results-rs')) {
      throw Object.assign(new Error('simulated missing optional addon'), { code: 'MODULE_NOT_FOUND' })
    }
    return load.call(this, request, ...args)
  }
  const { rankSearchResults } = require('./dist/scrapers/search-utils.js')
  const item = { id: 'fallback', title: 'Có Dấu' }
  assert.equal(rankSearchResults([item], 'co dau', 10)[0], item)
`], {
  env: { ...process.env, RUST_ANYTHING_MODE: '', RUST_ANYTHING_UNIT_RANK_SEARCH_RESULTS: '' },
  stdio: 'pipe',
})

const native = `native/${process.platform}-${process.arch}/nekostream${process.platform === 'win32' ? '.exe' : ''}`
if (existsSync(native)) {
  assert(files.has(native), `Built Rust CLI missing from npm package: ${native}`)
  const dataDir = mkdtempSync(join(tmpdir(), 'nekostream-package-check-'))
  try {
    const result = JSON.parse(execFileSync(process.execPath, ['bin/nekostream.js', 'doctor', '--json', '--data-dir', dataDir], { encoding: 'utf8' }))
    assert.equal(result.data.engine, 'rust')
    assert.equal(result.data.desktopApp, false)
    assert.equal(result.data.localWebsite, false)
  } finally { rmSync(dataDir, { recursive: true, force: true }) }
}

console.log(`package-check: ok (${files.size} files; reference ranking and staged Rust CLI checked)`)
