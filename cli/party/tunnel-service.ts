/**
 * Watch Party — Cloudflare Quick Tunnel Service
 *
 * Manages the cloudflared binary:
 *  1. Detect if cloudflared is available (app cache or system PATH)
 *  2. Download it on demand with progress reporting
 *  3. Start / stop a Cloudflare Quick Tunnel (trycloudflare.com)
 */

import * as fs from 'fs';
import * as path from 'path';
import * as os from 'os';
import * as https from 'https';
import { execSync, spawn, type ChildProcess } from 'child_process';
import type { CloudflaredStatus } from './types.js';

// ── Binary storage path ───────────────────────────────────────────────────────

const BIN_DIR = path.join(
  process.env['APPDATA'] ?? os.homedir(),
  'nekostream-cli',
  'bin'
);

const BIN_NAME = process.platform === 'win32' ? 'cloudflared.exe' : 'cloudflared';
const BIN_PATH = path.join(BIN_DIR, BIN_NAME);

// ── Download URL map ──────────────────────────────────────────────────────────

const BASE = 'https://github.com/cloudflare/cloudflared/releases/latest/download';

function getDownloadUrl(): string {
  const platform = process.platform;
  const arch = process.arch;

  if (platform === 'win32') {
    return `${BASE}/cloudflared-windows-amd64.exe`;
  }
  if (platform === 'darwin') {
    return arch === 'arm64'
      ? `${BASE}/cloudflared-darwin-arm64.tgz`
      : `${BASE}/cloudflared-darwin-amd64.tgz`;
  }
  // Linux
  return `${BASE}/cloudflared-linux-amd64`;
}

// ── Detection ─────────────────────────────────────────────────────────────────

export function checkCloudflared(): { status: CloudflaredStatus; path: string | null } {
  // 1. Check cached binary
  if (fs.existsSync(BIN_PATH)) {
    try {
      execSync(`"${BIN_PATH}" --version`, { stdio: 'ignore' });
      return { status: 'ready', path: BIN_PATH };
    } catch {
      // Cached binary is broken — fall through to system check
    }
  }

  // 2. Check system PATH
  try {
    const cmd = process.platform === 'win32' ? 'where cloudflared' : 'which cloudflared';
    const systemPath = execSync(cmd, { encoding: 'utf8' }).trim().split('\n')[0]?.trim();
    if (systemPath) {
      execSync(`"${systemPath}" --version`, { stdio: 'ignore' });
      return { status: 'ready', path: systemPath };
    }
  } catch {
    // Not on PATH
  }

  return { status: 'not_installed', path: null };
}

// ── Download ──────────────────────────────────────────────────────────────────

/**
 * Download the cloudflared binary with progress callbacks.
 * Resolves with the installed binary path, or rejects on error.
 */
export function downloadCloudflared(
  onProgress: (percent: number) => void
): Promise<string> {
  return new Promise((resolve, reject) => {
    fs.mkdirSync(BIN_DIR, { recursive: true });

    const url = getDownloadUrl();
    const isTarball = url.endsWith('.tgz');
    const tmpPath = BIN_PATH + '.tmp';

    let redirectCount = 0;

    function doRequest(requestUrl: string): void {
      https
        .get(requestUrl, (res) => {
          // Handle redirects (GitHub releases redirect to CDN)
          if (
            (res.statusCode === 301 || res.statusCode === 302 || res.statusCode === 307) &&
            res.headers.location
          ) {
            if (++redirectCount > 5) {
              reject(new Error('Too many redirects'));
              return;
            }
            doRequest(res.headers.location);
            return;
          }

          if (res.statusCode !== 200) {
            reject(new Error(`HTTP ${res.statusCode ?? 'unknown'} from ${requestUrl}`));
            return;
          }

          const totalStr = res.headers['content-length'];
          const total = totalStr ? parseInt(totalStr, 10) : 0;
          let received = 0;

          const out = fs.createWriteStream(tmpPath);
          res.on('data', (chunk: Buffer) => {
            received += chunk.length;
            if (total > 0) onProgress(Math.round((received / total) * 100));
          });
          res.pipe(out);
          out.on('finish', () => {
            out.close(async () => {
              try {
                if (isTarball) {
                  // Extract .tgz — use tar command (available on macOS and Linux)
                  execSync(`tar -xzf "${tmpPath}" -C "${BIN_DIR}" cloudflared`, {
                    stdio: 'ignore',
                  });
                  fs.unlinkSync(tmpPath);
                } else {
                  fs.renameSync(tmpPath, BIN_PATH);
                }
                // Make executable on Unix
                if (process.platform !== 'win32') {
                  fs.chmodSync(BIN_PATH, 0o755);
                }
                // Verify
                execSync(`"${BIN_PATH}" --version`, { stdio: 'ignore' });
                onProgress(100);
                resolve(BIN_PATH);
              } catch (err) {
                reject(err);
              }
            });
          });
          out.on('error', reject);
        })
        .on('error', reject);
    }

    doRequest(url);
  });
}

// ── Tunnel lifecycle ──────────────────────────────────────────────────────────

const TUNNEL_URL_RE = /https:\/\/[\w-]+\.trycloudflare\.com/;

let activeTunnel: ChildProcess | null = null;
let activeTunnelUrl: string | null = null;

/**
 * Start a Cloudflare Quick Tunnel pointing to http://localhost:port.
 * Returns the public trycloudflare.com URL when the tunnel is ready.
 */
export function startTunnel(port: number): Promise<string> {
  return new Promise((resolve, reject) => {
    if (activeTunnel) {
      if (activeTunnelUrl) {
        resolve(activeTunnelUrl);
        return;
      }
      reject(new Error('Tunnel đang khởi động, vui lòng thử lại sau.'));
      return;
    }

    const { status, path: cfPath } = checkCloudflared();
    if (status !== 'ready' || !cfPath) {
      reject(new Error('cloudflared chưa được cài đặt.'));
      return;
    }

    const proc = spawn(cfPath, ['tunnel', '--url', `http://localhost:${port}`, '--no-autoupdate'], {
      stdio: ['ignore', 'pipe', 'pipe'],
    });
    activeTunnel = proc;

    const timeout = setTimeout(() => {
      proc.kill();
      activeTunnel = null;
      reject(new Error('Hết thời gian chờ kết nối Cloudflare tunnel.'));
    }, 30_000);

    function parseOutput(data: Buffer): void {
      const text = data.toString();
      const match = TUNNEL_URL_RE.exec(text);
      if (match) {
        clearTimeout(timeout);
        activeTunnelUrl = match[0];
        resolve(activeTunnelUrl);
      }
    }

    proc.stdout?.on('data', parseOutput);
    proc.stderr?.on('data', parseOutput); // cloudflared prints URL to stderr

    proc.on('error', (err) => {
      clearTimeout(timeout);
      activeTunnel = null;
      activeTunnelUrl = null;
      reject(err);
    });

    proc.on('exit', (code) => {
      activeTunnel = null;
      activeTunnelUrl = null;
      if (code !== 0 && code !== null) {
        clearTimeout(timeout);
        reject(new Error(`cloudflared exited with code ${code}`));
      }
    });
  });
}

export function stopTunnel(): void {
  if (activeTunnel) {
    activeTunnel.kill('SIGTERM');
    activeTunnel = null;
    activeTunnelUrl = null;
  }
}

export function getTunnelUrl(): string | null {
  return activeTunnelUrl;
}

export function isTunnelRunning(): boolean {
  return activeTunnel !== null;
}

