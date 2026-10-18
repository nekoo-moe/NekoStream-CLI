// AnimeVietsub.id Scraper
// Uses Playwright for JavaScript rendering and video extraction

import * as cheerio from 'cheerio'
import { 
  BaseScraper, 
  AnimeSearchResult, 
  Episode, 
  VideoServer, 
  StreamInfo,
  DailySchedule
} from '../base'
import {
  BrowserProfile,
  buildProfileHeaders,
  isBlockedStatus,
  isBlockedError,
  isCloudflareChallengePage,
  isOriginServerDownPage,
  SiteDownError,
} from '../fingerprint'

import { externalApi } from '../external-api'
import { enrichWithAniList } from '../anilist'
import { getProviderCookieHeader } from '../auth-service'
import { loadAuthSession } from '../../storage'
import {
  getAlternateBaseUrls,
  getResolvedBaseUrl,
  rememberVerifiedDomain,
} from '../domain-resolver'
import { PROVIDER_DOMAIN_SPECS, matchesLabel, verifyProviderHtml } from '../domain-registry'
import { debugLog, debugWarn } from '../../logger'
import { cleanSearchQuery, rankSearchResults } from '../search-utils'
import { decodeHtml, isTimeoutLikeError } from '../html-utils'
import { sharedHostThrottle, sharedBlockedHosts, jitteredWait } from '../http-client'

type HtmlFetchOptions = {
  timeoutMs?: number
  retries?: number
  useBrowserFallback?: boolean
  allowDomainFallback?: boolean
  browserTimeoutMs?: number
}

import {
  selectCardElements,
  extractCardData,
  parseHomeCards,
  parseImdbScore
} from './animevietsub/parsers/cards'
import {
  parseDetailFromHtml,
  type AnimeDetailExtended
} from './animevietsub/parsers/detail'
import { parseEpisodes } from './animevietsub/parsers/episodes'
import { parseSchedule } from './animevietsub/parsers/schedule'
import {
  formatServerName,
  parseServersFromBackupHtml,
  parseServersFromWatchHtml
} from './animevietsub/streams/server-parser'
import {
  extractAnimeVietsubStream,
  toMediaProxyUrl
} from './animevietsub/streams/extractors'

export type { AnimeDetailExtended }

export class AnimeVietsubProvider extends BaseScraper {
  name = 'AnimeVietsub'
  baseUrl = getResolvedBaseUrl('animevietsub')

  // Stable Chrome 124 profile to align with the player's webview user agent
  private stableProfile = {
    ua: 'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0.0.0 Safari/537.36',
    secChUa: '"Chromium";v="124", "Google Chrome";v="124", "Not-A.Brand";v="99"',
    secChUaMobile: '?0',
    secChUaPlatform: '"Windows"',
    acceptLanguage: 'vi-VN,vi;q=0.9,en-US;q=0.8,en;q=0.7',
  }

  private formatServerName(nameOrSource?: string, url?: string): string {
    return formatServerName(nameOrSource, url)
  }

  /**
   * Record a domain that a real request just proved works.
   *
   * The old version wrote straight into `settings.providerDomains`, which is
   * also where the user's manual override lives — so a redirect could silently
   * replace a domain the user had chosen deliberately, permanently and with no
   * TTL to recover from. The resolver keeps probe results in a separate cache
   * and refuses to touch a manual override.
   */
  private rememberWorkingDomain(finalUrl: string, sourceUrl?: string): void {
    let origin: string
    let hostname: string
    try {
      const parsed = new URL(finalUrl)
      origin = parsed.origin
      hostname = parsed.hostname
    } catch {
      return
    }
    // Registrable-label match, not `hostname.includes('animevietsub')`: this
    // decides which origin gets our session cookies and is written to disk.
    if (!matchesLabel(hostname, PROVIDER_DOMAIN_SPECS.animevietsub.label)) return
    if (origin === this.baseUrl) return

    const previous = this.baseUrl
    this.baseUrl = origin
    rememberVerifiedDomain('animevietsub', origin)
    debugLog(`[AnimeVietsub] Domain updated: ${sourceUrl || previous} -> ${origin}`)
  }

