// The direct-media branch's custom protocol. HDX/DU iframe URLs never use it.
function proxyUrl(url, referer) {
  const params = new URLSearchParams({ url, referer })
  return `nekostream-media://proxy?${params}`
}

function rewritePlaylist(text, baseUrl, referer, parseProxy) {
  const wrap = (uri) => {
    if (uri.startsWith('data:')) return uri
    const wrapped = proxyUrl(new URL(uri, baseUrl).href, referer)
    if (!parseProxy(wrapped)) throw new Error('Playlist references a disallowed host')
    return wrapped
  }
  return text.split(/\r?\n/).map((line) => {
    if (!line.trim()) return line
    if (line.trim().startsWith('#')) return line.replace(/URI="([^"]+)"/g, (_, uri) => `URI="${wrap(uri)}"`)
    return wrap(line.trim())
  }).join('\n')
}

// Anime47's FE CDN prepends a complete PNG to each MPEG-TS segment. Hls.js
// can mistake bytes inside the image for audio; remove only a verified PNG
// followed by complete, aligned TS packets. Ordinary images/media stay intact.
function unwrapPngTransportStream(bytes) {
  const signature = [137, 80, 78, 71, 13, 10, 26, 10]
  if (!signature.every((byte, index) => bytes[index] === byte)) return null
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength)
  const prefixLimit = Math.min(bytes.length, 1024 * 1024)
  let offset = 8
  while (offset + 12 <= prefixLimit) {
    const length = view.getUint32(offset)
    const end = offset + 12 + length
    if (end > prefixLimit) return null
    const iend = bytes[offset + 4] === 73 && bytes[offset + 5] === 69 &&
      bytes[offset + 6] === 78 && bytes[offset + 7] === 68
    if (iend) {
      const remaining = bytes.length - end
      if (length !== 0 || remaining < 188 * 5 || remaining % 188 !== 0) return null
      for (let packet = end; packet < bytes.length; packet += 188) {
        if (bytes[packet] !== 0x47) return null
      }
      return bytes.subarray(end)
    }
    offset = end
  }
  return null
}

function installMediaProxy(targetSession, parseProxy, streamHeaders) {
  if (!parseProxy) throw new Error('Missing media proxy policy')
  targetSession.protocol.handle('nekostream-media', async (request) => {
    const isHead = request.method === 'HEAD'
    const failure = (message, status) => new Response(isHead ? null : message, { status })
    try {
      if (!['GET', 'HEAD'].includes(request.method)) return failure('Method not allowed', 405)
      const parsed = parseProxy(request.url)
      if (!parsed) return failure('Invalid media URL', 400)
      const headers = new Headers()
      for (const key of ['Range', 'If-Range', 'If-None-Match']) {
        const value = request.headers.get(key)
        if (value) headers.set(key, value)
      }
      for (const key of ['Referer', 'Origin', 'User-Agent']) {
        if (typeof streamHeaders[key] === 'string') headers.set(key, streamHeaders[key])
      }
      if (parsed.referer) headers.set('Referer', parsed.referer)
      let upstream
      let url = parsed.url
      for (let hop = 0; hop <= 5; hop++) {
        // Chromium validates an explicitly forwarded Referer against its
        // request policy. Its default cross-origin policy strips the path and
        // rejects our provider's full watch-page Referer as invalid. The
        // allowlisted media transport intentionally preserves that Referer.
        upstream = await targetSession.fetch(url, {
          method: request.method, headers, redirect: 'manual', signal: request.signal,
          referrer: parsed.referer || streamHeaders.Referer || '',
          referrerPolicy: 'unsafe-url'
        })
        if (![301, 302, 303, 307, 308].includes(upstream.status)) break
        const location = upstream.headers.get('location')
        await upstream.body?.cancel()
        if (!location || hop === 5) throw new Error('Invalid media redirect')
        const next = new URL(location, url).href
        if (!parseProxy(proxyUrl(next, parsed.referer))) throw new Error('Disallowed media redirect')
        url = next
      }
      const outputHeaders = new Headers(upstream.headers)
      outputHeaders.set('Access-Control-Allow-Origin', '*')
      const type = upstream.headers.get('content-type') || ''
      const noBody = isHead || [204, 205, 304].includes(upstream.status)
      if (!noBody && upstream.ok && (/mpegurl/i.test(type) || /\.m3u8(?:[?#]|$)/i.test(url))) {
        const rewritten = rewritePlaylist(await upstream.text(), url, parsed.referer, parseProxy)
        for (const key of ['Content-Length', 'Content-Encoding', 'ETag']) outputHeaders.delete(key)
        outputHeaders.set('Content-Type', 'application/vnd.apple.mpegurl')
        return new Response(rewritten, { status: upstream.status, headers: outputHeaders })
      }
      if (!noBody && upstream.ok && !request.headers.has('Range') &&
          /^cdn[1-7]\.nonprofitimgs\.asia$/i.test(new URL(url).hostname) && /^image\/png\b/i.test(type)) {
        const bytes = new Uint8Array(await upstream.arrayBuffer())
        const segment = unwrapPngTransportStream(bytes)
        if (segment) {
          for (const key of ['Content-Length', 'Content-Encoding', 'Content-Range', 'Accept-Ranges', 'ETag']) outputHeaders.delete(key)
          outputHeaders.set('Content-Type', 'video/mp2t')
          return new Response(segment, { status: 200, headers: outputHeaders })
        }
        return new Response(bytes, { status: upstream.status, statusText: upstream.statusText, headers: outputHeaders })
      }
      if (noBody) await upstream.body?.cancel()
      return new Response(noBody ? null : upstream.body, { status: upstream.status, statusText: upstream.statusText, headers: outputHeaders })
    } catch (error) {
      if (process.env.NEKOSTREAM_CLI_DEBUG === '1') {
        const reason = String(error?.message || error?.name || 'Unknown network error')
          .replace(/(?:https?|nekostream-media):[^\s'"<>]+/gi, '[remote URL]')
        console.error('[Media Proxy]', reason)
      }
      return failure('Media request failed', 502)
    }
  })
}
module.exports = { proxyUrl, rewritePlaylist, unwrapPngTransportStream, installMediaProxy }
