import type { Browser, BrowserContext, Page } from 'playwright'
import type { StoredCookie } from '../../storage'
import { AD_HIDE_CSS } from '../adblock-policy'

export function hasAuthLikeCookie(cookies: StoredCookie[]): boolean {
  return cookies.some(c => /sess|auth|token|user|member|login/i.test(c.name))
}

export function normalizeSameSite(v?: string): 'Strict' | 'Lax' | 'None' | undefined {
  if (!v) return undefined
  const n = v.toLowerCase()
  if (n === 'strict') return 'Strict'
  if (n === 'lax') return 'Lax'
  if (n === 'none' || n === 'no_restriction') return 'None'
  return undefined
}

export function toStoredCookie(c: any): StoredCookie {
  return {
    name: c.name,
    value: c.value,
    domain: c.domain || '',
    path: c.path || '/',
    secure: Boolean(c.secure),
    httpOnly: Boolean(c.httpOnly),
    sameSite: normalizeSameSite(c.sameSite),
    expirationDate: c.expires !== -1 ? c.expires : undefined
  }
}

export async function launchHeadfulBrowser(): Promise<Browser> {
  const { chromium } = await import('playwright')
  try {
    const browser = await chromium.launch({
      headless: false,
      args: ['--disable-blink-features=AutomationControlled', '--no-sandbox']
    })
    return browser
  } catch (err) {
    const msg = err instanceof Error ? err.message : String(err)
    if (msg.includes("Executable doesn't exist") || msg.includes('browserType.launch')) {
      throw new Error(
        'Trình duyệt Playwright chưa được cài. Chạy: npx playwright install chromium'
      )
    }
    throw err
  }
}

/** Singleton adblocker instance — initialized once, reused for all contexts */
let _adblocker: any = null
export async function getAdblocker(): Promise<any> {
  if (_adblocker) return _adblocker
  try {
    const { PlaywrightBlocker } = await import('@ghostery/adblocker-playwright')
    const { fetch } = await import('cross-fetch')
    _adblocker = await PlaywrightBlocker.fromPrebuiltAdsAndTracking(fetch)
  } catch {
    _adblocker = null
  }
  return _adblocker
}

/**
 * Apply ad blocking to a Playwright BrowserContext.
 * Sets up CSS/JS pop-up blocking via context.addInitScript (context-level).
 */
export async function applyAdBlocking(context: BrowserContext): Promise<void> {
  await context.route('**/*', route => {
    const url = route.request().url().toLowerCase()
    if (
      /win88|yo88|i9bet|sunwin|fb88|vsbet|five88|hit\.club|gemwin|789bet|7zwin|rikvip|rik\.|nohu|nổ-hũ|casino|doubleclick|googlesyndication|googleadservices|adservice|exoclick|trafficjunky|popads|adcash|propellerads|adsterra|mgid|outbrain|taboola/.test(
        url
      )
    ) {
      return route.abort()
    }
    return route.continue()
  })

  // CSS + JS pop-up blocking at context level (runs on every page before load)
  await context.addInitScript(css => {
    window.open = () => null
    window.alert = () => {}
    window.confirm = () => false
    window.prompt = () => null

    const hideAds = () => {
      const style = document.createElement('style')
      style.textContent = css
      document.head?.appendChild(style)
    }

    const adPattern =
      /win88|yo88|i9bet|sunwin|fb88|vsbet|five88|hit\.club|gemwin|789bet|7zwin|rikvip|rik\.|nohu|nổ\s*hũ|casino|worldcup|uy\s*lực/i

    const removeAdNode = (node: Element) => {
      const container = node.closest(
        'a, iframe, [class*="banner"], [id*="banner"], [class*="ads"], [id*="ads"], [class*="ad-"], [id*="ad-"]'
      )
      ;(container || node).remove()
    }

    const cleanupAds = () => {
      try {
        const candidates = document.querySelectorAll(
          'a[href], img[src], iframe[src], [style*="position: fixed"], [style*="z-index"]'
        )
        for (const el of Array.from(candidates)) {
          const marker = `${el.getAttribute('href') || ''} ${el.getAttribute('src') || ''} ${el.getAttribute('alt') || ''} ${el.getAttribute('title') || ''} ${el.textContent || ''}`
          if (adPattern.test(marker)) removeAdNode(el)
        }

        for (const el of Array.from(document.querySelectorAll('div, section, aside'))) {
          const html = el.outerHTML.slice(0, 2000)
          const rect = el.getBoundingClientRect()
          if (adPattern.test(html) && (rect.width > 250 || rect.height > 80)) el.remove()
        }
      } catch {}
    }

    if (document.readyState === 'loading') {
      document.addEventListener('DOMContentLoaded', () => {
        hideAds()
        cleanupAds()
      })
    } else {
      hideAds()
      cleanupAds()
    }

    new MutationObserver(cleanupAds).observe(document.documentElement, {
      childList: true,
      subtree: true
    })
    setInterval(cleanupAds, 500)
  }, AD_HIDE_CSS)
}

/**
 * Apply network-level ad blocking to a specific Playwright Page.
 */
export async function applyAdBlockingToPage(page: Page): Promise<void> {
  const blocker = await getAdblocker()
  if (blocker) {
    await blocker.enableBlockingInPage(page)
  }
}