  /** Same path on every other candidate domain, current one excluded. */
  private getAlternateUrls(originalUrl: string): string[] {
    let parsed: URL
    try {
      parsed = new URL(originalUrl)
    } catch {
      return []
    }
    const suffix = `${parsed.pathname}${parsed.search}`
    return getAlternateBaseUrls('animevietsub')
      .filter((baseUrl) => baseUrl !== parsed.origin)
      .map((baseUrl) => `${baseUrl}${suffix}`)
  }

  /**
   * Retry a failed request against the provider's other domains.
   *
   * The returned HTML is verified before the domain is adopted. Previously any
   * response that did not throw counted as success, so a parking page, a
   * squatter or an ISP block page answering HTTP 200 was enough to have its
   * domain written to settings as "working" — and then every later request went
   * there. Verification is what makes adoption safe.
   */
  private async fetchHtmlFromAlternateDomains(
    originalUrl: string,
    options: HtmlFetchOptions
  ): Promise<string | null> {
    let hostname: string
    try {
      hostname = new URL(originalUrl).hostname
    } catch {
      return null
    }
    if (!matchesLabel(hostname, PROVIDER_DOMAIN_SPECS.animevietsub.label)) return null

    for (const alternateUrl of this.getAlternateUrls(originalUrl)) {
      try {
        debugWarn(`[AnimeVietsub] Trying alternate domain: ${alternateUrl}`)
        const html = await this.fetchHtml(alternateUrl, {
          ...options,
          retries: 0,
          allowDomainFallback: false
        })

        const verified = verifyProviderHtml(html, PROVIDER_DOMAIN_SPECS.animevietsub)
        if (!verified.ok) {
          debugWarn(`[AnimeVietsub] Alternate domain rejected: ${alternateUrl} — ${verified.reason}`)
          continue
        }

        this.rememberWorkingDomain(alternateUrl, originalUrl)
        return html
      } catch (error) {
        debugWarn(`[AnimeVietsub] Alternate domain failed: ${alternateUrl}`, error)
      }
    }

    return null
  }

  // User endpoints omitted in standalone CLI
  private toMediaProxyUrl(sourceUrl: string, referer: string): string {
    return toMediaProxyUrl(sourceUrl, referer)
  }

  // --- Shared infrastructure: host throttle & known blocked hosts ---
  private static readonly throttle = sharedHostThrottle
  private static readonly blockedHostCache = sharedBlockedHosts

  private jitteredWait(attempt: number): Promise<void> {
    return jitteredWait(attempt)
  }

  private buildRequestHeaders(
    extraHeaders: Record<string, string> = {},
    profile?: BrowserProfile
  ): Record<string, string> {
    const p = profile ?? this.stableProfile
    const cookieHeader = getProviderCookieHeader('animevietsub')
    const headers: Record<string, string> = {
      ...buildProfileHeaders(p, `${this.baseUrl}/`),
      ...extraHeaders,
    }
    if (cookieHeader) headers['Cookie'] = cookieHeader
    return headers
  }

  private isTimeoutLikeError(error: unknown): boolean {
    return isTimeoutLikeError(error)
  }



