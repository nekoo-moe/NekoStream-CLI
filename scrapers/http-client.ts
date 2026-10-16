/**
 * Shared HTTP Infrastructure for Scrapers
 *
 * Provides shared host throttling, exponential backoff with jitter,
 * abort signal helpers, and shared known-blocked host cache.
 */

import { HostThrottle } from './fingerprint'

/**
 * Global shared host throttle instance (800ms minimum spacing between requests per host).
 * Sharing this across providers ensures requests to the same CDN / media host do not collide.
 */
export const sharedHostThrottle = new HostThrottle(800)

/**
 * Hosts confirmed to block raw fetch() (returning 403, 520, or CF challenge).
 * Providers check this set to immediately escalate to browser-based crawling.
 */
export const sharedBlockedHosts = new Set<string>(['animevietsub.bz'])

/**
 * Exponential backoff with random jitter to avoid thundering-herd on retry.
 */
export function jitteredWait(
  attempt: number,
  baseMs = 1000,
  maxMs = 8000
): Promise<void> {
  const backoff = Math.min(baseMs * Math.pow(2, attempt), maxMs)
  const jitter = Math.floor(Math.random() * 1000)
  return new Promise((resolve) => setTimeout(resolve, backoff + jitter))
}

/**
 * Creates an AbortSignal with an automatic timeout and a cleanup callback.
 */
export function createTimeoutController(timeoutMs: number): {
  signal: AbortSignal
  clear: () => void
} {
  const controller = new AbortController()
  const timeout = setTimeout(() => controller.abort(), timeoutMs)
  return {
    signal: controller.signal,
    clear: () => clearTimeout(timeout)
  }
}

/**
 * Wrapper around global fetch that enforces a timeout and signal cleanup.
 */
export async function fetchWithTimeout(
  url: string,
  init: RequestInit = {},
  timeoutMs = 20000
): Promise<Response> {
  const { signal, clear } = createTimeoutController(timeoutMs)
  try {
    const response = await fetch(url, {
      ...init,
      signal
    })
    return response
  } finally {
    clear()
  }
}

