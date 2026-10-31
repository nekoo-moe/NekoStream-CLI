/**
 * Watch Party — Tailscale Inter-connectivity Service
 *
 * Detects Tailscale network presence, Tailnet IP (100.64.0.0/10),
 * MagicDNS hostname, and optional Tailscale Funnel.
 */

import * as os from 'os';
import * as fs from 'fs';
import { execSync, spawn, type ChildProcess } from 'child_process';
import type { TailscaleContext } from './types.js';

let funnelProcess: ChildProcess | null = null;
let funnelPort: number | null = null;
let funnelUrl: string | null = null;

/**
 * Common Tailscale CLI paths across platforms
 */
const COMMON_PATHS: string[] = [
  'C:\\Program Files\\Tailscale\\tailscale.exe',
  'C:\\Program Files\\Tailscale IPN\\tailscale.exe',
  'C:\\Program Files (x86)\\Tailscale\\tailscale.exe',
  '/usr/bin/tailscale',
  '/usr/local/bin/tailscale',
  '/Applications/Tailscale.app/Contents/MacOS/Tailscale',
];

/**
 * Find the tailscale CLI executable if available
 */
export function getTailscaleBinaryPath(): string | null {
  // Check system PATH
  try {
    const cmd = process.platform === 'win32' ? 'where tailscale' : 'which tailscale';
    const output = execSync(cmd, { encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] }).trim();
    const first = output.split(/[\r\n]+/)[0]?.trim();
    if (first && fs.existsSync(first)) {
      return first;
    }
  } catch {
    // Not in PATH
  }

  // Check known locations
  for (const candidate of COMMON_PATHS) {
    if (fs.existsSync(candidate)) {
      return candidate;
    }
  }

  return null;
}

/**
 * Check if an IPv4 address is in the CGNAT/Tailscale range 100.64.0.0/10
 * (First octet 100, second octet 64-127)
 */
function isTailscaleIpv4(ip: string): boolean {
  const parts = ip.split('.').map((p) => parseInt(p, 10));
  if (parts.length !== 4) return false;
  const [o1, o2] = parts;
  return o1 === 100 && o2 !== undefined && o2 >= 64 && o2 <= 127;
}

/**
 * Scan system network interfaces for Tailscale IPs
 */
export function getTailscaleInterfaceIps(): { ipv4: string | null; ipv6: string | null } {
  const interfaces = os.networkInterfaces();
  let ipv4: string | null = null;
  let ipv6: string | null = null;

  for (const [name, addrs] of Object.entries(interfaces)) {
    if (!addrs) continue;
    const isTailscaleName = /tailscale|utun/i.test(name);

    for (const addr of addrs) {
      if (addr.family === 'IPv4' || (addr as any).family === 4) {
        if (isTailscaleIpv4(addr.address) || (isTailscaleName && !addr.internal)) {
          ipv4 = addr.address;
        }
      } else if (addr.family === 'IPv6' || (addr as any).family === 6) {
        if (addr.address.toLowerCase().startsWith('fd7a:115c:a1e0:') || (isTailscaleName && !addr.internal)) {
          ipv6 = addr.address;
        }
      }
    }
  }

  return { ipv4, ipv6 };
}

/**
 * Query Tailscale daemon status via `tailscale status --json`
 */
function queryTailscaleStatusJson(binPath: string): any {
  try {
    const raw = execSync(`"${binPath}" status --json`, {
      encoding: 'utf8',
      timeout: 2500,
      stdio: ['ignore', 'pipe', 'ignore'],
    });
    return JSON.parse(raw);
  } catch {
    return null;
  }
}

/**
 * Get comprehensive Tailscale status context
 */