  /**
   * Fetch HTML using native fetch with block-aware retry + Playwright fallback.
   * Botasaurus patterns applied:
   *   - pickRandomProfile() per attempt (coherent UA + sec-ch-ua + Accept-Language)
   *   - isBlockedStatus: catches 403, 429, 520-530 (Cloudflare range)
   *   - isCloudflareChallengePage: detects CF challenge disguised as 200
   *   - HostThrottle: per-host request spacing (800ms min gap)
   *   - jitteredWait: exponential backoff with jitter on retry
   *   - Playwright escalation: browser fallback after retries exhausted
   */
  private async fetchHtml(
    url: string,
    options: HtmlFetchOptions = {}
  ): Promise<string> {
    const timeoutMs = options.timeoutMs ?? 20000
    const retries = options.retries ?? 2
    const useBrowserFallback = options.useBrowserFallback ?? true
    const allowDomainFallback = options.allowDomainFallback ?? true

    // --- Playwright-first for known-blocked hosts ---
    // Skip the fetch loop entirely and go straight to Playwright for hosts
    // that consistently return 520/403 on raw fetch() calls.
    let hostname = ''
    try { hostname = new URL(url).hostname } catch { /* ignore */ }
    if (hostname && AnimeVietsubProvider.blockedHostCache.has(hostname)) {
      if (!useBrowserFallback) throw new Error(`Lỗi kết nối: host bị chặn (${hostname})`)
      return await this.fetchHtmlWithPlaywright(url, options.browserTimeoutMs)
    }

    let lastError: unknown
    let consecutiveBlocks = 0

    for (let attempt = 0; attempt <= retries; attempt++) {
      // Use consistent stableProfile
      const profile = this.stableProfile
      try {
        // Botasaurus: HostThrottle — enforce request spacing per hostname
        await AnimeVietsubProvider.throttle.wait(url)

        const response = await fetch(url, {
          headers: this.buildRequestHeaders({}, profile),
          signal: AbortSignal.timeout(timeoutMs),
        })

        // Botasaurus: isBlockedStatus covers 403, 429, 520-530
        if (isBlockedStatus(response.status)) {
          consecutiveBlocks++
          const err = new Error(`HTTP ${response.status}: ${response.statusText || 'Blocked'}`)
          lastError = err
          if (attempt < retries) {
            debugWarn(`[Scraper] HTTP ${response.status} on attempt ${attempt + 1}/${retries + 1} for ${url} — retrying with new profile...`)
            await this.jitteredWait(attempt)
            continue
          }
          // Auto-cache host as blocked after exhausting retries
          if (hostname) {
            AnimeVietsubProvider.blockedHostCache.add(hostname)
            debugWarn(`[Scraper] Added "${hostname}" to blocked-host cache`)
          }
          if (useBrowserFallback) {
            debugWarn(`[Scraper] Blocked (${response.status}) after ${consecutiveBlocks} attempt(s), escalating to Playwright for ${url}`)
            return await this.fetchHtmlWithPlaywright(url, options.browserTimeoutMs)
          }
          throw new Error(`Lỗi kết nối: HTTP ${response.status}`)
        }

        if (!response.ok) {
          throw new Error(`HTTP ${response.status}: ${response.statusText}`)
        }

        this.rememberWorkingDomain(response.url, url)
        const html = await response.text()

        // Botasaurus: CloudflareDetectionException — detect CF challenge on 200 response
        if (isCloudflareChallengePage(html)) {
          consecutiveBlocks++
          debugWarn(`[Scraper] CF challenge page detected on attempt ${attempt + 1}/${retries + 1} for ${url}`)
          if (attempt < retries) {
            await this.jitteredWait(attempt)
            continue
          }
          if (useBrowserFallback) {
            debugWarn(`[Scraper] CF challenge persists, escalating to Playwright for ${url}`)
            return await this.fetchHtmlWithPlaywright(url, options.browserTimeoutMs)
          }
          throw new Error('Lỗi kết nối: Cloudflare challenge không thể vượt qua')
        }

        return html
      } catch (error) {
        // Re-throw SiteDownError immediately — no retries for a down server
        if (error instanceof SiteDownError) throw error
        lastError = error

        // Botasaurus: isBlockedError covers HTTP 403/429/520-530
        if (isBlockedError(error)) {
          consecutiveBlocks++
          if (attempt < retries) {
            debugWarn(`[Scraper] Block error on attempt ${attempt + 1}/${retries + 1} — retrying...`)
            await this.jitteredWait(attempt)
            continue
          }
          if (useBrowserFallback) {
            debugWarn(`[Scraper] Block error exhausted retries, escalating to Playwright for ${url}`)
            return await this.fetchHtmlWithPlaywright(url, options.browserTimeoutMs)
          }
          throw new Error(`Lỗi kết nối: ${(error as Error).message}`)
        }

        if (attempt < retries && this.isTimeoutLikeError(error)) {
          await this.sleep(500 * (attempt + 1))
          continue
        }

        if (error instanceof Error) {
          if (this.isTimeoutLikeError(error)) {
            if (allowDomainFallback) {
              const fallbackHtml = await this.fetchHtmlFromAlternateDomains(url, options)
              if (fallbackHtml) return fallbackHtml
            }
            throw new Error('Yêu cầu quá lâu không phản hồi. Vui lòng thử lại.')
          }
          if (allowDomainFallback) {
            const fallbackHtml = await this.fetchHtmlFromAlternateDomains(url, options)
            if (fallbackHtml) return fallbackHtml
          }
          throw new Error(`Lỗi kết nối: ${error.message}`)
        }
        throw error
      }
    }

    if (lastError instanceof Error && this.isTimeoutLikeError(lastError)) {
      if (allowDomainFallback) {
        const fallbackHtml = await this.fetchHtmlFromAlternateDomains(url, options)
        if (fallbackHtml) return fallbackHtml
      }
      throw new Error('Yêu cầu quá lâu không phản hồi. Vui lòng thử lại.')
    }
    if (allowDomainFallback) {
      const fallbackHtml = await this.fetchHtmlFromAlternateDomains(url, options)
      if (fallbackHtml) return fallbackHtml
    }
    throw new Error('Lỗi kết nối không xác định')
  }

