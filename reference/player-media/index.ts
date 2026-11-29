/** Characterization boundary for the unchanged Electron media transformations.
 * The callback is explicit input rather than an unrecordable JavaScript closure.
 * Runtime/browser I/O is tested independently by the native transport harness.
 */
import { createRequire } from 'node:module'
const { proxyUrl, rewritePlaylist, unwrapPngTransportStream } = createRequire(import.meta.url)('./original-proxy.cjs')

export function mediaTransform(requestJson: string): string {
  let request: any
  try { request = JSON.parse(requestJson) } catch { return JSON.stringify({error:'invalid_request'}) }
  if (!request || typeof request !== 'object' || Array.isArray(request)) return JSON.stringify({error:'invalid_request'})
  if (request.operation === 'url') {
    if (typeof request.url !== 'string' || typeof request.referer !== 'string') return JSON.stringify({error:'invalid_url_input'})
    return JSON.stringify({value:proxyUrl(request.url, request.referer)})
  }
  if (request.operation === 'playlist') {
    if (typeof request.text !== 'string' || typeof request.base !== 'string' || typeof request.referer !== 'string' || !Array.isArray(request.hosts) || !request.hosts.every((value: any) => typeof value === 'string')) return JSON.stringify({error:'invalid_playlist_input'})
    const validator = (input: string) => {
      try { const url = new URL(new URL(input).searchParams.get('url') || ''); return request.hosts.includes(url.hostname) } catch { return false }
    }
    try { return JSON.stringify({value:rewritePlaylist(request.text, request.base, request.referer, validator)}) }
    catch (error: any) { return JSON.stringify({error:error.message}) }
  }
  if (request.operation === 'unwrap') {
    if (!Array.isArray(request.bytes) || !request.bytes.every((value: any) => Number.isInteger(value) && value >= 0 && value <= 255)) return JSON.stringify({error:'invalid_bytes'})
    const result = unwrapPngTransportStream(Uint8Array.from(request.bytes))
    return JSON.stringify({value:result ? Buffer.from(result).toString('hex') : null})
  }
  return JSON.stringify({error:'invalid_operation'})
}