export function getTailscaleInfo(): TailscaleContext {
  const binPath = getTailscaleBinaryPath();
  const ifaceIps = getTailscaleInterfaceIps();

  const ctx: TailscaleContext = {
    installed: Boolean(binPath || ifaceIps.ipv4 || ifaceIps.ipv6),
    active: false,
    ip: ifaceIps.ipv4,
    ipv6: ifaceIps.ipv6,
    magicDns: null,
    nodeName: null,
    backendState: 'NoState',
    funnelAvailable: false,
    funnelRunning: Boolean(funnelProcess && !funnelProcess.killed),
    funnelUrl,
  };

  if (!binPath) {
    if (ifaceIps.ipv4) {
      ctx.active = true;
      ctx.backendState = 'Running';
    }
    return ctx;
  }

  const status = queryTailscaleStatusJson(binPath);
  if (!status) {
    if (ifaceIps.ipv4) {
      ctx.active = true;
      ctx.backendState = 'Running';
    }
    return ctx;
  }

  ctx.backendState = status.BackendState || (status.Self?.Online ? 'Running' : 'Stopped');
  ctx.active = ctx.backendState === 'Running';
  ctx.nodeName = status.Self?.HostName || os.hostname();

  // Tailscale IPs from status
  if (Array.isArray(status.Self?.TailscaleIPs) && status.Self.TailscaleIPs.length > 0) {
    for (const ip of status.Self.TailscaleIPs) {
      if (ip.includes(':')) {
        if (!ctx.ipv6) ctx.ipv6 = ip;
      } else {
        if (!ctx.ip) ctx.ip = ip;
      }
    }
  }

  // MagicDNS (DNSName usually ends in e.g. .ts.net)
  if (status.Self?.DNSName) {
    ctx.magicDns = status.Self.DNSName.replace(/\.$/, '');
  }

  // Check if Funnel or HTTPS is supported
  if (status.CertDomains && status.CertDomains.length > 0) {
    ctx.funnelAvailable = true;
  }

  return ctx;
}

/**
 * Start Tailscale Funnel on a given port
 */
export async function startFunnel(port: number): Promise<string> {
  const binPath = getTailscaleBinaryPath();
  if (!binPath) {
    throw new Error('Tailscale CLI không được tìm thấy trên hệ thống.');
  }

  if (funnelProcess && funnelPort === port && funnelUrl) {
    return funnelUrl;
  }

  stopFunnel();

  return new Promise((resolve, reject) => {
    let resolved = false;
    const proc = spawn(binPath, ['funnel', String(port)], {
      stdio: ['ignore', 'pipe', 'pipe'],
      windowsHide: true,
    });

    funnelProcess = proc;
    funnelPort = port;

    const timeout = setTimeout(() => {
      if (!resolved) {
        resolved = true;
        // Fallback to MagicDNS if timeout
        const info = getTailscaleInfo();
        const fallbackUrl = info.magicDns ? `https://${info.magicDns}` : `http://${info.ip}:${port}`;
        funnelUrl = fallbackUrl;
        resolve(fallbackUrl);
      }
    }, 8000);

    const onData = (data: Buffer): void => {
      const text = data.toString();
      const match = text.match(/https:\/\/[^\s]+/i);
      if (match && !resolved) {
        resolved = true;
        clearTimeout(timeout);
        funnelUrl = match[0].trim();
        resolve(funnelUrl);
      }
    };

    proc.stdout?.on('data', onData);
    proc.stderr?.on('data', onData);

    proc.on('error', (err) => {
      if (!resolved) {
        resolved = true;
        clearTimeout(timeout);
        reject(err);
      }
    });

    proc.on('exit', (code) => {
      funnelProcess = null;
      funnelPort = null;
      funnelUrl = null;
      if (!resolved) {
        resolved = true;
        clearTimeout(timeout);
        reject(new Error(`Tailscale funnel thoát với mã ${code}`));
      }
    });
  });
}

/**
 * Stop Tailscale Funnel
 */
export function stopFunnel(): void {
  if (funnelProcess) {
    try {
      funnelProcess.kill();
    } catch {
      // ignore
    }
    funnelProcess = null;
    funnelPort = null;
    funnelUrl = null;
  }
}