  /**
   * Playwright-based HTML fetch — injects Cloudflare clearance cookies from
   * Electron's default session so the browser context has a valid cf_clearance token.
   *
   * Strategy:
   *   1. Pull all cookies for animevietsub.bz from Electron's defaultSession
   *   2. Inject them into a fresh Playwright browser context
   *   3. Navigate, wait for /phim/ links to appear (SPA AJAX content renders)
   *   4. Capture and return the fully rendered HTML
   *
   * Without cf_clearance, Playwright is stuck in a Cloudflare Turnstile loop.
   * With it (set by the user's normal Electron browser visit), CF treats the
   * Playwright session as a recognized client.
   */
  private async fetchHtmlWithPlaywright(url: string, timeoutMs = 35000): Promise<string> {
    const { chromium } = await import('playwright')
    const deadline = Date.now() + timeoutMs
    const remainingTime = (ceiling: number) => Math.max(1, Math.min(ceiling, deadline - Date.now()))

    // --- Step 1: Pull CF + session cookies from stored session ---
    let playwrightCookies: Array<{
      name: string; value: string; domain: string; path: string;
      httpOnly: boolean; secure: boolean; sameSite: 'Strict' | 'Lax' | 'None'
    }> = []
    try {
      const session = loadAuthSession('animevietsub')
      const electronCookies = session ? session.cookies : []
      playwrightCookies = electronCookies
        .filter(c => c.value && c.name)
        .map(c => ({
          name: c.name,
          value: c.value,
          domain: c.domain || new URL(url).hostname,
          path: c.path || '/',
          httpOnly: Boolean(c.httpOnly),
          secure: Boolean(c.secure),
          sameSite: (c.sameSite || 'Lax') as 'Strict' | 'Lax' | 'None',
        }))
      if (playwrightCookies.length > 0) {
        const cfCookie = playwrightCookies.find(c => c.name === 'cf_clearance')
        if (!cfCookie) debugWarn('[Scraper] cf_clearance cookie missing — CF challenge may not resolve')
      } else {
        debugWarn('[Scraper] No stored session cookies — CF challenge may not resolve. Visit the site/login first.')
      }
    } catch (err) {
      debugWarn('[Scraper] Could not read stored session cookies:', err)
    }

    // --- Step 2: Launch headless Chromium with cookie injection ---
    const profile = this.stableProfile
    let browser
    try {
      browser = await chromium.launch({
        headless: true,
        args: [
          '--disable-blink-features=AutomationControlled',
          '--no-sandbox',
          '--disable-dev-shm-usage',
          '--disable-web-security',
        ],
      })
    } catch (launchErr) {
      const msg = launchErr instanceof Error ? launchErr.message : String(launchErr)
      if (msg.includes("Executable doesn't exist") || msg.includes('browserType.launch')) {
        console.error('[Scraper] Playwright browser not installed. Run: npx playwright install chromium')
        throw new Error('Trình duyệt nền chưa được cài đặt. Vui lòng chạy: npx playwright install chromium')
      }
      throw launchErr
    }

    const context = await browser.newContext({
      userAgent: profile.ua,
      locale: 'vi-VN',
      timezoneId: 'Asia/Ho_Chi_Minh',
      viewport: { width: 1920, height: 1080 },
      ignoreHTTPSErrors: true,
    })

    // Stealth
    await context.addInitScript(() => {
      Object.defineProperty(navigator, 'webdriver', { get: () => undefined })
      ;(globalThis as any).chrome = { runtime: {} }
      Object.defineProperty(navigator, 'plugins', { get: () => [1, 2, 3, 4, 5] })
      Object.defineProperty(navigator, 'languages', { get: () => ['vi-VN', 'vi', 'en-US', 'en'] })
    })

    // Inject CF cookies
    if (playwrightCookies.length > 0) {
      await context.addCookies(playwrightCookies)
    }

    const page = await context.newPage()
    try {
      await page.goto(url, { waitUntil: 'domcontentloaded', timeout: remainingTime(35000) })

      // Wait for CF challenge to pass (if cookies didn't help, it may still loop)
      let cfWaitMs = 0
      while (cfWaitMs < 20000 && Date.now() < deadline) {
        const title = await page.title().catch(() => '')
        const snippet = await page.content().catch(() => '').then(h => h.slice(0, 2000).toLowerCase())
        if (
          title.includes('Just a moment') ||
          snippet.includes('_cf_chl_opt') ||
          snippet.includes('cf-browser-verification')
        ) {
          const waitMs = remainingTime(1500)
          await page.waitForTimeout(waitMs)
          cfWaitMs += waitMs
          continue
        }
        break
      }

      // Wait for SPA card content to render via AJAX
      try {
        await page.waitForSelector('a[href*="/phim/"]', { timeout: remainingTime(12000) })
      } catch {
        // Scroll to trigger lazy content
        await page.evaluate(() => (globalThis as any).scrollTo(0, (globalThis as any).document.body.scrollHeight / 2))
        if (Date.now() < deadline) await page.waitForTimeout(remainingTime(2000))
      }

      // Extra settle time
      if (Date.now() < deadline) await page.waitForTimeout(remainingTime(1000))
      this.rememberWorkingDomain(page.url(), url)

      const html = await page.content()
      if (!html || html.length < 100) {
        throw new Error('Playwright trả về nội dung trống')
      }

      // Detect origin-server down page (e.g. "Lỗi Server 5xx" custom page).
      if (isOriginServerDownPage(html)) {
        throw new SiteDownError(this.name)
      }

      return html
    } finally {
      await page.close().catch(() => {})
      await context.close().catch(() => {})
      await browser.close().catch(() => {})
      // FIX: Wait for Chromium process to fully terminate in the OS.
      // Chromium restores the Windows console mode when it exits. 
      // If we don't wait, it might overwrite the console mode AFTER prompts has started!
      await new Promise(r => setTimeout(r, 500))
    }
  }

