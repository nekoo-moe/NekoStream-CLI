/** Frozen non-TTY process contract of the reference CLI. No network or user data. */
import { spawnSync } from 'node:child_process'
import path from 'node:path'

export function legacy_cli_contract(args_json: string): string {
  let args: unknown
  try { args = JSON.parse(args_json) } catch { return '' }
  if (!Array.isArray(args) || !args.every((arg) => typeof arg === 'string' && !arg.includes('\0'))) return ''
  if (args.length > 128 || args.reduce((count, arg) => count + Buffer.byteLength(arg), 0) > 65536) return ''
  const env = { ...process.env, NO_COLOR: '1', NEKOSTREAM_DEBUG: '0' }
  delete env.FORCE_COLOR
  delete env.NODE_OPTIONS
  try {
    const result = spawnSync(process.execPath, [path.resolve(__dirname, '../../../dist/index.js'), ...args], {
      env, encoding: 'utf8', input: '', timeout: 15000, maxBuffer: 1024 * 1024,
    })
    if (result.error || result.status === null) return ''
    return JSON.stringify({ stdout: result.stdout, stderr: result.stderr, status: result.status })
  } catch { return '' }
}
