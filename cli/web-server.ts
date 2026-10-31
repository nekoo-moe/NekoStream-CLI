import http from 'node:http'
import fs from 'node:fs'
import path from 'node:path'
import os from 'node:os'
import { exec, execSync } from 'node:child_process'
import { WebSocketServer, type WebSocket } from 'ws'
import * as roomManager from './party/room-manager.js'
import * as tunnelService from './party/tunnel-service.js'
import * as tailscaleService from './party/tailscale-service.js'
import type { SignalingMessage } from './party/types.js'
import chalk from 'chalk'
import { palette } from './theme'
import { getVersion } from '../ui'
import { getProvider } from '../providers'
import { PROVIDER_IDS, type ProviderId } from '../provider-types'
import {
  loadHistory,
  saveHistoryEntry,
  loadSettings,
  saveSettings,
  loadAuthSession,
  saveAuthSession,
  clearAuthSession,
  saveHomeCache,
  loadHomeCache,
  type AuthSession,
  type StoredCookie,
} from '../storage'
import {
  getAuthStatus,
  logoutProvider,
  loginAnimeVietsubInteractive,
  fetchAnimeVietsubList,
} from '../scrapers/auth-service'
import { debugLog, debugError, debugWarn } from '../logger'
import { anilistApi } from '../scrapers/anilist-api'
import type { VideoServer } from '../scrapers/base'
import { getProviderBaseUrl } from '../scrapers/domain-resolver'
import { parseUserProfile } from '../scrapers/auth/animevietsub/parsers'
import { setBrowsingPresence, setWatchingPresence, clearDiscordPresence } from '../discord'

const MIME_TYPES: Record<string, string> = {
  '.html': 'text/html; charset=utf-8',
  '.js': 'application/javascript; charset=utf-8',
  '.mjs': 'application/javascript; charset=utf-8',
  '.css': 'text/css; charset=utf-8',
  '.json': 'application/json; charset=utf-8',
  '.png': 'image/png',
  '.jpg': 'image/jpeg',
  '.jpeg': 'image/jpeg',
  '.webp': 'image/webp',
  '.svg': 'image/svg+xml',
  '.ico': 'image/x-icon',
  '.woff': 'font/woff',
  '.woff2': 'font/woff2',
  '.ttf': 'font/ttf',
}

let cachedPlayerCoreJs: string | null = null

function sendJson(res: http.ServerResponse, statusCode: number, data: unknown): void {
  const json = JSON.stringify(data)
  res.writeHead(statusCode, {
    'Content-Type': 'application/json; charset=utf-8',
    'Access-Control-Allow-Origin': '*',
    'Access-Control-Allow-Methods': 'GET, POST, OPTIONS',
    'Access-Control-Allow-Headers': 'Content-Type, Authorization',
  })
  res.end(json)
}

function sendError(res: http.ServerResponse, statusCode: number, message: string): void {
  sendJson(res, statusCode, { error: message })
}