  /**
   * Parse HTML with Cheerio
   */
  private parseHtml(html: string): cheerio.CheerioAPI {
    return cheerio.load(html)
  }

  /**
   * Multi-strategy card element selector.
   *
   * AnimeVietsub uses several different WordPress theme structures across
   * different page versions. We try each selector in priority order and
   * return the first set with content that includes /phim/ links.
   *
   * This guards against the site changing its HTML structure between deploys.
   */
  private selectCardElements($: cheerio.CheerioAPI): cheerio.Cheerio<any> {
    return selectCardElements($)
  }

  private parseImdbScore(text: string): number | undefined {
    return parseImdbScore(text)
  }

  private extractCardData($root: cheerio.Cheerio<any>, $: cheerio.CheerioAPI): AnimeSearchResult | null {
    return extractCardData($root, $, this.baseUrl)
  }

  async getSchedule(): Promise<DailySchedule[]> {
    try {
      const html = await this.fetchHtml(`${this.baseUrl}/lich-chieu-phim.html`, { timeoutMs: 25000, retries: 2 })
      return parseSchedule(html, this.baseUrl)
    } catch (error) {
      console.error(`[Scraper] getSchedule error:`, error)
      return []
    }
  }

  async getHomeCards(section: 'trending' | 'latest' | 'upcoming' = 'trending', page = 1): Promise<AnimeSearchResult[]> {
    let listUrl: string
    if (section === 'upcoming') {
      listUrl = page > 1
        ? `${this.baseUrl}/danh-sach/phim-sap-chieu/trang-${page}.html`
        : `${this.baseUrl}/danh-sach/phim-sap-chieu/`
    } else if (section === 'latest') {
      listUrl = page > 1
        ? `${this.baseUrl}/danh-sach/phim-moi-cap-nhat/trang-${page}.html`
        : `${this.baseUrl}/danh-sach/phim-moi-cap-nhat/`
    } else {
      listUrl = page > 1
        ? `${this.baseUrl}/danh-sach/phim-hot/trang-${page}.html`
        : `${this.baseUrl}/`
    }

    try {
      // useBrowserFallback: true → 403 after retries auto-escalates to Playwright
      const html = await this.fetchHtml(listUrl, { timeoutMs: 25000, retries: 2, useBrowserFallback: true })
      const results = parseHomeCards(html, this.baseUrl)

      if (results.length > 0) return results.slice(0, 48)

      // Only fallback to search when HTML parsed OK but yielded 0 cards (not a 403/down scenario)
      if (page === 1) {
        debugWarn('[Scraper] getHomeCards: HTML loaded but 0 cards parsed, trying search fallback')
        return this.searchInternal('anime', true)
      }
      return []
    } catch (error) {
      // Site is temporarily down — propagate as a typed error so UI can show proper message
      if (error instanceof SiteDownError) {
        debugWarn(`[Scraper] getHomeCards(${section}, page=${page}): ${error.message}`)
        throw error
      }
      console.error(`[Scraper] getHomeCards(${section}, page=${page}) error:`, error)
      if (section === 'latest' && page === 1) {
        // Fallback to trending homepage when latest page is unstable (non-down errors only)
        return this.getHomeCards('trending', 1)
      }
      return []
    }
  }

