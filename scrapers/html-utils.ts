/**
 * Pure HTML and URL utilities for scrapers.
 */

/**
 * HTML entity decoder supporting standard named entities and numeric (dec/hex) entities.
 */
export function decodeHtml(html: string): string {
  if (!html) return ''
  return html
    .replace(/&amp;/g, '&')
    .replace(/&lt;/g, '<')
    .replace(/&gt;/g, '>')
    .replace(/&quot;/g, '"')
    .replace(/&#039;/g, "'")
    .replace(/&#x27;/g, "'")
    .replace(/&#x2F;/g, '/')
    .replace(/&#47;/g, '/')
    .replace(/&nbsp;/g, ' ')
    .replace(/&#(\d+);/g, (_, dec) => {
      const code = Number(dec)
      return !Number.isNaN(code) ? String.fromCharCode(code) : ''
    })
    .replace(/&#x([0-9a-fA-F]+);/g, (_, hex) => {
      const code = parseInt(hex, 16)
      return !Number.isNaN(code) ? String.fromCharCode(code) : ''
    })
    .trim()
}

/**
 * Resolves relative URLs to fully qualified absolute URLs against a given base URL.
 */
export function absolutizeUrl(baseUrl: string, input: string): string {
  const value = String(input || '').trim()
  if (!value) return ''
  if (value.startsWith('http://') || value.startsWith('https://')) return value
  if (value.startsWith('//')) return `https:${value}`

  const base = baseUrl.replace(/\/+$/, '')
  if (value.startsWith('/')) return `${base}${value}`
  return `${base}/${value.replace(/^\/+/, '')}`
}

/**
 * Checks whether an error represents a request timeout or abortion.
 */
export function isTimeoutLikeError(error: unknown): boolean {
  if (!(error instanceof Error)) return false
  const msg = error.message.toLowerCase()
  return error.name === 'AbortError' || msg.includes('timeout') || msg.includes('aborted')
}