function cleanSynopsis(text?: string): string {
  if (!text) return ''
  return text
    .replace(/<br\s*\/?>/gi, ' ')
    .replace(/<\/p>/gi, ' ')
    .replace(/<[^>]+>/g, '')
    .replace(/&quot;/g, '"')
    .replace(/&#039;/g, "'")
    .replace(/&apos;/g, "'")
    .replace(/&amp;/g, '&')
    .replace(/&lt;/g, '<')
    .replace(/&gt;/g, '>')
    .replace(/&nbsp;/g, ' ')
    .replace(/\s+/g, ' ')
    .trim()
}

function parseJsonBody<T>(req: http.IncomingMessage): Promise<T> {
  return new Promise((resolve, reject) => {
    let body = ''
    req.on('data', (chunk) => {
      body += chunk
      if (body.length > 1e6) {
        req.destroy()
        reject(new Error('Payload too large'))
      }
    })
    req.on('end', () => {
      try {
        resolve(body ? JSON.parse(body) : {})
      } catch (err) {
        reject(err)
      }
    })
    req.on('error', reject)
  })
}

function resolveWebDistDir(): string | null {
  const candidates = [
    path.join(__dirname, '..', 'web', 'dist'),
    path.join(process.cwd(), 'web', 'dist'),
    path.join(__dirname, '..', 'dist', 'web'),
    path.join(process.cwd(), 'dist', 'web'),
    path.join(__dirname, '..', '..', 'web', 'dist'),
    path.join(__dirname, '..', '..', 'dist', 'web'),
  ]
  for (const dir of candidates) {
    if (fs.existsSync(dir) && fs.existsSync(path.join(dir, 'index.html'))) {
      return dir
    }
  }
  return null
}

export function ensureWebBuilt(): void {
  if (resolveWebDistDir()) return
  const webDirCandidates = [
    path.join(process.cwd(), 'web'),
    path.join(__dirname, '..', 'web'),
    path.join(__dirname, '..', '..', 'web'),
  ]
  for (const webDir of webDirCandidates) {
    if (fs.existsSync(path.join(webDir, 'package.json'))) {
      try {
        console.log('[NekoStream Web] Chưa tìm thấy bản build giao diện, đang tự động build...')
        execSync('npm run build', { cwd: webDir, stdio: 'inherit' })
        break
      } catch (e) {
        debugError('Không thể tự động build web:', e)
      }
    }
  }
}

function serveStatic(reqPath: string, distDir: string, res: http.ServerResponse): void {
  const safePath = path.normalize(decodeURIComponent(reqPath)).replace(/^(\.\.[/\\])+/, '')
  let filePath = path.join(distDir, safePath)

  if (fs.existsSync(filePath) && fs.statSync(filePath).isDirectory()) {
    filePath = path.join(filePath, 'index.html')
  }

  // SPA fallback
  if (!fs.existsSync(filePath)) {
    filePath = path.join(distDir, 'index.html')
  }

  if (!fs.existsSync(filePath)) {
    sendError(res, 404, 'Web assets not found. Run npm run web:build first.')
    return
  }

  const ext = path.extname(filePath).toLowerCase()
  const mimeType = MIME_TYPES[ext] || 'application/octet-stream'

  try {
    const content = fs.readFileSync(filePath)
    res.writeHead(200, {
      'Content-Type': mimeType,
      'Access-Control-Allow-Origin': '*',
      'Cache-Control': ext === '.html' ? 'no-cache' : 'public, max-age=31536000, immutable',
    })
    res.end(content)
  } catch (err) {
    debugError('Error serving static file', err)
    sendError(res, 500, 'Internal Server Error')
  }
}

export function openBrowser(url: string): void {
  const startCmd =
    process.platform === 'darwin' ? 'open' : process.platform === 'win32' ? 'start' : 'xdg-open'
  exec(`${startCmd} ${url}`, (err) => {
    if (err) {
      debugLog('Could not auto-open browser', err.message)
    }
  })
}

const detailMemoryCache = new Map<string, { detail: any; episodes: any; timestamp: number }>()
const DETAIL_CACHE_TTL = 15 * 60 * 1000 // 15 mins

const scheduleMemoryCache = new Map<string, { schedule: any; timestamp: number }>()
const SCHEDULE_CACHE_TTL = 30 * 60 * 1000 // 30 mins

const homeMemoryCache = new Map<string, { data: any; timestamp: number }>()
const HOME_CACHE_TTL = 15 * 60 * 1000 // 15 mins

const serversMemoryCache = new Map<string, { servers: VideoServer[]; timestamp: number }>()
const SERVERS_CACHE_TTL = 15 * 60 * 1000 // 15 mins

const streamMemoryCache = new Map<string, { stream: any; timestamp: number }>()
const STREAM_CACHE_TTL = 15 * 60 * 1000 // 15 mins

export async function handleApiRoute(
  req: http.IncomingMessage,
  res: http.ServerResponse,
  urlObj: URL
): Promise<boolean> {
  const pathname = urlObj.pathname

  if (req.method === 'OPTIONS') {
    res.writeHead(204, {
      'Access-Control-Allow-Origin': '*',
      'Access-Control-Allow-Methods': 'GET, POST, OPTIONS',
      'Access-Control-Allow-Headers': 'Content-Type, Authorization',
    })
    res.end()
    return true
  }

  if (!pathname.startsWith('/api/')) {
    return false
  }

  const providerParam = (urlObj.searchParams.get('provider') || 'animevietsub') as ProviderId
  const providerId: ProviderId = PROVIDER_IDS.includes(providerParam) ? providerParam : 'animevietsub'

  try {
    if (pathname === '/api/health') {
      sendJson(res, 200, { status: 'ok', version: '2026.4.5' })
      return true
    }

    if (pathname === '/api/providers') {
      const providers = PROVIDER_IDS.map((id) => ({
        id,
        name: id === 'animevietsub' ? 'AnimeVietsub' : id === 'anime47' ? 'Anime47' : 'AnimeHay',
        isDefault: id === 'animevietsub',
        isDeprecated: id === 'anime47' || id === 'animehay',
        warning:
          id === 'anime47' || id === 'animehay'
            ? 'Provider này có thể không còn hoạt động đúng chức năng, khuyên bạn chuyển sang sử dụng AnimeVietsub Provider để có trải nghiệm tốt nhất.'
            : undefined,
      }))
      sendJson(res, 200, { providers })
      return true
    }

    if (pathname === '/api/home') {
      const cacheKey = providerId
      const memEntry = homeMemoryCache.get(cacheKey)
      let cachedData = memEntry && Date.now() - memEntry.timestamp < HOME_CACHE_TTL ? memEntry.data : null
      if (!cachedData) {
        cachedData = loadHomeCache(providerId, HOME_CACHE_TTL)
        if (cachedData) {
          homeMemoryCache.set(cacheKey, { data: cachedData, timestamp: Date.now() })
        }
      }
      if (cachedData) {
        const history = loadHistory()
        sendJson(res, 200, {
          ...cachedData,
          continueWatching: history.slice(0, 10),
        })
        return true
      }

      const provider = getProvider(providerId)
      const [trending, latest, upcoming] = await Promise.all([
        provider.getHomeCards('trending').catch(() => []),
        provider.getHomeCards('latest').catch(() => []),
        provider.getHomeCards('upcoming').catch(() => []),
      ])

      for (const item of upcoming) {
        if (item.description) item.description = cleanSynopsis(item.description)
      }

      // Enrich top spotlight candidates with AniList HD images and metadata without Playwright
      const spotlightCandidates = trending.slice(0, 6)
      await Promise.allSettled(
        spotlightCandidates.map(async (card) => {
          try {
            const meta = await anilistApi.getEnhancedMetadata(
              card.title,
              card.titleAlt || card.originalTitle
            )
            if (meta) {
              if (meta.banner) card.banner = meta.banner
              if (meta.cover) card.cover = meta.cover
              if (meta.synopsis) card.description = meta.synopsis
              if (meta.genres && meta.genres.length > 0) card.tags = meta.genres
              if (meta.score && !card.rating) card.rating = meta.score / 10
            }
          } catch {
            /* non-fatal */
          }
        })
      )

      const history = loadHistory()
      const billboard = trending.length > 0 ? trending[0] : latest.length > 0 ? latest[0] : null
      const homeData = {
        billboard,
        trending,
        latest,
        upcoming,
      }
      homeMemoryCache.set(cacheKey, { data: homeData, timestamp: Date.now() })
      saveHomeCache(cacheKey, homeData)
      sendJson(res, 200, {
        ...homeData,
        continueWatching: history.slice(0, 10),
      })
      return true
    }

    if (pathname === '/api/cards') {
      const section = (urlObj.searchParams.get('section') || 'trending') as 'trending' | 'latest' | 'upcoming'
      const page = Math.max(1, parseInt(urlObj.searchParams.get('page') || '1', 10))
      const provider = getProvider(providerId)
      const results = await provider.getHomeCards(section, page).catch(() => [])
      for (const item of results) {
        if (item.description) item.description = cleanSynopsis(item.description)
      }
      sendJson(res, 200, { section, page, results })
      return true
    }

    if (pathname === '/api/genre') {
      const genre = urlObj.searchParams.get('genre') || ''
      const page = Math.max(1, parseInt(urlObj.searchParams.get('page') || '1', 10))
      if (!genre) {
        sendError(res, 400, 'Missing genre parameter')
        return true
      }
      const cacheKey = `${providerId}:genre:${genre}:${page}`
      const cached = detailMemoryCache.get(cacheKey)
      if (cached && Date.now() - cached.timestamp < DETAIL_CACHE_TTL) {
        sendJson(res, 200, { genre, page, results: cached.detail })
        return true
      }

      const provider = getProvider(providerId)
      const results = await provider.getAnimeByGenre(genre, page).catch(() => [])
      for (const item of results) {
        if (item.description) item.description = cleanSynopsis(item.description)
      }
      detailMemoryCache.set(cacheKey, { detail: results, episodes: [], timestamp: Date.now() })
      sendJson(res, 200, { genre, page, results })
      return true
    }

    if (pathname === '/api/enrich') {
      const title = urlObj.searchParams.get('title') || ''
      const alt = urlObj.searchParams.get('alt') || ''
      if (!title) {
        sendJson(res, 200, { data: null })
        return true
      }
      try {
        const meta = await anilistApi.getEnhancedMetadata(title, alt || undefined)
        if (meta?.synopsis) {
          meta.synopsis = cleanSynopsis(meta.synopsis)
        }
        sendJson(res, 200, { data: meta })
      } catch {
        sendJson(res, 200, { data: null })
      }
      return true
    }

    if (pathname === '/api/search') {
      const q = urlObj.searchParams.get('q') || ''
      if (!q.trim()) {
        sendJson(res, 200, { results: [] })
        return true
      }
      const provider = getProvider(providerId)
      const results = await provider.search(q.trim())
      sendJson(res, 200, { results })
      return true
    }

    if (pathname === '/api/detail') {
      const id = urlObj.searchParams.get('id') || ''
      if (!id) {
        sendError(res, 400, 'Missing anime id')
        return true
      }
      const cacheKey = `${providerId}:${id}`
      const cached = detailMemoryCache.get(cacheKey)
      if (cached && Date.now() - cached.timestamp < DETAIL_CACHE_TTL) {
        sendJson(res, 200, { detail: cached.detail, episodes: cached.episodes })
        return true
      }

      const provider = getProvider(providerId)
      const [detail, episodes] = await Promise.all([
        provider.getAnimeDetail(id),
        provider.getEpisodes(id).catch(() => []),
      ])

      if (detail) {
        if (detail.description && /kanefusa|fansub|webdescription|vua hải tặc đảo hải tặc/i.test(detail.description)) {
          detail.description = undefined
        }
        if (detail.description) {
          detail.description = cleanSynopsis(detail.description)
        }

        try {
          const meta = await anilistApi.getEnhancedMetadata(detail.title, detail.titleAlt)
          if (meta) {
            if (meta.banner && !detail.banner) detail.banner = meta.banner
            if (meta.cover && (!detail.cover || detail.cover.includes('animevietsub'))) {
              detail.cover = meta.cover
            }
            if (meta.synopsis && (!detail.description || detail.description.length < 25)) {
              detail.description = cleanSynopsis(meta.synopsis)
            }
            if (meta.score && !detail.rating) {
              detail.rating = meta.score / 10
            }
          }
        } catch {
          /* non-fatal */
        }
      }

      detailMemoryCache.set(cacheKey, { detail, episodes, timestamp: Date.now() })
      sendJson(res, 200, { detail, episodes })
      return true
    }

    if (pathname === '/api/schedule') {
      const cacheKey = providerId
      const cached = scheduleMemoryCache.get(cacheKey)
      if (cached && Date.now() - cached.timestamp < SCHEDULE_CACHE_TTL) {
        sendJson(res, 200, { schedule: cached.schedule })
        return true
      }

      const provider = getProvider(providerId)
      const schedule = await provider.getSchedule().catch(() => [])
      scheduleMemoryCache.set(cacheKey, { schedule, timestamp: Date.now() })
      sendJson(res, 200, { schedule })
      return true
    }

    if (pathname === '/api/servers') {
      const episodeId = urlObj.searchParams.get('episodeId') || ''
      if (!episodeId) {
        sendError(res, 400, 'Missing episodeId')
        return true
      }
      const cacheKey = `${providerId}:${episodeId}`
      const cached = serversMemoryCache.get(cacheKey)
      if (cached && Date.now() - cached.timestamp < SERVERS_CACHE_TTL) {
        sendJson(res, 200, { servers: cached.servers })
        return true
      }

      const provider = getProvider(providerId)
      let servers = await provider.getVideoServers(episodeId)
      servers = servers.sort((a, b) => {
        const score = (s: VideoServer) => {
          const n = (s.name || '').toUpperCase()
          if (n.includes('HDX') || n.includes('HYDRAX') || n.includes('ABYSS')) return 100
          if (n.includes('VIP')) return 80
          if (n.includes('FB')) return 70
          if (n.includes('GOOGLE')) return 60
          if (n.includes('DU')) return 10
          return 50
        }
        return score(b) - score(a)
      })
      serversMemoryCache.set(cacheKey, { servers, timestamp: Date.now() })
      sendJson(res, 200, { servers })
      return true
    }

    if (pathname === '/api/stream') {
      const embedUrl = urlObj.searchParams.get('serverUrl') || ''
      const name = urlObj.searchParams.get('serverName') || 'VIP'
      const type = urlObj.searchParams.get('serverType') || 'hls'
      const quality = urlObj.searchParams.get('serverQuality') || '1080p'
      const animeTitle = urlObj.searchParams.get('animeTitle') || ''
      const episodeTitle = urlObj.searchParams.get('episodeTitle') || ''

      if (!embedUrl) {
        sendError(res, 400, 'Missing serverUrl')
        return true
      }

      const cacheKey = `${providerId}:${embedUrl}`
      const cached = streamMemoryCache.get(cacheKey)
      if (cached && Date.now() - cached.timestamp < STREAM_CACHE_TTL) {
        if (cached.stream?.url && animeTitle) {
          setWatchingPresence(animeTitle, episodeTitle || 'Đang xem', providerId).catch(() => {})
        }
        sendJson(res, 200, { stream: cached.stream })
        return true
      }

      const server: VideoServer = {
        name,
        embedUrl,
        type,
        quality,
        source: providerId,
      }

      const provider = getProvider(providerId)
      const stream = await provider.extractStreamUrl(server)

      // Playback started through the web UI or desktop app: flip Discord
      // presence to "watching" from this process, the same way the
      // interactive CLI does when it launches its own player.
      if (stream?.url) {
        streamMemoryCache.set(cacheKey, { stream, timestamp: Date.now() })
        if (animeTitle) {
          setWatchingPresence(animeTitle, episodeTitle || 'Đang xem', providerId).catch(() => {})
        }
      }

      sendJson(res, 200, { stream })
      return true
    }

    // --- Patched Abyss Player Core (Disables ServiceWorker trap so Abyss serves direct MP4 video) ---
    if (pathname === '/api/player-core.js' && req.method === 'GET') {
      try {
        if (!cachedPlayerCoreJs) {
          const bundleUrl = 'https://iamcdn.net/player-v2/core.bundle.js'
          const bundleRes = await fetch(bundleUrl, {
            headers: {
              'User-Agent':
                'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0.0.0 Safari/537.36',
              Referer: 'https://abyssplayer.com/',
            },
          })
          if (!bundleRes.ok) {
            sendError(res, bundleRes.status, 'Failed to fetch upstream player core bundle')
            return true
          }
          let js = await bundleRes.text()
          // Force ServiceWorker detection to false so Abyss always falls back to native direct MP4 streams
          js = js.replace(/['"]serviceWor['"]\s*\+\s*[^i]+in\s+navigator/g, 'false')
          cachedPlayerCoreJs = js
        }

        res.writeHead(200, {
          'Content-Type': 'application/javascript; charset=utf-8',
          'Cache-Control': 'public, max-age=86400',
        })
        res.end(cachedPlayerCoreJs)
        return true
      } catch (err) {
        debugError('Proxy /api/player-core.js failed:', err)
        sendError(res, 502, 'Could not proxy player core bundle')
        return true
      }
    }

    // --- Cleaned Stream Embed Proxy (Neutralizes ads, popups & top-level redirects on mobile/tablet) ---
    if (pathname === '/api/embed') {
      const targetUrl = urlObj.searchParams.get('url')
      let referer = urlObj.searchParams.get('referer') || ''

      if (!targetUrl || !/^https?:\/\//i.test(targetUrl)) {
        sendError(res, 400, 'Invalid or missing target embed URL')
        return true
      }

      const slugMatch = targetUrl.match(/\/([a-zA-Z0-9_-]{7,17})(?:[?#]|$)/)
      const slug = urlObj.searchParams.get('v') || (slugMatch ? slugMatch[1] : '')

      const isAbyssOrHydrax =
        targetUrl.includes('abyss') ||
        targetUrl.includes('hydrax') ||
        targetUrl.includes('iamcdn') ||
        targetUrl.includes('short.ink')

      if (
        !referer ||
        referer === targetUrl ||
        (isAbyssOrHydrax && (referer.includes('abyss') || referer.includes('hydrax')))
      ) {
        const avs = getProviderBaseUrl('animevietsub') || 'https://animevietsub.news/'
        referer = avs.endsWith('/') ? avs : `${avs}/`
      }

      try {
        const response = await fetch(targetUrl, {
          headers: {
            'User-Agent':
              'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0.0.0 Safari/537.36',
            Referer: referer,
            Origin: new URL(referer).origin,
          },
        })

        if (!response.ok) {
          sendError(res, response.status, `Target embed returned HTTP ${response.status}`)
          return true
        }

        let html = await response.text()

        // 1. Injected Anti-Ad & Sandbox Shield script (runs before any vendor scripts)
        const shieldScript = `
<script>
(function() {
  // Ensure video player scripts (Abyss / Hydrax) can access the video slug via URL query parameters
  try {
    const slugVal = ${JSON.stringify(slug)};
    if (slugVal) {
      const u = new URL(window.location.href);
      if (!u.searchParams.get('v')) {
        u.searchParams.set('v', slugVal);
        window.history.replaceState(null, '', u.toString());
      }
    }
  } catch(e) {}

  // Neutralize window.open popups
  window.open = function() {
    return {
      closed: false,
      focus: function(){},
      blur: function(){},
      close: function(){},
      postMessage: function(){}
    };
  };

  // Neutralize programmatically clicked <a> tags for external ads
  const origCreateElement = document.createElement.bind(document);
  document.createElement = function(tagName, options) {
    const el = origCreateElement(tagName, options);
    if (typeof tagName === 'string' && tagName.toLowerCase() === 'a') {
      const origClick = el.click.bind(el);
      el.click = function() {
        const href = el.getAttribute('href') || '';
        if (href.startsWith('http') && !href.includes(location.hostname)) {
          return;
        }
        return origClick();
      };
    }
    return el;
  };

  // Prevent top-level redirect attempts without breaking frame detection (top !== self)
  try {
    const fakeTopLocation = {
      get href() { return window.location.href; },
      set href(_) {},
      replace: function() {},
      assign: function() {},
      reload: function() {}
    };
    const fakeTop = new Proxy(window, {
      get(target, prop) {
        if (prop === 'location') {
          return fakeTopLocation;
        }
        return Reflect.get(target, prop);
      },
      set(target, prop, value) {
        if (prop === 'location') {
          return true;
        }
        return Reflect.set(target, prop, value);
      }
    });
    Object.defineProperty(window, 'top', {
      get: function() { return fakeTop; },
      configurable: true
    });
  } catch(e) {}

  // Neutralize ServiceWorker registration so player falls back to direct native MP4 streams
  try {
    if (window.Navigator && window.Navigator.prototype) {
      delete window.Navigator.prototype.serviceWorker;
    }
  } catch(e) {}
  try {
    if (window.navigator) {
      delete window.navigator.serviceWorker;
    }
  } catch(e) {}

  // Pre-create dummy .notify element so malicious player destruction / anti-adblock modals are suppressed
  try {
    const dummyNotify = document.createElement('div');
    dummyNotify.className = 'notify';
    dummyNotify.style.display = 'none';
    (document.head || document.documentElement).appendChild(dummyNotify);
  } catch(e) {}

  // Prevent anti-adblock / anti-sandbox document.write overrides
  const origDocWrite = document.write.bind(document);
  document.write = function(content) {
    if (
      typeof content === 'string' &&
      (content.includes('AdBlock/Sandbox') ||
        content.includes('Due to certain reasons') ||
        content.includes('interfering with the loading'))
    ) {
      return;
    }
    return origDocWrite(content);
  };

  // Prevent disable-devtool traps from clearing console or freezing execution
  try {
    console.clear = function() {};
    Object.defineProperty(window, 'devtoolsFormatters', {
      get: function() { return []; },
      set: function() {},
      configurable: false
    });
    const origSessionGet = sessionStorage.getItem.bind(sessionStorage);
    sessionStorage.getItem = function(k) {
      if (k === 'devtool') return null;
      return origSessionGet(k);
    };
  } catch(e) {}

  // Immediate event capturer to kill mobile touch & click hijacking before vendor listeners receive them
  function isAdOverlay(el) {
    if (!el) return false;
    const id = (el.id || '').toLowerCase();
    const cls = (typeof el.className === 'string' ? el.className : '').toLowerCase();
    return id.includes('overlay') || cls.includes('overlay');
  }

  function trapAdEvent(e) {
    if (isAdOverlay(e.target)) {
      e.stopImmediatePropagation();
      e.preventDefault();
      try { e.target.remove(); } catch(err) {}
    }
  }

  window.addEventListener('touchstart', trapAdEvent, true);
  window.addEventListener('touchend', trapAdEvent, true);
  window.addEventListener('click', trapAdEvent, true);
  window.addEventListener('pointerdown', trapAdEvent, true);

  // Remove ad overlays immediately on load
  function purgeOverlays() {
    const overlay = document.getElementById('overlay');
    if (overlay) {
      overlay.onclick = null;
      overlay.ontouchend = null;
      overlay.style.display = 'none';
      overlay.remove();
    }
  }
  window.addEventListener('DOMContentLoaded', purgeOverlays);
  window.addEventListener('load', purgeOverlays);
})();
</script>
`

        // 2. Base tag so all relative assets (JS, CSS, fonts, chunks) load from target host
        const baseTag = `<base href="${targetUrl}">`

        // 3. String transformations to neutralize known click-stealing overlays & anti-embed redirects
        html = html.replace(/<div id=["']overlay["'][\s\S]*?<\/div>\s*<\/div>/gi, '<!-- overlay removed -->')
        html = html.replace(/<div id=["']overlay["']/gi, '<div id="overlay" style="display:none!important;pointer-events:none!important;"')
        html = html.replace(/var\s+urls\s*=\s*\[[\s\S]*?\]\.map[\s\S]*?;/g, 'var urls = [];')
        html = html.replace(/urls\s*=\s*\[[^\]]*\];?/g, 'urls = [];')
        html = html.replace(/popups\s*:\s*\[[^\]]*\]/gi, 'popups: []')
        html = html.replace(/overlay\.(onclick|ontouchend)\s*=\s*[^;]+;/g, '/* removed overlay handler */')
        html = html.replace(/adBlockDetected\s*=\s*\(\)\s*=>\s*\{[\s\S]*?\};?/g, 'adBlockDetected = () => {};')

        // Neutralize player destroy attempts and adblock detection triggers
        html = html.replace(/jwplayer\(\)\.remove\(\);?/gi, '/* neutralized jwplayer remove */')
        html = html.replace(/track\.window\s*>=\s*\d+/gi, 'false')

        // Route Abyss player bundle through patched proxy that forces native direct MP4 streams
        // Use absolute origin URL so the browser does not resolve it against the target host's <base> tag
        const reqHost = req.headers.host || 'localhost:3000'
        const reqProto = req.headers['x-forwarded-proto'] || 'http'
        const playerCoreUrl = `${reqProto}://${reqHost}/api/player-core.js`
        html = html.replace(/https?:\/\/iamcdn\.net\/player-v2\/core\.bundle\.js/g, playerCoreUrl)
        html = html.replace(/https?:\/\/iamcdn\.net\/player-v2\/lite\.bundle\.js/g, playerCoreUrl)

        // Neutralize Abyss / Hydrax anti-embed check that redirects to abyss.to landing page
        html = html.replace(
          /if\s*\(\s*top\.location\s*==\s*self\.location[^)]*\)\s*\{[^}]*window\.location\s*=\s*["']https?:\/\/abyss\.to["'];?\s*\}/gi,
          '/* neutralized abyss redirect */'
        )
        html = html.replace(/window\.location\s*=\s*["']https?:\/\/abyss\.to["'];?/gi, '/* neutralized abyss redirect */')
        html = html.replace(/top\.location\s*==\s*self\.location/g, 'false')

        // 4. Inject shield and base into <head>
        if (html.includes('<head>')) {
          html = html.replace('<head>', `<head>\n${baseTag}\n${shieldScript}`)
        } else if (html.includes('<head ')) {
          html = html.replace(/<head([^>]*)>/, `<head$1>\n${baseTag}\n${shieldScript}`)
        } else {
          html = `${baseTag}\n${shieldScript}\n${html}`
        }

        res.writeHead(200, {
          'Content-Type': 'text/html; charset=utf-8',
          'Cache-Control': 'no-cache, no-store, must-revalidate',
        })
        res.end(html)
        return true
      } catch (err) {
        debugError('Proxy embed failed:', err)
        sendError(res, 502, 'Could not proxy stream embed')
        return true
      }
    }

    // --- Fallback proxy for Abyss/Hydrax video chunk info ---
    if (pathname.startsWith('/info/') && req.method === 'GET') {
      const slug = pathname.slice('/info/'.length)
      if (slug && /^[a-zA-Z0-9_-]{7,17}$/.test(slug)) {
        try {
          const avs = getProviderBaseUrl('animevietsub') || 'https://animevietsub.news/'
          const referer = avs.endsWith('/') ? avs : `${avs}/`
          const infoUrl = `https://abyssplayer.com/info/${slug}`
          const infoRes = await fetch(infoUrl, {
            headers: {
              'User-Agent':
                'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0.0.0 Safari/537.36',
              Referer: referer,
              Origin: new URL(referer).origin,
              ...(req.headers['x-client-screen'] ? { 'x-client-screen': String(req.headers['x-client-screen']) } : {}),
            },
          })
          const body = await infoRes.text()
          res.writeHead(infoRes.status, {
            'Content-Type': infoRes.headers.get('content-type') || 'application/json',
            'Access-Control-Allow-Origin': '*',
          })
          res.end(body)
          return true
        } catch (err) {
          debugError('Proxy /info failed:', err)
          sendError(res, 502, 'Could not proxy /info')
          return true
        }
      }
    }

    // --- Discord Presence (reported by the web/desktop client) ---
    if (pathname === '/api/presence') {
      if (req.method === 'POST') {
        const body = await parseJsonBody<any>(req)
        try {
          if (body.mode === 'watching' && body.animeTitle) {
            setWatchingPresence(
              String(body.animeTitle),
              String(body.episodeTitle || 'Đang xem'),
              String(body.provider || providerId)
            ).catch(() => {})
          } else if (body.mode === 'clear') {
            clearDiscordPresence()
          } else {
            setBrowsingPresence(
              body.details ? String(body.details) : undefined,
              body.provider ? String(body.provider) : undefined,
              body.feature ? String(body.feature) : undefined,
              body.animeTitle ? String(body.animeTitle) : undefined
            ).catch(() => {})
          }
          sendJson(res, 200, { ok: true })
        } catch {
          // Presence is cosmetic — acknowledge even if Discord is down.
          sendJson(res, 200, { ok: false })
        }
        return true
      }
      sendError(res, 405, 'Method not allowed')
      return true
    }

    // --- Auth Endpoints ---
    if (pathname === '/api/auth/status') {
      const status = getAuthStatus('animevietsub')
      const session = loadAuthSession('animevietsub')
      sendJson(res, 200, {
        status: {
          ...status,
          userDisplayName: session?.userDisplayName || status.userDisplayName,
          username: session?.username || status.username,
          userAvatarUrl: session?.userAvatarUrl || status.userAvatarUrl,
        },
      })
      return true
    }

    if (pathname === '/api/auth/login') {
      try {
        const status = await loginAnimeVietsubInteractive()
        const session = loadAuthSession('animevietsub')
        sendJson(res, 200, {
          success: true,
          status: {
            ...status,
            userDisplayName: session?.userDisplayName || status.userDisplayName,
            username: session?.username || status.username,
            userAvatarUrl: session?.userAvatarUrl || status.userAvatarUrl,
          },
        })
      } catch (err: any) {
        sendError(res, 500, err?.message || 'Đăng nhập không thành công')
      }
      return true
    }

    if (pathname === '/api/auth/cookies') {
      const body = await parseJsonBody<any>(req)
      let cookies: StoredCookie[] = []
      if (Array.isArray(body.cookies)) {
        cookies = body.cookies
      } else if (typeof body.cookieString === 'string') {
        const AVS_BASE = getProviderBaseUrl('animevietsub')
        const cookieDomain = '.' + new URL(AVS_BASE).hostname.replace(/^www\./, '')
        cookies = body.cookieString
          .split(';')
          .map((part: string) => part.trim())
          .filter((part: string) => part.includes('='))
          .map((part: string) => {
            const idx = part.indexOf('=')
            const name = part.slice(0, idx).trim()
            const value = part.slice(idx + 1).trim()
            return {
              name,
              value,
              domain: cookieDomain,
              path: '/',
              secure: true,
              httpOnly: false,
            }
          })
      }

      if (cookies.length === 0) {
        sendError(res, 400, 'Không tìm thấy cookie hợp lệ')
        return true
      }

      // Automatically scrape real user profile from /account/info/?tab=hoso
      let userDisplayName = body.userDisplayName
      let username: string | undefined
      let userAvatarUrl: string | undefined

      try {
        const AVS_BASE = getProviderBaseUrl('animevietsub')
        const cookieHeader = cookies.map((c) => `${c.name}=${c.value}`).join('; ')
        const profileRes = await fetch(`${AVS_BASE}/account/info/?tab=hoso`, {
          headers: {
            Cookie: cookieHeader,
            'User-Agent':
              'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/133.0.0.0 Safari/537.36',
          },
        })
        if (profileRes.ok) {
          const profileHtml = await profileRes.text()
          const profile = parseUserProfile(profileHtml, AVS_BASE)
          if (profile.userDisplayName) userDisplayName = profile.userDisplayName
          if (profile.username) username = profile.username
          if (profile.userAvatarUrl) userAvatarUrl = profile.userAvatarUrl
        }
      } catch (err) {
        debugWarn('Could not scrape user profile:', err)
      }

      if (!userDisplayName) {
        userDisplayName = username ? username.replace(/^@/, '') : 'AnimeVietsub User'
      }

      const session: AuthSession = {
        provider: 'animevietsub',
        cookies,
        capturedAt: new Date().toISOString(),
        source: 'manual',
        authConfirmed: true,
        userDisplayName,
        username,
        userAvatarUrl,
      }
      saveAuthSession('animevietsub', session)
      const status = getAuthStatus('animevietsub')
      sendJson(res, 200, {
        success: true,
        status: {
          ...status,
          userDisplayName: session.userDisplayName,
          username: session.username,
          userAvatarUrl: session.userAvatarUrl,
        },
      })
      return true
    }

    if (pathname === '/api/auth/logout') {
      logoutProvider('animevietsub')
      clearAuthSession('animevietsub')
      sendJson(res, 200, { success: true, loggedIn: false })
      return true
    }

    // --- User Tủ Phim (Favorites) ---
    if (pathname === '/api/user/favorites') {
      const session = loadAuthSession('animevietsub')
      if (!session) {
        sendJson(res, 200, {
          success: false,
          authenticated: false,
          items: [],
          error: 'Chưa đăng nhập tài khoản AnimeVietsub',
        })
        return true
      }
      const pageParam = parseInt(urlObj.searchParams.get('page') || '1', 10)
      const sortParam = urlObj.searchParams.get('sort') || 'default'
      try {
        const favResult = await fetchAnimeVietsubList('favorites', pageParam, sortParam)
        sendJson(res, 200, favResult)
      } catch (err: any) {
        debugError('Lỗi khi tải tủ phim AnimeVietsub:', err)
        sendError(res, 500, err?.message || 'Lỗi khi tải tủ phim')
      }
      return true
    }

    // --- User Lịch Sử (History) ---
    if (pathname === '/api/history') {
      if (req.method === 'GET') {
        const session = loadAuthSession('animevietsub')
        const pageParam = parseInt(urlObj.searchParams.get('page') || '1', 10)
        // If logged into AnimeVietsub, scrape directly from /lich-su/ as requested
        if (session) {
          try {
            const avsHist = await fetchAnimeVietsubList('history', pageParam)
            if (avsHist.success) {
              sendJson(res, 200, {
                isAvs: true,
                history: avsHist.items,
                headerTitle: avsHist.headerTitle,
                totalCount: avsHist.totalCount,
                totalPages: avsHist.totalPages,
                currentPage: avsHist.currentPage,
              })
              return true
            }
          } catch (err: any) {
            debugError('Lỗi tải lịch sử AVS, dùng fallback local:', err)
          }
        }

        // Fallback local history when not logged in
        const history = loadHistory()
        sendJson(res, 200, {
          isAvs: false,
          history,
          totalCount: history.length,
        })
        return true
      }
      if (req.method === 'POST') {
        const body = await parseJsonBody<any>(req)
        if (body.animeId && body.animeTitle) {
          saveHistoryEntry({
            provider: body.provider || providerId,
            animeId: body.animeId,
            animeTitle: body.animeTitle,
            episodeId: body.episodeId || '1',
            episodeTitle: body.episodeTitle || 'Tập 1',
          })
          sendJson(res, 200, { ok: true })
          return true
        }
        sendError(res, 400, 'Invalid history payload')
        return true
      }
    }

    if (pathname === '/api/settings') {
      if (req.method === 'GET') {
        const settings = loadSettings()
        sendJson(res, 200, { settings })
        return true
      }
      if (req.method === 'POST') {
        const body = await parseJsonBody<any>(req)
        saveSettings(body)
        sendJson(res, 200, { ok: true, settings: loadSettings() })
        return true
      }
    }

    // ── Watch Party REST endpoints ──────────────────────────────────────────

    if (pathname === '/api/system/context') {
      const isDesktop = Boolean(
        (globalThis as any).__NEKO_DESKTOP__ ||
        process.env['NEKO_DESKTOP'] === '1' ||
        Boolean(process.versions?.['electron'])
      )
      const { status: cloudflaredStatus } = tunnelService.checkCloudflared()
      const tailscale = tailscaleService.getTailscaleInfo()
      sendJson(res, 200, {
        isDesktop: true, // Backend chạy trên máy host luôn hỗ trợ cloudflared tunnel
        isElectron: isDesktop,
        platform: process.platform,
        cloudflaredStatus,
        tailscale,
      })
      return true
    }

    if (pathname === '/api/party/create' && req.method === 'POST') {
      const body = await parseJsonBody<{ nickname?: string; animeId?: string; episodeId?: string }>(req)
      const peerId = `host-${Date.now()}`
      const room = roomManager.createRoom(peerId, body.nickname ?? 'Host')
      if (body.animeId) room.playback.animeId = body.animeId
      if (body.episodeId) room.playback.episodeId = body.episodeId
      const localIps = getLocalNetworkIps()
      const port = (server as any).__partyPort ?? 3000
      const lanLinks = localIps.map((ip) => `http://${ip}:${port}/?party=${room.id}`)
      const localLink = `http://localhost:${port}/?party=${room.id}`
      const tunnelUrl = tunnelService.getTunnelUrl()
      if (tunnelUrl) {
        roomManager.setRoomTunnelUrl(room.id, tunnelUrl)
      }
      const tailscaleInfo = tailscaleService.getTailscaleInfo()
      let tailscaleLink: string | null = null
      if (tailscaleInfo.active && tailscaleInfo.ip) {
        tailscaleLink = `http://${tailscaleInfo.ip}:${port}/?party=${room.id}`
      }
      sendJson(res, 200, {
        roomId: room.id,
        hostPeerId: peerId,
        localLink,
        lanLinks,
        tailscaleLink,
        tunnelLink: tunnelUrl ? `${tunnelUrl}/?party=${room.id}` : null,
        tunnelRunning: tunnelService.isTunnelRunning(),
      })
      return true
    }

    if (pathname.startsWith('/api/party/info/') && req.method === 'GET') {
      const roomId = pathname.slice('/api/party/info/'.length)
      const info = roomManager.getRoomPublicInfo(roomId)
      if (!info) { sendError(res, 404, 'Phòng không tồn tại.'); return true }
      sendJson(res, 200, info)
      return true
    }

    if (pathname === '/api/party/tunnel/start' && req.method === 'POST') {
      const port = (server as any).__partyPort ?? 3000
      try {
        const url = await tunnelService.startTunnel(port)
        roomManager.setAllRoomsTunnelUrl(url)
        sendJson(res, 200, { ok: true, tunnelUrl: url })
      } catch (err: any) {
        sendError(res, 500, err?.message ?? 'Không thể khởi động tunnel')
      }
      return true
    }

    if (pathname === '/api/party/tunnel/stop' && req.method === 'POST') {
      tunnelService.stopTunnel()
      roomManager.setAllRoomsTunnelUrl(null)
      sendJson(res, 200, { ok: true })
      return true
    }

    if (pathname === '/api/party/tunnel/install' && req.method === 'POST') {
      // SSE progress stream for cloudflared download
      res.writeHead(200, {
        'Content-Type': 'text/event-stream',
        'Cache-Control': 'no-cache',
        Connection: 'keep-alive',
        'Access-Control-Allow-Origin': '*',
      })
      const sendSse = (data: object) => res.write(`data: ${JSON.stringify(data)}\n\n`)
      try {
        await tunnelService.downloadCloudflared((pct) => {
          sendSse({ type: 'progress', percent: pct })
        })
        sendSse({ type: 'done' })
      } catch (err: any) {
        sendSse({ type: 'error', message: err?.message ?? 'Lỗi khi tải cloudflared' })
      } finally {
        res.end()
      }
      return true
    }

    sendError(res, 404, 'Endpoint not found')
    return true
  } catch (err: any) {
    debugError(`API Error on ${pathname}:`, err)
    sendError(res, 500, err?.message || 'Internal Server Error')
    return true
  }
}

// Declare server at module scope so party endpoints can read port
let server: http.Server

export interface WebServerInstance {
  port: number
  url: string
  close: () => Promise<void>
}

export function startWebServer(desiredPort = 3000, host = '0.0.0.0'): Promise<WebServerInstance> {
  ensureWebBuilt()
  return new Promise((resolve, reject) => {
    server = http.createServer(async (req, res) => {
      try {
        const hostHeader = req.headers.host || `localhost:${desiredPort}`
        const urlObj = new URL(req.url || '/', `http://${hostHeader}`)

        const handled = await handleApiRoute(req, res, urlObj)
        if (handled) return

        const distDir = resolveWebDistDir()
        if (distDir) {
          serveStatic(urlObj.pathname, distDir, res)
        } else {
          res.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8' })
          res.end(`<!DOCTYPE html>
<html>
<head>
  <meta charset="utf-8">
  <title>NekoStream Web Server</title>
  <style>
    body { background: #0f0b13; color: #fff1ea; font-family: sans-serif; display: flex; flex-direction: column; align-items: center; justify-content: center; height: 100vh; margin: 0; }
    h1 { color: #ff5c93; margin-bottom: 8px; }
    p { color: #c9b8bf; }
    code { background: #1a1420; padding: 4px 8px; border-radius: 8px; color: #7be3b8; }
  </style>
</head>
<body>
  <h1>NekoStream Web Server Online</h1>
  <p>Backend API đang chạy bình thường tại cổng <code>${desiredPort}</code>.</p>
  <p>Giao diện Web chưa được build. Vui lòng chạy <code>npm run web:build</code> để kích hoạt frontend.</p>
</body>
</html>`)
        }
      } catch (err) {
        debugError('Web server unhandled error:', err)
        sendError(res, 500, 'Server internal failure')
      }
    })

    // ── WebSocket party signaling ────────────────────────────────────────────
    const wss = new WebSocketServer({ noServer: true })
    server.on('upgrade', (request, socket, head) => {
      const { pathname } = new URL(request.url ?? '/', `http://${request.headers.host}`)
      if (pathname === '/ws/party') {
        wss.handleUpgrade(request, socket, head, (ws) => {
          wss.emit('connection', ws, request)
        })
      } else {
        socket.destroy()
      }
    })

    wss.on('connection', (ws: WebSocket) => {
      let peerId = ''
      let roomId = ''

      ws.on('message', (raw) => {
        let msg: SignalingMessage
        try {
          msg = JSON.parse(raw.toString()) as SignalingMessage
        } catch {
          return
        }

        if (msg.type === 'party_join') {
          peerId = msg.peerId
          roomId = msg.roomId
          roomManager.registerPeerSocket(peerId, ws)
          const result = roomManager.joinRoom(roomId, peerId, msg.nickname)
          if (result.ok) {
            const sendMsg = (m: SignalingMessage) => {
              if (ws.readyState === ws.OPEN) ws.send(JSON.stringify(m))
            }
            sendMsg({ type: 'party_joined', member: result.member, room: result.room })
          } else {
            if (ws.readyState === ws.OPEN)
              ws.send(JSON.stringify({ type: 'party_join_error', reason: result.reason }))
          }
          return
        }

        if (!peerId || !roomId) return // must join first

        switch (msg.type) {
          case 'party_leave':
            roomManager.leaveRoom(roomId, peerId)
            ws.close()
            break
          case 'party_kick':
            roomManager.kickMember(roomId, peerId, msg.targetPeerId)
            break
          case 'sync_play':
            roomManager.updatePlayback(roomId, peerId, 'play', {
              time: msg.time,
              playing: true,
              updatedAt: msg.timestamp,
            })
            break
          case 'sync_pause':
            roomManager.updatePlayback(roomId, peerId, 'pause', {
              time: msg.time,
              playing: false,
              updatedAt: msg.timestamp,
            })
            break
          case 'sync_seek':
            roomManager.updatePlayback(roomId, peerId, 'seek', {
              time: msg.time,
              updatedAt: msg.timestamp,
            })
            break
          case 'party_navigate': {
            const room = roomManager.getRoom(roomId)
            if (room && (peerId === room.hostPeerId || room.settings.allowPeerControl)) {
              room.playback.animeId = msg.anime.id
              if (msg.episode?.id) room.playback.episodeId = msg.episode.id
              room.playback.time = 0
              room.playback.playing = true
              room.playback.updatedAt = Date.now()
              if (msg.payload) {
                room.playback.mediaContext = {
                  ...msg.payload,
                  episode: msg.episode,
                }
              }
              roomManager.broadcastToRoom(
                room,
                {
                  type: 'party_navigate_broadcast',
                  anime: msg.anime,
                  episode: msg.episode,
                  serverName: msg.serverName,
                  payload: msg.payload,
                },
                peerId
              )
            }
            break
          }
          case 'party_home_sync': {
            const room = roomManager.getRoom(roomId)
            if (room && (peerId === room.hostPeerId || room.settings.allowPeerControl)) {
              room.homeFeed = msg.feed
              roomManager.broadcastToRoom(
                room,
                {
                  type: 'party_home_broadcast',
                  feed: msg.feed,
                },
                peerId
              )
            }
            break
          }
          case 'sync_episode':
            roomManager.updatePlayback(roomId, peerId, 'episode', {
              animeId: msg.animeId,
              episodeId: msg.episodeId,
              time: msg.time,
            })
            break
          case 'chat_message': {
            const room = roomManager.getRoom(roomId)
            const member = room?.members.get(peerId)
            roomManager.broadcastToRoom(room!, {
              type: 'chat_broadcast',
              peerId,
              nickname: member?.nickname ?? peerId,
              text: msg.text,
              videoTime: msg.videoTime,
              ts: Date.now(),
            })
            break
          }
          case 'danmaku_message': {
            const room = roomManager.getRoom(roomId)
            const member = room?.members.get(peerId)
            roomManager.broadcastToRoom(room!, {
              type: 'danmaku_broadcast',
              text: msg.text,
              color: msg.color ?? '#ffffff',
              nickname: member?.nickname ?? peerId,
              peerId,
            })
            break
          }
          case 'reaction': {
            const room = roomManager.getRoom(roomId)
            const member = room?.members.get(peerId)
            roomManager.broadcastToRoom(room!, {
              type: 'reaction_broadcast',
              emoji: msg.emoji,
              nickname: member?.nickname ?? peerId,
              peerId,
            })
            break
          }
          case 'voice_sdp_offer':
            roomManager.relayVoiceSignal(roomId, peerId, msg.targetPeerId, 'offer', msg.sdp)
            break
          case 'voice_sdp_answer':
            roomManager.relayVoiceSignal(roomId, peerId, msg.targetPeerId, 'answer', msg.sdp)
            break
          case 'voice_ice_candidate':
            roomManager.relayVoiceSignal(roomId, peerId, msg.targetPeerId, 'ice', msg.candidate)
            break
          case 'voice_speaking_start':
            roomManager.setSpeaking(roomId, peerId, true)
            break
          case 'voice_speaking_stop':
            roomManager.setSpeaking(roomId, peerId, false)
            break
          case 'room_settings_update':
            roomManager.updateRoomSettings(roomId, peerId, {
              allowPeerControl: msg.allowPeerControl,
              locked: msg.locked,
              turnServer: msg.turnServer,
            })
            break
          default:
            break
        }
      })

      ws.on('close', () => {
        if (peerId && roomId) {
          roomManager.leaveRoom(roomId, peerId)
          roomManager.unregisterPeerSocket(peerId)
        }
      })
    })

    server.on('error', (err: any) => {
      if (err.code === 'EADDRINUSE') {
        debugLog(`Port ${desiredPort} in use, trying ${desiredPort + 1}...`)
        resolve(startWebServer(desiredPort + 1, host))
      } else {
        reject(err)
      }
    })

    server.listen(desiredPort, host, () => {
      const address = server.address()
      const actualPort = typeof address === 'object' && address ? address.port : desiredPort
      const hostName = host === '0.0.0.0' ? '127.0.0.1' : host
      const url = `http://${hostName}:${actualPort}`
      ;(server as any).__partyPort = actualPort
      debugLog(`NekoStream Web server listening at ${url}`)
      resolve({
        port: actualPort,
        url,
        close: () =>
          new Promise<void>((resClose) => {
            server.close(() => resClose())
          }),
      })
    })
  })
}

/**
 * Returns list of IPv4 addresses on local network interfaces (e.g. 192.168.x.x, 10.x.x.x).
 */
export function getLocalNetworkIps(): string[] {
  try {
    const interfaces = os.networkInterfaces()
    const addresses: string[] = []
    for (const name of Object.keys(interfaces)) {
      const netList = interfaces[name]
      if (!netList) continue
      for (const net of netList) {
        const isIPv4 = net.family === 'IPv4' || (net.family as unknown) === 4
        if (isIPv4 && !net.internal && net.address) {
          addresses.push(net.address)
        }
      }
    }
    return [...new Set(addresses)]
  } catch {
    return []
  }
}

/**
 * Clears the terminal screen buffer and resets cursor position.
 */
export function clearTerminal(): void {
  if (process.stdout.isTTY) {
    process.stdout.write('\x1B[2J\x1B[3J\x1B[H')
  } else {
    try {
      console.clear()
    } catch {
      // ignore
    }
  }
}

export interface WebServerBannerOptions {
  mode: 'web' | 'desktop'
  port: number
  isMenu?: boolean
}

/**
 * Clears the terminal once and displays the server's local & LAN network URLs.
 */
export function printWebServerBanner(options: WebServerBannerOptions): void {
  clearTerminal()

  const { mode, port, isMenu } = options
  const isDesktop = mode === 'desktop'
  const modeLabel = isDesktop ? 'Desktop App & Local Server' : 'Web Server'
  const networkIps = getLocalNetworkIps()

  const dot = chalk.hex(palette.green)('●')
  const brand = chalk.hex(palette.accent).bold('NekoStream')
  const tag = chalk.hex(palette.subtle)('·')
  const subtitle = chalk.hex(palette.soft)(modeLabel)
  const version = chalk.hex(palette.subtle)(`v${getVersion()}`)

  console.log(`\n  ${dot}  ${brand}  ${tag}  ${subtitle}  ${tag}  ${version}\n`)

  const localUrl = `http://localhost:${port}`
  console.log(
    `  ${chalk.hex(palette.muted)('➜')}  ${chalk.hex(palette.soft).bold('Local:  ')}  ${chalk.hex(palette.primary).bold.underline(localUrl)}`
  )

  if (networkIps.length > 0) {
    for (const ip of networkIps) {
      const netUrl = `http://${ip}:${port}`
      console.log(
        `  ${chalk.hex(palette.muted)('➜')}  ${chalk.hex(palette.soft).bold('Network:')}  ${chalk.hex(palette.cyan).bold.underline(netUrl)}`
      )
    }
  } else {
    console.log(
      `  ${chalk.hex(palette.muted)('➜')}  ${chalk.hex(palette.subtle)('Network:  (không tìm thấy IPv4 cục bộ)')}`
    )
  }

  const tailscaleInfo = tailscaleService.getTailscaleInfo()
  if (tailscaleInfo.active && tailscaleInfo.ip) {
    const tsUrl = `http://${tailscaleInfo.ip}:${port}`
    console.log(
      `  ${chalk.hex(palette.muted)('➜')}  ${chalk.hex(palette.soft).bold('Tailscale:')} ${chalk.hex(palette.accent).bold.underline(tsUrl)}`
    )
    if (tailscaleInfo.magicDns) {
      const dnsUrl = `http://${tailscaleInfo.magicDns}:${port}`
      console.log(
        `  ${chalk.hex(palette.muted)('➜')}  ${chalk.hex(palette.soft).bold('MagicDNS: ')} ${chalk.hex(palette.cyan).bold.underline(dnsUrl)}`
      )
    }
  }

  const hint = isMenu
    ? 'trình duyệt đã được mở. nhấn enter để quay lại menu chính...'
    : isDesktop
      ? 'nhấn ctrl+c hoặc đóng cửa sổ ứng dụng desktop để dừng.'
      : 'nhấn ctrl+c để dừng server.'
  console.log(`\n  ${chalk.hex(palette.subtle)(hint)}\n`)
}