  private static readonly GENRE_SLUGS: Record<string, string> = {
    'hanh-dong': 'hanh-dong',
    'action': 'hanh-dong',
    'hành động': 'hanh-dong',
    'phieu-luu': 'phieu-luu',
    'adventure': 'phieu-luu',
    'phiêu lưu': 'phieu-luu',
    'hai-huoc': 'hai-huoc',
    'comedy': 'hai-huoc',
    'hài hước': 'hai-huoc',
    'phep-thuat': 'phep-thuat',
    'fantasy': 'phep-thuat',
    'huyền ảo': 'phep-thuat',
    'phép thuật': 'phep-thuat',
    'tinh-cam': 'tinh-cam',
    'romance': 'tinh-cam',
    'tình cảm': 'tinh-cam',
    'truong-hoc': 'truong-hoc',
    'school': 'truong-hoc',
    'học đường': 'truong-hoc',
    'doi-thuong': 'doi-thuong',
    'slice of life': 'doi-thuong',
    'đời thường': 'doi-thuong',
    'isekai': 'isekai',
    'sci-fi': 'sci-fi',
    'kinh-di': 'kinh-di',
    'horror': 'kinh-di',
    'kinh dị': 'kinh-di',
    'mystery': 'mystery',
    'trinh thám': 'mystery',
    'trinh-tham': 'mystery',
    'sieu-nhien': 'sieu-nhien',
    'supernatural': 'sieu-nhien',
    'siêu nhiên': 'sieu-nhien',
    'the-thao': 'the-thao',
    'sports': 'the-thao',
    'thể thao': 'the-thao',
    'mecha': 'mecha',
    'am-nhac': 'am-nhac',
    'music': 'am-nhac',
    'âm nhạc': 'am-nhac',
    'co-trang': 'co-trang',
    'cổ trang': 'co-trang',
    'tro-choi': 'tro-choi',
    'game': 'tro-choi',
    'trò chơi': 'tro-choi',
    'harem': 'harem',
    'psychological': 'psychological',
    'tâm lý': 'psychological',
    'tam-ly': 'psychological',
    'hoi-hop': 'hoi-hop',
    'suspense': 'hoi-hop',
    'hồi hộp': 'hoi-hop',
    'thriller': 'thriller',
    'martial-arts': 'martial-arts',
    'võ thuật': 'martial-arts',
    'vo-thuat': 'martial-arts',
    'lich-su': 'lich-su',
    'historical': 'lich-su',
    'lịch sử': 'lich-su',
    'quan-doi': 'quan-doi',
    'military': 'quan-doi',
    'quân đội': 'quan-doi',
    'shounen': 'shounen',
    'seinen': 'seinen',
    'shoujo': 'shoujo',
    'vampire': 'vampire',
    'ma cà rồng': 'vampire',
    'parody': 'parody',
    'tokusatsu': 'tokusatsu',
    'drama': 'drama',
    'ecchi': 'ecchi',
    'demons': 'demons',
    'magic': 'ma-thuat',
    'police': 'police',
    'space': 'space',
    'super-power': 'super-power',
  }

