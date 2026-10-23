import fs from 'fs'
import path from 'path'
import os from 'os'
import { execSync } from 'child_process'
import chalk from 'chalk'
import ora from 'ora'
import prompts from '../prompts-wrapper'
import { clearScreen, printUpdateNotice } from '../ui'

const NPM_PACKAGE_NAME = 'nekostream'
const REGISTRY_TIMEOUT_MS = 2000
const UPDATE_CACHE_FILE = path.join(os.homedir(), '.nekostream-cli', 'update-cache.json')
const UPDATE_CHECK_INTERVAL_MS = 12 * 60 * 60 * 1000 // 12 hours

interface UpdateCache {
  checkedAt: number
  latestVersion: string | null
}

function readUpdateCache(): UpdateCache | null {
  try {
    if (fs.existsSync(UPDATE_CACHE_FILE)) {
      const data = JSON.parse(fs.readFileSync(UPDATE_CACHE_FILE, 'utf-8')) as unknown
      if (data && typeof data === 'object' && 'checkedAt' in data) {
        return data as UpdateCache
      }
    }
  } catch {
    return null
  }
  return null
}

function writeUpdateCache(cache: UpdateCache): void {
  try {
    const dir = path.dirname(UPDATE_CACHE_FILE)
    if (!fs.existsSync(dir)) fs.mkdirSync(dir, { recursive: true })
    fs.writeFileSync(UPDATE_CACHE_FILE, JSON.stringify(cache), 'utf-8')
  } catch {
    // Ignore cache write failures
  }
}

function readCurrentVersion(): string | null {
  try {
    // When compiled, this module lives in dist/cli, so package.json sits two
    // levels up rather than beside the source.
    const compiled = /dist([\\/]cli)?[\\/]?$/.test(__dirname)
    const basePath = compiled ? path.join(__dirname, '..', '..') : path.join(__dirname, '..')
    const pkg = JSON.parse(fs.readFileSync(path.join(basePath, 'package.json'), 'utf-8'))
    return typeof pkg.version === 'string' ? pkg.version : null
  } catch {
    return null
  }
}

async function fetchLatestVersion(): Promise<string | null> {
  try {
    const response = await fetch(`https://registry.npmjs.org/${NPM_PACKAGE_NAME}/latest`, {
      signal: AbortSignal.timeout(REGISTRY_TIMEOUT_MS),
    })
    if (!response.ok) return null
    const data = (await response.json()) as { version?: unknown }
    return typeof data.version === 'string' ? data.version : null
  } catch {
    // Offline or slow registry must never block startup.
    return null
  }
}

function runUpdate(): void {
  const installCommand = `npm i -g ${NPM_PACKAGE_NAME}@latest`
  const spinner = ora({
    text: `đang cập nhật (${installCommand})...`,
    color: 'yellow'
  }).start()
  try {
    execSync(installCommand, { stdio: 'ignore' })
    spinner.succeed(
      chalk.hex('#7fd88f')('đã cập nhật thành công! vui lòng chạy lại lệnh để dùng bản mới.')
    )
  } catch {
    spinner.fail(
      chalk.hex('#e06c75')(`cập nhật thất bại. vui lòng chạy thủ công: ${installCommand}`)
    )
  }
}

/**
 * Compare two version strings. Returns true only if `latest` is strictly newer than `current`.
 */
export function isNewerVersion(latest: string, current: string): boolean {
  const parse = (v: string): number[] =>
    v.split('.').map(part => parseInt(part.replace(/\D/g, ''), 10) || 0)
  const l = parse(latest)
  const c = parse(current)
  const len = Math.max(l.length, c.length)
  for (let i = 0; i < len; i++) {
    const a = l[i] ?? 0
    const b = c[i] ?? 0
    if (a > b) return true
    if (a < b) return false
  }
  return false
}

/**
 * Compare the installed version against the registry and offer to upgrade.
 * The CLI is version-gated: when an update exists the process exits either way,
 * so the user always runs a current build.
 */
export async function checkUpdate(force = false): Promise<void> {
  // When running directly from source via `npm start` or tsx in dev, never gate or force-install
  const isSourceRun = !/dist([\\/]cli)?[\\/]?$/.test(__dirname)
  if (isSourceRun && process.env.NODE_ENV !== 'production') return

  const currentVersion = readCurrentVersion()
  if (!currentVersion) return

  const cache = readUpdateCache()
  const now = Date.now()
  let latestVersion: string | null

  if (!force && cache && (now - cache.checkedAt < UPDATE_CHECK_INTERVAL_MS)) {
    latestVersion = cache.latestVersion
  } else {
    latestVersion = await fetchLatestVersion()
    writeUpdateCache({ checkedAt: now, latestVersion })
  }

  if (!latestVersion || !isNewerVersion(latestVersion, currentVersion)) return

  clearScreen()
  printUpdateNotice(currentVersion, latestVersion, NPM_PACKAGE_NAME)

  const { update } = await prompts<'update', boolean>({
    type: 'confirm',
    name: 'update',
    message: 'bạn có muốn tự động cập nhật ngay bây giờ?',
    initial: true,
  })

  if (update) {
    runUpdate()
  } else {
    console.log(
      chalk.hex('#e06c75')(`\nvui lòng chạy \`npm i -g ${NPM_PACKAGE_NAME}@latest\` để cập nhật thủ công.`)
    )
  }

  process.exit(0)
}
