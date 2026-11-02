import { spawn, execSync } from 'child_process'
import path from 'path'
import fs from 'fs'
import os from 'os'
import https from 'https'
import type { StreamInfo } from './scrapers/base'
import { loadSettings } from './storage'

const FALLBACK_ELECTRON_VERSION = '45.0.0'

function electronExecutablePath(rootDir: string): string {
  if (process.platform === 'win32') return path.join(rootDir, 'electron.exe')
  if (process.platform === 'darwin') return path.join(rootDir, 'Electron.app', 'Contents', 'MacOS', 'Electron')
  return path.join(rootDir, 'electron')
}

function resolveElectronPackageDir(basePath: string): string {
  try {
    return path.dirname(require.resolve('electron/package.json', { paths: [basePath, __dirname] }))
  } catch {
    return path.join(basePath, 'node_modules', 'electron')
  }
}

function findSystemElectron(): string | null {
  try {
    const cmd = process.platform === 'win32' ? 'where.exe electron' : 'which electron'
    const out = execSync(cmd, { stdio: ['ignore', 'pipe', 'ignore'], encoding: 'utf8' }).trim()
    const lines = out.split(/\r?\n/).map((l) => l.trim()).filter(Boolean)

    if (process.platform === 'win32') {
      const directExe = lines.find((l) => l.toLowerCase().endsWith('.exe'))
      if (directExe && fs.existsSync(directExe)) {
        return directExe
      }
    }

    for (const line of lines) {
      if (fs.existsSync(line)) {
        if (process.platform === 'win32' && (line.endsWith('.cmd') || line.endsWith('.bat') || line.endsWith('.ps1'))) {
          const shimDir = path.dirname(line)
          const nestedExe = path.join(shimDir, 'node_modules', 'electron', 'dist', 'electron.exe')
          if (fs.existsSync(nestedExe)) {
            return nestedExe
          }
          continue
        }
        return line
      }
    }
  } catch {
    // Not found in system PATH
  }
  return null
}

function getElectronVersion(basePath: string): string {
  // 1. Try reading version from electron/package.json if installed
  try {
    const electronPkgPath = path.join(resolveElectronPackageDir(basePath), 'package.json')
    if (fs.existsSync(electronPkgPath)) {
      const pkg = JSON.parse(fs.readFileSync(electronPkgPath, 'utf8'))
      if (pkg.version) return String(pkg.version).trim()
    }
  } catch {
    // Proceed to next detection step
  }

  // 2. Read declared version from NekoStream's own package.json
  for (const candidateDir of [basePath, path.join(basePath, '..'), __dirname, path.join(__dirname, '..')]) {
    try {
      const appPkgPath = path.join(candidateDir, 'package.json')
      if (fs.existsSync(appPkgPath)) {
        const appPkg = JSON.parse(fs.readFileSync(appPkgPath, 'utf8'))
        const rawVer = appPkg.dependencies?.electron || appPkg.devDependencies?.electron
        if (typeof rawVer === 'string') {
          const cleaned = rawVer.replace(/^[^\d]*/, '').trim()
          if (cleaned) return cleaned
        }
      }
    } catch {
      // Continue search
    }
  }

  // 3. Fallback to fixed compatible version
  return FALLBACK_ELECTRON_VERSION
}

function findCachedElectron(basePath: string): string | null {
  const version = getElectronVersion(basePath)
  const platform = process.platform
  const arch = process.arch
  const cacheDir = path.join(os.homedir(), '.nekostream-cli', 'electron', version, `${platform}-${arch}`)
  const cachedBinary = electronExecutablePath(cacheDir)
  if (fs.existsSync(cachedBinary)) {
    return cachedBinary
  }

  const rootCache = path.join(os.homedir(), '.nekostream-cli', 'electron')
  if (fs.existsSync(rootCache)) {
    try {
      const entries = fs.readdirSync(rootCache)
      for (const ver of entries.reverse()) {
        const candidate = electronExecutablePath(path.join(rootCache, ver, `${platform}-${arch}`))
        if (fs.existsSync(candidate)) {
          return candidate
        }
      }
    } catch {
      // Ignore directory traversal errors
    }
  }

  return null
}