  async getAnimeByGenre(genre: string, page = 1): Promise<AnimeSearchResult[]> {
    const rawKey = genre.trim().toLowerCase()
    const slug = AnimeVietsubProvider.GENRE_SLUGS[rawKey] || rawKey.replace(/\s+/g, '-')
    const listUrl = page > 1
      ? `${this.baseUrl}/the-loai/${slug}/trang-${page}.html`
      : `${this.baseUrl}/the-loai/${slug}/`

    try {
      const html = await this.fetchHtml(listUrl, { timeoutMs: 25000, retries: 2, useBrowserFallback: true })
      const results = parseHomeCards(html, this.baseUrl)
      if (results.length > 0) return results.slice(0, 48)
      return this.searchInternal(genre, true)
    } catch (error) {
      if (error instanceof SiteDownError) throw error
      debugWarn(`[Scraper] getAnimeByGenre(${genre}, page=${page}) error: ${error}, falling back to search`)
      return this.searchInternal(genre, true)
    }
  }

  private parseSearchCards(html: string): AnimeSearchResult[] {
    if (html.length < 100) return []
    const $ = this.parseHtml(html)
    const results: AnimeSearchResult[] = []
    const seenIds = new Set<string>()

    this.selectCardElements($).each((_, el) => {
      const card = this.extractCardData($(el), $)
      if (!card || seenIds.has(card.id)) return
      seenIds.add(card.id)
      results.push(card)
    })

    return results
  }

  private async searchInternal(query: string, allowUnmatched = false): Promise<AnimeSearchResult[]> {
    const normalizedQuery = cleanSearchQuery(query)
    if (!normalizedQuery) return []

    const searchUrls = [
      `${this.baseUrl}/tim-kiem/${encodeURIComponent(normalizedQuery)}/`,
      `${this.baseUrl}/?s=${encodeURIComponent(normalizedQuery)}`,
    ]
    const candidates: AnimeSearchResult[] = []
    const rawOptions: HtmlFetchOptions = {
      timeoutMs: 8000,
      retries: 0,
      useBrowserFallback: false,
      allowDomainFallback: false,
    }

    for (const searchUrl of searchUrls) {
      try {
        const html = await this.fetchHtml(searchUrl, rawOptions)
        candidates.push(...this.parseSearchCards(html))
        const ranked = rankSearchResults(candidates, normalizedQuery, 24)
        if (ranked.length >= 12) return ranked
      } catch (error) {
        if (error instanceof SiteDownError) throw error
        debugWarn('[Scraper] Search attempt failed for', searchUrl, error)
      }
    }

    // One direct browser attempt handles pages that require rendering, without
    // another native request or alternate-domain fan-out.
    if (rankSearchResults(candidates, normalizedQuery, 24).length === 0) {
      try {
        const html = await this.fetchHtmlWithPlaywright(searchUrls[0], 20000)
        candidates.push(...this.parseSearchCards(html))
      } catch (error) {
        if (error instanceof SiteDownError) throw error
        debugWarn('[Scraper] Search browser fallback failed for', searchUrls[0], error)
      }
    }

    const ranked = rankSearchResults(candidates, normalizedQuery, 24)
    return ranked.length > 0 || !allowUnmatched ? ranked : candidates.slice(0, 24)
  }

  async search(query: string): Promise<AnimeSearchResult[]> {
    return this.searchInternal(query)
  }

  async getAnimeDetail(id: string): Promise<AnimeDetailExtended | null> {
    try {
      const detailUrl = `${this.baseUrl}/phim/${id}/`
      const html = await this.fetchHtml(detailUrl, { timeoutMs: 25000, retries: 2 })
      const anime = parseDetailFromHtml(html, id, this.baseUrl)
      if (!anime) return null

      // Fetch AniList metadata in one session-cached call
      try {
        const anilistMeta = await externalApi.getEnhancedMetadata(anime.title, anime.titleAlt)
        if (anilistMeta?.cover) anime.cover = anilistMeta.cover
        if (anilistMeta?.banner) anime.banner = anilistMeta.banner
        if ((!anime.description || anime.description.endsWith('...') || anime.description.length < 80) && anilistMeta?.synopsis) {
          anime.description = anilistMeta.synopsis
          anime.descriptionEn = anilistMeta.synopsis
        }
        if ((!anime.genres || anime.genres.length === 0) && anilistMeta?.genres?.length) {
          anime.genres = [...anilistMeta.genres]
          anime.tags = [...anilistMeta.genres]
        }
        if (!anime.status && anilistMeta?.status) anime.status = anilistMeta.status
        if (!anime.episodeCount && anilistMeta?.episodes) anime.episodeCount = anilistMeta.episodes
      } catch { /* non-fatal */ }

      // AniList image enrichment
      try {
        const anilist = await enrichWithAniList(anime.title)
        if (anilist.cover) anime.cover = anilist.cover
        if (anilist.banner) anime.banner = anilist.banner
      } catch { /* non-fatal */ }

      return anime
    } catch (error) {
      console.error('AnimeVietsub getAnimeDetail error:', error)
      return null
    }
  }

