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
      /win79|win88|sun88|sunwin|nhatvip|nhat-vip|adqc|go88|b52|b52club|shbet|jun88|new88|hi88|okvip|f8bet|mb66|ku11|sv388|yo88|i9bet|fb88|vsbet|five88|hit\.club|gemwin|789bet|789club|7zwin|rikvip|rik\.|nohu|nổ-hũ|casino|doubleclick|googlesyndication|googleadservices|adservice|exoclick|trafficjunky|popads|adcash|propellerads|adsterra|mgid|outbrain|taboola/.test(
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
      try {
        const root = document.head || document.documentElement
        if (root && !document.getElementById('neko-adblock-css')) {
          const style = document.createElement('style')
          style.id = 'neko-adblock-css'
          style.textContent = css
          root.appendChild(style)
        }
      } catch {}
    }

    const adPattern =
      /win79|win88|sun88|sunwin|nhatvip|nhat-vip|adqc|go88|b52|yo88|i9bet|fb88|vsbet|five88|hit\.club|gemwin|789bet|789club|7zwin|rikvip|rik\.|nohu|nổ\s*hũ|casino|worldcup|uy\s*lực|game\s*bài|gamebai|soi\s*kèo|soikeo|cá\s*cược|tài\s*xỉu|taixiu/i

    const removeAdNode = (node: Element) => {
      const container = node.closest(
        '#pc-catfixx, .pc-catfixx, .pc_catfix_adv, .notif-300, a, iframe, [class*="catfix"], [id*="catfix"], [class*="banner"], [id*="banner"], [class*="ads"], [id*="ads"], [class*="ad-"], [id*="ad-"], [class*="float"], [id*="float"], [class*="quangcao"], [class*="quang-cao"]'
      )
      ;(container || node).remove()
    }

    const cleanupAds = () => {
      try {
        hideAds()
        // 1. Direct targeted element removal for catfish & sidebar ads
        document.querySelectorAll(
          '#pc-catfixx, .pc-catfixx, .pc_catfix_adv, .notif-300, [class*="catfix"], [id*="catfix"], [class*="float-ck"], [id*="div-banner-floating"], a[href*="nhatvip"], a[href*="win79"], a[href*="sun88"], a[href*="adqc"], a[href*="go88"], a[href*="b52"], a[href*="chinhhang"], img[alt*="nhatvip"], img[alt*="win79"], img[title*="sun88"], img[alt*="sun88"]'
        ).forEach(el => el.remove())

        // 2. Scan links, images, iframes matching gambling patterns
        const candidates = document.querySelectorAll(
          'a[href], img[src], img[alt], img[title], iframe[src], [style*="position: fixed"], [style*="z-index"]'
        )
        for (const el of Array.from(candidates)) {
          const marker = `${el.getAttribute('href') || ''} ${el.getAttribute('src') || ''} ${el.getAttribute('alt') || ''} ${el.getAttribute('title') || ''} ${el.textContent || ''}`
          if (adPattern.test(marker)) removeAdNode(el)
        }

        // 3. Scan containers with gambling keywords and large dimensions
        for (const el of Array.from(document.querySelectorAll('div, section, aside, center'))) {
          const html = el.outerHTML.slice(0, 2000)
          const rect = el.getBoundingClientRect()
          if (adPattern.test(html) && (rect.width > 200 || rect.height > 60)) {
            el.remove()
          }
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

    window.addEventListener('load', () => {
      hideAds()
      cleanupAds()
    })

    const tryObserve = () => {
      if (document.documentElement) {
        new MutationObserver(() => {
          hideAds()
          cleanupAds()
        }).observe(document.documentElement, {
          childList: true,
          subtree: true
        })
      } else {
        setTimeout(tryObserve, 10)
      }
    }
    tryObserve()
    setInterval(cleanupAds, 200)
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

