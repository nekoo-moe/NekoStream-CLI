/**
 * Security and routing policies for the Electron player runtime.
 */

import {
  AD_HOST_FRAGMENTS,
  AD_PROBE_HOSTS,
  isIntrusiveAdHost
} from './scrapers/adblock-policy'

export const PROVIDER_LABELS = ['animevietsub', 'anime47', 'animehay'] as const

export const STREAM_HOSTS = [
  'abyss.to',
  'abysscdn.com',
  'abyssplayer.com',
  'abysshost.com',
  'abysscss.com',
  'hydrax.net',
  'playhydrax.com',
  'short.ink',
  'iamcdn.net',
  'googleapiscdn.com',
  'googleapis.com',
  'gstatic.com',
  'localhost',
  '127.0.0.1'
] as const

export interface StreamPayload {
  url: string
  headers: Record<string, string>
  localStorageState: Record<string, string>
  [key: string]: any
}

export function hostnameOf(url?: string | null): string {
  if (!url) return ''
  try {
    return new URL(url).hostname.toLowerCase()
  } catch {
    return ''
  }
}

/** True when hostname equals one of `hosts` or is a subdomain of one. */
export function hostMatches(hostname: string, hosts: readonly string[]): boolean {
  if (!hostname) return false
  const lower = hostname.toLowerCase()
  return hosts.some(h => lower === h || lower.endsWith('.' + h))
}

/** True when the registrable label of `hostname` is a known provider. */
export function isProviderHost(hostname: string): boolean {
  if (!hostname) return false
  const parts = hostname.toLowerCase().split('.')
  if (parts.length < 2) return false
  const label = parts[parts.length - 2]
  return (PROVIDER_LABELS as readonly string[]).includes(label)
}

export function isStreamHost(hostname: string): boolean {
  return hostMatches(hostname, STREAM_HOSTS)
}

export function isPlaybackHost(
  hostname: string,
  payloadHosts: readonly string[] = []
): boolean {
  return (
    isProviderHost(hostname) ||
    isStreamHost(hostname) ||
    payloadHosts.includes(hostname.toLowerCase())
  )
}

/**
 * Validate and parse the base64-encoded stream payload from the environment.
 */
export function parseStreamPayload(encoded: string): StreamPayload {
  let parsed: any
  try {
    parsed = JSON.parse(Buffer.from(encoded, 'base64').toString('utf-8'))
  } catch (err: any) {
    throw new Error('Stream payload is not valid base64 JSON: ' + err.message)
  }
  if (!parsed || typeof parsed !== 'object' || Array.isArray(parsed)) {
    throw new Error('Stream payload must be a JSON object')
  }
  if (typeof parsed.url !== 'string' || !/^https?:\/\//i.test(parsed.url)) {
    throw new Error('Stream payload is missing an http(s) url')
  }

  const headers: Record<string, string> = {}
  const source = parsed.headers && typeof parsed.headers === 'object' ? parsed.headers : {}
  for (const name of ['Referer', 'Origin', 'User-Agent']) {
    if (typeof source[name] === 'string' && source[name]) {
      headers[name] = source[name]
    }
  }

  const localStorageState: Record<string, string> = {}
  if (parsed.localStorageState && typeof parsed.localStorageState === 'object') {
    for (const [k, v] of Object.entries(parsed.localStorageState)) {
      if (typeof v === 'string') {
        localStorageState[k] = v
      }
    }
  }

  return { ...parsed, url: parsed.url, headers, localStorageState }
}

export { AD_HOST_FRAGMENTS, AD_PROBE_HOSTS, isIntrusiveAdHost }