  async getEpisodes(animeId: string): Promise<Episode[]> {
    try {
      // First try the xem-phim.html page which has complete episode list
      const watchUrl = `${this.baseUrl}/phim/${animeId}/xem-phim.html`
      let html = await this.fetchHtml(watchUrl)
      let episodes = parseEpisodes(html, animeId)
      
      // If no episodes found, try the detail page
      if (episodes.length === 0) {
        const detailUrl = `${this.baseUrl}/phim/${animeId}/`
        html = await this.fetchHtml(detailUrl)
        episodes = parseEpisodes(html, animeId)
      }

      return episodes
    } catch (error) {
      console.error('AnimeVietsub getEpisodes error:', error)
      return []
    }
  }

  async getVideoServers(episodeId: string): Promise<VideoServer[]> {
    try {
      let episodeUrl: string
      let numericId: string | null = null
      if (/^\d+$/.test(episodeId)) {
        numericId = episodeId
      } else {
        const match = episodeId.match(/-(\d+)(?:\.html)?(?:[/?#]|$)/i)
        if (match) numericId = match[1]
      }

      if (numericId) {
        // First try the ajax POST backup endpoint to resolve all available server links
        try {
          const response = await fetch(`${this.baseUrl}/ajax/player`, {
            method: 'POST',
            headers: this.buildRequestHeaders({
              'Content-Type': 'application/x-www-form-urlencoded',
              'X-Requested-With': 'XMLHttpRequest',
              'Referer': this.baseUrl
            }),
            body: `episodeId=${encodeURIComponent(numericId)}&backup=1`
          })
          if (response.ok) {
            const data: any = await response.json().catch(() => null)
            if (data?.success && data.html) {
              const servers = parseServersFromBackupHtml(data.html, episodeId, this.baseUrl)
              if (servers.length > 0) {
                return servers
              }
            }
          }
        } catch (ajaxErr) {
          console.error('Failed to fetch backup servers via AJAX POST:', ajaxErr)
        }

        // Fallback: Use GET ajax endpoint to resolve default server link directly.
        try {
          const response = await fetch(`${this.baseUrl}/ajax/player?v=${encodeURIComponent(numericId)}`, {
            headers: this.buildRequestHeaders({
              'X-Requested-With': 'XMLHttpRequest',
              'Referer': this.baseUrl
            })
          })
          if (response.ok) {
            const data: any = await response.json().catch(() => null)
            const servers: VideoServer[] = []
            if (data?.link) {
              const link = String(data.link)
              servers.push({
                name: formatServerName(undefined, link),
                embedUrl: link,
                quality: 'FHD',
                type: data.playTech || 'iframe',
                source: 'animevietsub'
              })
            }
            if (servers.length > 0) {
              return servers
            }
          }
        } catch (e) {
          console.error('Failed to fetch default server via AJAX GET:', e)
        }
      }

      if (episodeId.startsWith('http')) {
        episodeUrl = episodeId
      } else if (episodeId.includes('/')) {
        episodeUrl = `${this.baseUrl}${episodeId}`
      } else {
        episodeUrl = `${this.baseUrl}/xem-phim/${episodeId}.html`
      }

      const html = await this.fetchHtml(episodeUrl, { timeoutMs: 30000, retries: 2 })
      return parseServersFromWatchHtml(html)
    } catch (error) {
      console.error('AnimeVietsub getVideoServers error:', error)
      return []
    }
  }

  async extractStreamUrl(server: VideoServer): Promise<StreamInfo | null> {
    return extractAnimeVietsubStream(server, {
      baseUrl: this.baseUrl,
      buildRequestHeaders: (extra) => this.buildRequestHeaders(extra),
      userProfile: this.stableProfile
    })
  }

  // Helper: Decode HTML entities
  private decodeHtml(html: string): string {
    return decodeHtml(html)
  }
}