function resolveInstalledElectron(basePath: string): string {
  try {
    const electronBinary = require('electron') as unknown as string
    if (typeof electronBinary === 'string' && fs.existsSync(electronBinary)) {
      return electronBinary
    }
  } catch {
    // Ignore and proceed
  }

  try {
    const electronPkgDir = resolveElectronPackageDir(basePath)
    const directBinary = electronExecutablePath(path.join(electronPkgDir, 'dist'))
    if (fs.existsSync(directBinary)) {
      return directBinary
    }
  } catch {
    // Ignore and proceed
  }

  const systemBinary = findSystemElectron()
  if (systemBinary) {
    return systemBinary
  }

  const cachedBinary = findCachedElectron(basePath)
  if (cachedBinary) {
    return cachedBinary
  }

  throw new Error('Electron binary executable file not found')
}

async function downloadElectronZipDirect(version: string, platform: string, arch: string): Promise<string> {
  const url = `https://github.com/electron/electron/releases/download/v${version}/electron-v${version}-${platform}-${arch}.zip`
  const targetZip = path.join(os.tmpdir(), `electron-v${version}-${platform}-${arch}.zip`)

  return new Promise<string>((resolve, reject) => {
    const download = (targetUrl: string, redirectsRemaining = 5) => {
      if (redirectsRemaining <= 0) {
        return reject(new Error('Too many redirects downloading Electron archive'))
      }
      https
        .get(targetUrl, { headers: { 'User-Agent': 'NekoStream-CLI' } }, (res) => {
          if (res.statusCode && res.statusCode >= 300 && res.statusCode < 400 && res.headers.location) {
            return download(res.headers.location, redirectsRemaining - 1)
          }
          if (res.statusCode !== 200) {
            return reject(new Error(`Failed to download Electron zip: HTTP ${res.statusCode}`))
          }
          const fileStream = fs.createWriteStream(targetZip)
          res.pipe(fileStream)
          fileStream.on('finish', () => {
            fileStream.close(() => resolve(targetZip))
          })
          fileStream.on('error', (streamErr) => {
            try {
              fs.unlinkSync(targetZip)
            } catch {}
            reject(streamErr)
          })
        })
        .on('error', reject)
    }
    download(url)
  })
}

