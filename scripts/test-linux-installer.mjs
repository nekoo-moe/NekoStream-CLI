// Exercise the real installer across two releases, including quoted install paths.
import assert from 'node:assert/strict'
import { execFileSync, spawn } from 'node:child_process'
import { createHash } from 'node:crypto'
import { once } from 'node:events'
import { mkdtemp, mkdir, readFile, readlink, rm, writeFile } from 'node:fs/promises'
import { createServer } from 'node:http'
import os from 'node:os'
import path from 'node:path'
import { fileURLToPath } from 'node:url'

if (process.platform !== 'linux') throw new Error('This integration check requires Linux.')
const root = fileURLToPath(new URL('../', import.meta.url))
const temp = await mkdtemp(path.join(os.tmpdir(), 'nekostream-installer-'))
const assets = new Map()
let server
async function run(command, args, env) {
  const child = spawn(command, args, { cwd: temp, env, stdio: ['ignore', 'pipe', 'pipe'] })
  let stdout = '', stderr = ''
  child.stdout.on('data', chunk => { stdout += chunk })
  child.stderr.on('data', chunk => { stderr += chunk })
  const [code] = await once(child, 'close')
  assert.equal(code, 0, stderr || stdout)
  return stdout.trim()
}

try {
  for (const version of ['v1.0.0', 'v1.0.1']) {
    const release = path.join(temp, version)
    const packageDir = path.join(release, 'nekostream-linux-x64')
    await mkdir(path.join(packageDir, 'player'), { recursive: true })
    await writeFile(path.join(packageDir, 'nekostream'), `#!/bin/sh
if [ "\${1:-}" = --install-metadata ]; then
  printf '%s\\n' "$NEKOSTREAM_INSTALL_DIR" "$NEKOSTREAM_BIN_DIR" "$NEKOSTREAM_PLAYER_DIR"
else
  printf '%s\\n' '${version}'
fi
`, { mode: 0o755 })
    await writeFile(path.join(packageDir, 'player/player-main.js'), '// Installer fixture only.\n')
    const archivePath = path.join(release, 'nekostream-linux-x64.tar.gz')
    execFileSync('tar', ['-czf', archivePath, '-C', release, 'nekostream-linux-x64'])
    const archive = await readFile(archivePath)
    const downloadPath = `/download/${version}/nekostream-linux-x64.tar.gz`
    const checksum = Buffer.from(`${createHash('sha256').update(archive).digest('hex')}  nekostream-linux-x64.tar.gz\n`)
    await writeFile(`${archivePath}.sha256`, checksum)
    assets.set(downloadPath, archive)
    assets.set(`${downloadPath}.sha256`, checksum)
  }
  server = createServer((request, response) => {
    const body = assets.get(request.url)
    response.writeHead(body ? 200 : 404)
    response.end(body || 'No such fixture asset')
  })
  server.listen(0, '127.0.0.1')
  await once(server, 'listening')
  const installDir = path.join(temp, "app root with spaces and ' quote")
  const binDir = path.join(temp, "command path with spaces and ' quote")
  const env = {
    ...process.env,
    NEKOSTREAM_RELEASE_BASE_URL: `http://127.0.0.1:${server.address().port}`,
    NEKOSTREAM_INSTALL_DIR: installDir,
    NEKOSTREAM_BIN_DIR: binDir
  }
  const launcher = path.join(binDir, 'nekostream')
  for (const version of ['v1.0.0', 'v1.0.1']) {
    await run('sh', [path.join(root, 'install.sh')], { ...env, NEKOSTREAM_VERSION: version })
    assert.equal(await readlink(path.join(installDir, 'current')), `releases/${version}`)
    assert.equal(await run(launcher, ['--version'], env), version)
    const metadataEnv = { ...env, NEKOSTREAM_INSTALL_DIR: '/inherited/other-install', NEKOSTREAM_BIN_DIR: '/inherited/other-bin', NEKOSTREAM_PLAYER_DIR: '' }
    assert.deepEqual((await run(launcher, ['--install-metadata'], metadataEnv)).split('\n'), [installDir, binDir, path.join(installDir, 'current/player')])
    const overridePlayer = path.join(temp, "caller's custom player")
    assert.deepEqual((await run(launcher, ['--install-metadata'], { ...metadataEnv, NEKOSTREAM_PLAYER_DIR: overridePlayer })).split('\n'), [installDir, binDir, overridePlayer])
  }

  const mockBin = path.join(temp, 'mock commands')
  const ghLog = path.join(temp, 'gh-calls.jsonl')
  await mkdir(mockBin)
  await writeFile(path.join(mockBin, 'gh'), String.raw`#!/usr/bin/env node
const assert = require('node:assert/strict')
const fs = require('node:fs')
const path = require('node:path')
const args = process.argv.slice(2)
fs.appendFileSync(process.env.NEKOSTREAM_TEST_GH_LOG, JSON.stringify(args) + '\n')
if (args[0] === 'auth') {
  assert.deepEqual(args, ['auth', 'status', '--hostname', 'github.com'])
} else if (args[0] === 'release' && args[1] === 'view') {
  assert.equal(process.env.GH_HOST, 'github.com')
  assert.deepEqual(args, ['release', 'view', '--repo', 'nekoo-moe/NekoStream-CLI', '--json', 'tagName', '--jq', '.tagName'])
  console.log('v1.0.1')
} else if (args[0] === 'release' && args[1] === 'download') {
  assert.equal(process.env.GH_HOST, 'github.com')
  assert.deepEqual(args.slice(0, 9), ['release', 'download', 'v1.0.1', '--repo', 'nekoo-moe/NekoStream-CLI', '--pattern', 'nekostream-linux-x64.tar.gz', '--pattern', 'nekostream-linux-x64.tar.gz.sha256'])
  assert.equal(args[9], '--dir')
  assert.equal(args.length, 11)
  for (const asset of [args[6], args[8]]) fs.copyFileSync(path.join(process.env.NEKOSTREAM_TEST_GH_RELEASES, 'v1.0.1', asset), path.join(args[10], asset))
} else {
  throw Error('Unexpected gh invocation: ' + JSON.stringify(args))
}
`, { mode: 0o755 })
  const ghEnv = {
    ...env,
    PATH: `${mockBin}${path.delimiter}${process.env.PATH}`,
    NEKOSTREAM_TEST_GH_LOG: ghLog,
    NEKOSTREAM_TEST_GH_RELEASES: temp,
    NEKOSTREAM_INSTALL_DIR: path.join(temp, 'private release app'),
    NEKOSTREAM_BIN_DIR: path.join(temp, 'private release bin'),
    NEKOSTREAM_VERSION: 'latest'
  }
  delete ghEnv.NEKOSTREAM_RELEASE_BASE_URL
  delete ghEnv.NEKOSTREAM_API_BASE_URL
  await run('sh', [path.join(root, 'install.sh')], ghEnv)
  assert.equal(await run(path.join(ghEnv.NEKOSTREAM_BIN_DIR, 'nekostream'), ['--version'], ghEnv), 'v1.0.1')
  const calls = (await readFile(ghLog, 'utf8')).trim().split('\n').map(line => JSON.parse(line))
  assert.deepEqual(calls.map(args => args.slice(0, 2)), [['auth', 'status'], ['release', 'view'], ['release', 'download']])

  // A custom fixture endpoint must use curl even when authenticated gh is present.
  await run('sh', [path.join(root, 'install.sh')], {
    ...ghEnv,
    NEKOSTREAM_RELEASE_BASE_URL: env.NEKOSTREAM_RELEASE_BASE_URL,
    NEKOSTREAM_VERSION: 'v1.0.0'
  })
  assert.equal((await readFile(ghLog, 'utf8')).trim().split('\n').length, 3)
  assert.equal(await run(path.join(ghEnv.NEKOSTREAM_BIN_DIR, 'nekostream'), ['--version'], ghEnv), 'v1.0.0')
  const relativeInstall = "relative app with ' quote", relativeBin = "relative bin with ' quote"
  await run('sh', [path.join(root, 'install.sh')], { ...env, NEKOSTREAM_VERSION: 'v1.0.0', NEKOSTREAM_INSTALL_DIR: relativeInstall, NEKOSTREAM_BIN_DIR: relativeBin })
  const relativeMetadata = await run(path.join(temp, relativeBin, 'nekostream'), ['--install-metadata'], { ...env, NEKOSTREAM_PLAYER_DIR: '' })
  assert.deepEqual(relativeMetadata.split('\n'), [path.join(temp, relativeInstall), path.join(temp, relativeBin), path.join(temp, relativeInstall, 'current/player')])
  console.log('linux-installer-check: quoted paths, upgrades, managed update metadata, player override, authenticated gh and custom curl endpoints pass')
} finally {
  if (server) await new Promise(resolve => server.close(resolve))
  await rm(temp, { recursive: true, force: true })
}
