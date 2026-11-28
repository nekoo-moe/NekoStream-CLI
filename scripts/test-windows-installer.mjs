// Run the actual PowerShell installer against local releases and authenticated gh fixtures.
import assert from 'node:assert/strict'
import { execFileSync, spawn } from 'node:child_process'
import { createHash } from 'node:crypto'
import { once } from 'node:events'
import { copyFile, mkdtemp, mkdir, readFile, rename, rm, writeFile } from 'node:fs/promises'
import { createServer } from 'node:http'
import os from 'node:os'
import path from 'node:path'
import { fileURLToPath } from 'node:url'

if (process.platform !== 'win32') throw new Error('This integration check requires Windows.')
const root = fileURLToPath(new URL('../', import.meta.url))
const binary = process.env.NEKOSTREAM_RUST_BINARY || path.join(root, 'target/release/nekostream.exe')
const binaryVersion = execFileSync(binary, ['--version'], { encoding: 'utf8' }).trim()
const temp = await mkdtemp(path.join(os.tmpdir(), 'nekostream-installer-'))
const assets = new Map()
let server, latestVersion = 'v1.0.0'

async function runPowerShell(script, env) {
  const child = spawn('pwsh', ['-NoLogo', '-NoProfile', '-NonInteractive', '-ExecutionPolicy', 'Bypass', '-File', script], {
    cwd: temp, env, stdio: ['ignore', 'pipe', 'pipe']
  })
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
    const packageDir = path.join(release, 'nekostream-win32-x64')
    await mkdir(path.join(packageDir, 'player'), { recursive: true })
    await copyFile(binary, path.join(packageDir, 'nekostream.exe'))
    for (const file of ['player-main.js', 'player-context.cjs']) {
      await writeFile(path.join(packageDir, 'player', file), `// Installer fixture ${version}.\n`)
    }
    const archivePath = path.join(release, 'nekostream-win32-x64.zip')
    execFileSync('tar.exe', ['-a', '-cf', archivePath, '-C', release, 'nekostream-win32-x64'])
    const archive = await readFile(archivePath)
    const downloadPath = `/download/${version}/nekostream-win32-x64.zip`
    const checksum = Buffer.from(`${createHash('sha256').update(archive).digest('hex')}  nekostream-win32-x64.zip\n`)
    await writeFile(`${archivePath}.sha256`, checksum)
    assets.set(downloadPath, archive)
    assets.set(`${downloadPath}.sha256`, checksum)
  }
  server = createServer((request, response) => {
    if (request.url === '/repos/nekoo-moe/NekoStream-CLI/releases/latest') {
      response.writeHead(200, { 'Content-Type': 'application/json' })
      response.end(JSON.stringify({ tag_name: latestVersion }))
      return
    }
    const body = assets.get(request.url)
    response.writeHead(body ? 200 : 404)
    response.end(body || 'No such fixture asset')
  })
  server.listen(0, '127.0.0.1')
  await once(server, 'listening')

  // Restore the real User PATH even if the installer fails; only the test child sees process PATH edits.
  const installerWrapper = path.join(temp, 'invoke-installer.ps1')
  await writeFile(installerWrapper, `$ErrorActionPreference = 'Stop'
$savedUserPath = [Environment]::GetEnvironmentVariable('Path', 'User')
try { & $env:NEKOSTREAM_TEST_INSTALLER }
finally { [Environment]::SetEnvironmentVariable('Path', $savedUserPath, 'User') }
`)
  const launcherWrapper = path.join(temp, 'invoke-launcher.ps1')
  await writeFile(launcherWrapper, `$ErrorActionPreference = 'Stop'
$cliArgs = @(ConvertFrom-Json $env:NEKOSTREAM_TEST_CLI_ARGS)
& $env:NEKOSTREAM_TEST_LAUNCHER @cliArgs
if ($LASTEXITCODE -ne 0) { throw "Launcher exited $LASTEXITCODE" }
`)
  const baseEnv = { ...process.env }
  for (const key of Object.keys(baseEnv)) if (key.toUpperCase().startsWith('NEKOSTREAM_')) delete baseEnv[key]
  const installRoot = path.join(temp, "Ứng dụng with spaces and ' quote !bang!")
  const env = {
    ...baseEnv,
    NEKOSTREAM_TEST_INSTALLER: path.join(root, 'install.ps1'),
    NEKOSTREAM_RELEASE_BASE_URL: `http://127.0.0.1:${server.address().port}`,
    NEKOSTREAM_API_BASE_URL: `http://127.0.0.1:${server.address().port}`,
    NEKOSTREAM_INSTALL_DIR: installRoot,
    NEKOSTREAM_VERSION: 'latest',
    NEKOSTREAM_DATA_DIR: path.join(temp, 'data')
  }
  const invoke = (launcher, args, extraEnv = {}) => runPowerShell(launcherWrapper, {
    ...env, ...extraEnv, NEKOSTREAM_TEST_LAUNCHER: launcher, NEKOSTREAM_TEST_CLI_ARGS: JSON.stringify(args)
  })
  const launcher = path.join(installRoot, 'bin/nekostream.cmd')
  for (const version of ['v1.0.0', 'v1.0.1']) {
    latestVersion = version
    const output = await runPowerShell(installerWrapper, env)
    assert.ok(output.includes(`Installed NekoStream ${version}`), output)
    assert.equal(await invoke(launcher, ['--version']), binaryVersion)
    const doctor = JSON.parse(await invoke(launcher, ['doctor', '--json'])).data
    assert.equal(path.resolve(doctor.playerDir), path.join(installRoot, 'releases', version, 'player'))
  }
  const overridePlayer = path.join(temp, "Player tùy chọn ' override")
  await mkdir(overridePlayer)
  for (const file of ['player-main.js', 'player-context.cjs']) await writeFile(path.join(overridePlayer, file), '// Override fixture.\n')
  const doctor = JSON.parse(await invoke(launcher, ['doctor', '--json'], { NEKOSTREAM_PLAYER_DIR: overridePlayer })).data
  assert.equal(path.resolve(doctor.playerDir), overridePlayer)
  // Use a fixture child to observe the environment passed by the actual generated launcher.
  const installedBinary = path.join(installRoot, 'releases/v1.0.1/nekostream.exe')
  const savedBinary = `${installedBinary}.fixture-backup`
  const metadataScript = path.join(temp, 'capture-install-metadata.cjs')
  await writeFile(metadataScript, 'console.log(JSON.stringify({installDir:process.env.NEKOSTREAM_INSTALL_DIR,binDir:process.env.NEKOSTREAM_BIN_DIR,playerDir:process.env.NEKOSTREAM_PLAYER_DIR}))\n')
  await rename(installedBinary, savedBinary)
  try {
    await copyFile(process.execPath, installedBinary)
    const metadata = JSON.parse(await invoke(launcher, [metadataScript], {
      NEKOSTREAM_INSTALL_DIR: path.join(temp, 'inherited other install'),
      NEKOSTREAM_BIN_DIR: path.join(temp, 'inherited other bin'),
      NEKOSTREAM_PLAYER_DIR: overridePlayer
    }))
    assert.equal(path.resolve(metadata.installDir), installRoot)
    assert.equal(path.resolve(metadata.binDir), path.join(installRoot, 'bin'))
    assert.equal(metadata.playerDir, overridePlayer)
  } finally {
    await rm(installedBinary, { force: true })
    await rename(savedBinary, installedBinary)
  }
  const parentCommand = path.join(temp, 'check-launcher-environment.cmd')
  await writeFile(parentCommand, '@echo off\r\nset "NEKOSTREAM_PLAYER_DIR="\r\ncall "%NEKOSTREAM_TEST_REAL_LAUNCHER%" --version\r\nif errorlevel 1 exit /b 90\r\nif defined NEKOSTREAM_PLAYER_DIR exit /b 91\r\nexit /b 0\r\n')
  assert.equal(await invoke(parentCommand, [], { NEKOSTREAM_TEST_REAL_LAUNCHER: launcher }), binaryVersion)
  const delayedExpansionDriver = path.join(temp, 'delayed-expansion-driver.cmd')
  await writeFile(delayedExpansionDriver, '@echo off\r\n"!NEKOSTREAM_TEST_LAUNCHER!" --version\r\n')
  const delayedExpansionWrapper = path.join(temp, 'invoke-delayed-expansion.ps1')
  await writeFile(delayedExpansionWrapper, `$ErrorActionPreference = 'Stop'
# The driver expands the launcher with !VAR!, whose value is not scanned again;
# the actual launcher then starts with delayed expansion inherited from /V:ON.
$commandLine = 'call "%NEKOSTREAM_TEST_DELAYED_DRIVER%"'
& $env:ComSpec /d /v:on /c $commandLine
if ($LASTEXITCODE -ne 0) { throw "Delayed-expansion launcher exited $LASTEXITCODE" }
`)
  assert.equal(await runPowerShell(delayedExpansionWrapper, { ...env, NEKOSTREAM_TEST_LAUNCHER: launcher, NEKOSTREAM_TEST_DELAYED_DRIVER: delayedExpansionDriver }), binaryVersion)

  const mockBin = path.join(temp, 'mock commands')
  const ghLog = path.join(temp, 'gh-calls.jsonl')
  const ghScript = path.join(temp, 'mock-gh.cjs')
  await mkdir(mockBin)
  await writeFile(path.join(mockBin, 'gh.cmd'), '@echo off\r\n"%NEKOSTREAM_TEST_NODE%" "%NEKOSTREAM_TEST_GH_SCRIPT%" %*\r\nexit /b %errorlevel%\r\n')
  await writeFile(ghScript, String.raw`const assert = require('node:assert/strict')
const fs = require('node:fs')
const path = require('node:path')
const args = process.argv.slice(2)
fs.appendFileSync(process.env.NEKOSTREAM_TEST_GH_LOG, JSON.stringify(args) + '\n')
if (args[0] === 'auth') {
  assert.deepEqual(args, ['auth', 'status', '--hostname', 'github.com'])
} else if (args[1] === 'view') {
  assert.deepEqual(args, ['release', 'view', '--repo', 'github.com/nekoo-moe/NekoStream-CLI', '--json', 'tagName', '--jq', '.tagName'])
  console.log('v1.0.1')
} else if (args[1] === 'download') {
  assert.deepEqual(args.slice(0, 9), ['release', 'download', 'v1.0.1', '--repo', 'github.com/nekoo-moe/NekoStream-CLI', '--pattern', 'nekostream-win32-x64.zip', '--pattern', 'nekostream-win32-x64.zip.sha256'])
  assert.equal(args[9], '--dir')
  assert.equal(args.length, 11)
  for (const asset of [args[6], args[8]]) fs.copyFileSync(path.join(process.env.NEKOSTREAM_TEST_GH_RELEASES, 'v1.0.1', asset), path.join(args[10], asset))
} else { throw Error('Unexpected gh invocation: ' + JSON.stringify(args)) }
`)
  const ghEnv = {
    ...env, NEKOSTREAM_TEST_NODE: process.execPath, NEKOSTREAM_TEST_GH_SCRIPT: ghScript,
    NEKOSTREAM_TEST_GH_LOG: ghLog, NEKOSTREAM_TEST_GH_RELEASES: temp,
    NEKOSTREAM_INSTALL_DIR: path.join(temp, 'Private release')
  }
  for (const key of Object.keys(ghEnv)) if (key.toLowerCase() === 'path') delete ghEnv[key]
  ghEnv.Path = `${mockBin}${path.delimiter}${process.env.Path || process.env.PATH}`
  delete ghEnv.NEKOSTREAM_RELEASE_BASE_URL
  delete ghEnv.NEKOSTREAM_API_BASE_URL
  await runPowerShell(installerWrapper, ghEnv)
  assert.equal(await invoke(path.join(ghEnv.NEKOSTREAM_INSTALL_DIR, 'bin/nekostream.cmd'), ['--version']), binaryVersion)
  const calls = (await readFile(ghLog, 'utf8')).trim().split('\n').map(line => JSON.parse(line))
  assert.deepEqual(calls.map(args => args.slice(0, 2)), [['auth', 'status'], ['release', 'view'], ['release', 'download']])
  console.log('windows-installer-check: latest API, ZIP/checksum, upgrades, Unicode paths, managed update metadata, player override and authenticated gh downloads pass')
} finally {
  if (server) await new Promise(resolve => server.close(resolve))
  await rm(temp, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 })
}