function extractZipArchive(zipPath: string, destDir: string): void {
  if (process.platform === 'win32') {
    try {
      execSync(`tar -xf "${zipPath}" -C "${destDir}"`, { stdio: 'ignore' })
      if (fs.existsSync(electronExecutablePath(destDir))) {
        return
      }
    } catch {
      // Fall back to PowerShell Expand-Archive
    }
    const escapedZip = zipPath.replace(/'/g, "''")
    const escapedDest = destDir.replace(/'/g, "''")
    execSync(
      `powershell -NoProfile -NonInteractive -Command "Expand-Archive -LiteralPath '${escapedZip}' -DestinationPath '${escapedDest}' -Force"`,
      { stdio: 'inherit' }
    )
  } else {
    try {
      execSync(`unzip -o "${zipPath}" -d "${destDir}"`, { stdio: 'inherit' })
    } catch {
      execSync(`tar -xf "${zipPath}" -C "${destDir}"`, { stdio: 'inherit' })
    }
  }
}

async function resolveCachedElectron(basePath: string): Promise<string> {
  const version = getElectronVersion(basePath)
  const platform = process.platform
  const arch = process.arch
  const cacheDir = path.join(os.homedir(), '.nekostream-cli', 'electron', version, `${platform}-${arch}`)
  const cachedBinary = electronExecutablePath(cacheDir)

  if (fs.existsSync(cachedBinary)) {
    return cachedBinary
  }

  console.log(`[download] Downloading Electron v${version} for ${platform}-${arch}...`)

  let zipPath: string
  try {
    const { downloadArtifact } = require('@electron/get')
    zipPath = await downloadArtifact({
      version,
      artifactName: 'electron',
      platform,
      arch,
    })
  } catch (getErr: any) {
    console.warn(`[warn] @electron/get failed (${getErr.message}), attempting direct release download...`)
    zipPath = await downloadElectronZipDirect(version, platform, arch)
  }

  console.log('[extract] Extracting Electron zip to local cache...')
  fs.mkdirSync(path.dirname(cacheDir), { recursive: true })
  const tempDir = `${cacheDir}.tmp-${process.pid}`
  fs.rmSync(tempDir, { recursive: true, force: true })
  fs.mkdirSync(tempDir, { recursive: true })

  try {
    extractZipArchive(zipPath, tempDir)
    console.log('[ok] Extraction complete.')
  } catch (extractErr) {
    console.error('[err] Failed to extract Electron archive:', extractErr)
    throw extractErr
  }

  if (!fs.existsSync(electronExecutablePath(tempDir))) {
    fs.rmSync(tempDir, { recursive: true, force: true })
    throw new Error('Electron binary missing after cache extraction')
  }

  fs.rmSync(cacheDir, { recursive: true, force: true })
  fs.renameSync(tempDir, cacheDir)

  if (process.platform !== 'win32') {
    try {
      fs.chmodSync(cachedBinary, 0o755)
    } catch {
      // Ignore chmod failures on filesystems that do not support it.
    }
  }

  return cachedBinary
}

export async function launchPlayer(streamInfo: StreamInfo) {
  // If compiled, __dirname is .../dist. If dev, __dirname is root.
  const isCompiled = __dirname.endsWith('dist') || __dirname.endsWith('dist\\') || __dirname.endsWith('dist/')
  const basePath = isCompiled ? path.join(__dirname, '..') : __dirname
  const mainScript = path.join(basePath, 'player-main.js')

  // Debug tooling in the player (DOM dumps, the Eruda console) is off unless the
  // user turned debugMode on in settings. It is passed as an explicit flag rather
  // than inherited so that a stray environment variable cannot enable it.
  const debugEnabled = loadSettings().debugMode === true

  const env = {
    ...process.env,
    NEKOSTREAM_CLI_STREAM: Buffer.from(JSON.stringify(streamInfo)).toString('base64'),
    NEKOSTREAM_CLI_DEBUG: debugEnabled ? '1' : '0',
  }

  let electronBinary: string
  try {
    electronBinary = resolveInstalledElectron(basePath)
  } catch (_e) {
    console.log('[warn] Electron binary is missing. Resolving cached player runtime...')
    try {
      electronBinary = await resolveCachedElectron(basePath)
      console.log('[ok] Electron runtime ready.')
    } catch (repairErr: any) {
      throw new Error(
        `Failed to resolve Electron runtime automatically. Please run "npm install electron" or reinstall NekoStream.\nDetails: ${repairErr.message}`
      )
    }
  }

  return new Promise<void>((resolve, reject) => {
    const electronProcess = spawn(electronBinary, [mainScript], {
      env,
      stdio: 'ignore',
      shell: false,
    })

    electronProcess.on('close', (code) => {
      if (code === 0) {
        resolve()
      } else {
        reject(new Error(`Player exited with code ${code}`))
      }
    })

    electronProcess.on('error', (err) => {
      reject(err)
    })
  })
}

export async function launchDesktopApp(): Promise<void> {
  const isCompiled = __dirname.endsWith('dist') || __dirname.endsWith('dist\\') || __dirname.endsWith('dist/')
  const basePath = isCompiled ? path.join(__dirname, '..') : __dirname
  const desktopScript = path.join(basePath, 'desktop-main.js')

  let electronBinary: string
  try {
    electronBinary = resolveInstalledElectron(basePath)
  } catch (_e) {
    console.log('[warn] Electron binary is missing. Resolving cached desktop runtime...')
    try {
      electronBinary = await resolveCachedElectron(basePath)
      console.log('[ok] Electron runtime ready.')
    } catch (repairErr: any) {
      throw new Error(
        `Failed to resolve Electron runtime automatically. Please run "npm install electron" or reinstall NekoStream.\nDetails: ${repairErr.message}`
      )
    }
  }

  return new Promise<void>((resolve, reject) => {
    const electronProcess = spawn(electronBinary, [desktopScript], {
      stdio: 'inherit',
      shell: false,
    })

    electronProcess.on('close', (code) => {
      if (code === 0) {
        resolve()
      } else {
        reject(new Error(`Desktop app exited with code ${code}`))
      }
    })

    electronProcess.on('error', (err) => {
      reject(err)
    })
  })
}
