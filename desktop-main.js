/**
 * NekoStream Desktop Application Main Process (Electron)
 * Bridges the Material 3 Web interface with native Windows desktop capabilities.
 */

globalThis.__NEKO_DESKTOP__ = true
process.env.NEKO_DESKTOP = '1'

const { app, BrowserWindow, session, ipcMain, shell, webFrameMain } = require('electron')
const path = require('path')
const {
  AD_PROBE_HOSTS,
  isIntrusiveAdHost,
  hostnameOf,
  hostMatches,
  isProviderHost,
  isStreamHost,
  isPlaybackHost,
} = require('./dist/player-policy')
const { getResolvedBaseUrl } = require('./dist/scrapers/domain-resolver')

// Disable Blink automation features for smoother provider playback
app.commandLine.appendSwitch('disable-blink-features', 'AutomationControlled')
app.commandLine.appendSwitch('enable-features', 'VaapiVideoDecoder')

// Single instance lock
const gotTheLock = app.requestSingleInstanceLock()
if (!gotTheLock) {
  app.quit()
  process.exit(0)
}

let mainWindow = null
let serverInstance = null

function getIconPath() {
  const iconExt = process.platform === 'win32' ? 'icon.ico' : 'icon.png'
  const iconPath = path.join(__dirname, 'assets', iconExt)
  return iconPath
}

async function startBackendServer() {
  try {
    const { ensureDataDir } = require('./dist/storage')
    const { resolveProviderDomains } = require('./dist/cli/domain-startup')
    const { initDiscord } = require('./dist/discord')
    const { startWebServer, printWebServerBanner } = require('./dist/cli/web-server')

    ensureDataDir()
    await resolveProviderDomains().catch((err) => {
      console.warn('[Desktop Startup] Warning resolving domains:', err.message)
    })
    await initDiscord().catch(() => {})

    // Bind on 0.0.0.0 so other LAN devices can connect and test
    const instance = await startWebServer(3000, '0.0.0.0')
    if (typeof printWebServerBanner === 'function') {
      printWebServerBanner({ mode: 'desktop', port: instance.port })
    }
    return instance
  } catch (err) {
    console.error('[Desktop Startup] Failed to start internal web server:', err)
    throw err
  }
}

function setupSessionSecurity() {
  const sess = session.defaultSession

  // Network-level ad-blocking (like browser extensions)
  sess.webRequest.onBeforeRequest({ urls: ['*://*/*'] }, (details, callback) => {
    const hostname = hostnameOf(details.url)
    const lowerUrl = details.url.toLowerCase()

    // 1. Unconditional block for intrusive / gambling / popup ad networks
    const isIntrusiveAd =
      isIntrusiveAdHost(hostname) ||
      (lowerUrl.includes('banner') &&
        (lowerUrl.includes('casino') ||
          lowerUrl.includes('tai-xiu') ||
          lowerUrl.includes('keo-nha-cai')))

    if (isIntrusiveAd) {
      return callback({ cancel: true })
    }

    // 2. Block ad tracking domains in players / iframes
    if (details.url && details.url.includes('devtools-warning')) {
      return callback({ cancel: true })
    }

    // Probes from local app or providers are allowed; other ad probes blocked
    const fromLocal =
      hostname === 'localhost' ||
      hostname === '127.0.0.1' ||
      isProviderHost(hostnameOf(details.referrer)) ||
      isProviderHost(hostnameOf(details.initiator))

    if (!fromLocal && hostMatches(hostname, AD_PROBE_HOSTS)) {
      return callback({ cancel: true })
    }

    return callback({ cancel: false })
  })

  // Strip CSP and X-Frame-Options on playback hosts
  sess.webRequest.onHeadersReceived({ urls: ['*://*/*'] }, (details, callback) => {
    if (!isPlaybackHost(hostnameOf(details.url))) {
      return callback({ cancel: false })
    }
    const responseHeaders = { ...details.responseHeaders }
    for (const key of Object.keys(responseHeaders)) {
      const lowerKey = key.toLowerCase()
      if (
        lowerKey === 'content-security-policy' ||
        lowerKey === 'content-security-policy-report-only' ||
        lowerKey === 'x-frame-options'
      ) {
        delete responseHeaders[key]
      }
    }
    callback({ cancel: false, responseHeaders })
  })

  // Relax CORS and inject appropriate Referer for video streaming CDNs
  sess.webRequest.onBeforeSendHeaders({ urls: ['*://*/*'] }, (details, callback) => {
    const headers = { ...details.requestHeaders }
    const url = details.url.toLowerCase()
    let avsBase = 'https://animevietsub.news/'
    try {
      avsBase = getResolvedBaseUrl('animevietsub') || avsBase
      if (!avsBase.endsWith('/')) avsBase += '/'
    } catch {}

    // Provider stream CDN referers
    if (
      url.includes('abyss') ||
      url.includes('hydrax') ||
      url.includes('iamcdn') ||
      url.includes('short.ink')
    ) {
      headers['Referer'] = avsBase
      headers['Origin'] = new URL(avsBase).origin
    } else if (url.includes('anime47')) {
      headers['Referer'] = 'https://anime47.com/'
    }

    callback({ requestHeaders: headers })
  })

  // Block permission requests except fullscreen and clipboard
  sess.setPermissionRequestHandler((webContents, permission, callback) => {
    if (permission === 'fullscreen' || permission.includes('clipboard')) {
      return callback(true)
    }
    callback(false)
  })
}

async function createMainWindow(appUrl) {
  mainWindow = new BrowserWindow({
    title: 'NekoStream',
    width: 1360,
    height: 860,
    minWidth: 1024,
    minHeight: 680,
    center: true,
    frame: true, // Native Windows Title Bar as requested
    autoHideMenuBar: true, // Clean look without traditional Alt menu bar
    backgroundColor: '#0f0b13', // Material 3 surface color (zero white flash)
    icon: getIconPath(),
    show: false,
    webPreferences: {
      preload: path.join(__dirname, 'desktop-preload.js'),
      contextIsolation: true,
      nodeIntegration: false,
      sandbox: false,
      webSecurity: false, // Allows HLS playback across diverse provider CDNs without browser CORS blocks
    },
  })

  mainWindow.once('ready-to-show', () => {
    if (mainWindow) {
      mainWindow.show()
    }
  })

  // Deny all popup windows and ad tabs from players/iframes
  mainWindow.webContents.setWindowOpenHandler(({ url }) => {
    if (url.startsWith('http://localhost') || url.startsWith('http://127.0.0.1')) {
      return { action: 'allow' }
    }
    // Block popup windows from stream players
    return { action: 'deny' }
  })

  // Prevent embedded iframes or external scripts from navigating the top-level main window
  mainWindow.webContents.on('will-navigate', (event, targetUrl) => {
    const isAllowed =
      targetUrl.startsWith('http://localhost') ||
      targetUrl.startsWith('http://127.0.0.1') ||
      targetUrl.includes('.trycloudflare.com') ||
      /^https?:\/\/(192\.168\.|10\.|172\.(1[6-9]|2\d|3[01])\.|100\.)/.test(targetUrl)

    if (!isAllowed) {
      event.preventDefault()
      console.warn('[Security] Blocked unauthorized top-level window navigation to:', targetUrl)
    }
  })

  // Frame script injector to neutralize anti-adblock detection & popup triggers in HDX / Abyss / Hydrax
  const injectIntoFrame = (frame) => {
    try {
      if (!frame || (frame.isDestroyed && frame.isDestroyed())) return
      // Never inject into the top-level main window
      if (!frame.parent) return

      const frameUrl = frame.url || ''
      const host = hostnameOf(frameUrl)
      // Only inject into stream hosts or any iframe under playback hosts
      if (host && !isStreamHost(host) && !isPlaybackHost(host)) {
        return
      }

      frame
        .executeJavaScript(
          `
        (function() {
          if (window.__neko_cleaner_active__) return;
          window.__neko_cleaner_active__ = true;

          // --- 0. Neutralize ServiceWorker in frames to prevent Mojo cross-origin crash (reason 123) ---
          try {
            if (window.navigator) {
              Object.defineProperty(window.navigator, 'serviceWorker', {
                get: function() {
                  return {
                    register: function() { return Promise.reject(new Error('ServiceWorker disabled')); },
                    getRegistration: function() { return Promise.resolve(undefined); },
                    getRegistrations: function() { return Promise.resolve([]); },
                    addEventListener: function() {},
                    removeEventListener: function() {},
                    controller: null,
                    ready: new Promise(function() {})
                  };
                },
                configurable: true
              });
            }
          } catch(e) {}

          // --- 1. Neutralize window.open to prevent popup blockers from throwing on .focus() ---
          // Anti-adblock scripts on Abyss/Hydrax catch .focus() TypeError on blocked windows to trigger
          // "Due to certain reasons (AdBlock/Sandbox), ads are not being displayed..."
          try {
            window.open = function(url) {
              return {
                closed: false,
                focus: function() {},
                blur: function() {},
                close: function() {},
                postMessage: function() {},
                location: { href: url || '' }
              };
            };
          } catch(e) {}

          // --- 2. Prevent anti-adblock document.write from wiping out the player ---
          try {
            const _origDocWrite = document.write.bind(document);
            document.write = function(content) {
              if (
                typeof content === 'string' &&
                (content.includes('AdBlock/Sandbox') ||
                 content.includes('Due to certain reasons') ||
                 content.includes('disable AdBlock') ||
                 content.includes('removing the Sandbox'))
              ) {
                return;
              }
              return _origDocWrite(content);
            };
          } catch(e) {}

          // --- 3. CSS block for ads ---
          if (!document.getElementById('__neko_adblock__')) {
            const style = document.createElement('style');
            style.id = '__neko_adblock__';
            style.textContent = [
              'img[src*="in88"],img[src*="quayhu"],img[src*="nohu"],',
              'img[src*="188bet"],img[src*="kubet"],img[src*="w88"],img[src*="fun88"],img[src*="sin88"],',
              'div[style*="sin88"],div[style*="in88"],',
              '[class*="art-ad"],[class*="artplayer-ad"],[class*="art-ads"],[class*="artplayer-ads"],',
              '[class*="ads-container"],[class*="ad-container"],[class*="pause-ad"],[id*="pause-ad"],',
              '[class*="ads-pause"],[id*="ads-pause"],[class*="overlay-ad"],[id*="overlay-ad"],',
              '[class*="popup-ad"],[id*="popup-ad"],[class*="quangcao"],[id*="quangcao"],',
              '[class*="qc-"],[id*="qc-"] { display:none!important }'
            ].join('');
            (document.head || document.documentElement).appendChild(style);
          }

          // --- 4. DOM cleaner & Abyss Overlay Bypass ---
          const AD_TEXTS = ['Đóng quảng cáo', 'Đóng và xem tiếp', 'Quảng cáo'];
          const AD_SRCS  = ['in88', 'quayhu', 'nohu', '188bet', 'kubet', 'w88', 'fun88', 'sin88'];

          const clean = () => {
            try {
              // Bypass Abyss/Hydrax popup click-jacking by rewriting the overlay click event
              const overlay = document.getElementById('overlay');
              if (overlay) {
                overlay.onclick = (e) => {
                  if (e) {
                    e.stopPropagation();
                    e.preventDefault();
                  }
                  if (window.jwplayer && typeof window.jwplayer === 'function') {
                    try {
                      window.jwplayer().play();
                    } catch(err) {}
                  }
                  overlay.remove();
                };
                overlay.ontouchend = overlay.onclick;

                // Auto-remove overlay if player is active
                if (document.querySelector('video') || (window.jwplayer && typeof window.jwplayer === 'function')) {
                  try {
                    window.jwplayer().play();
                  } catch(e) {}
                  overlay.remove();
                }
              }

              if (!document.body) return;
              document.querySelectorAll('div,section,article,button,a,span,img').forEach(el => {
                const txt = (el.innerText || el.textContent || '').trim();
                const src = (el.src || el.getAttribute('src') || el.getAttribute('href') || '').toLowerCase();
                const isAdTxt = AD_TEXTS.some(t => txt === t || txt.startsWith(t));
                const isAdSrc = AD_SRCS.some(k => src.includes(k));
                if (!isAdTxt && !isAdSrc) return;

                let node = el;
                for (let i = 0; i < 10; i++) {
                  const p = node.parentElement;
                  if (!p || p === document.body || p === document.documentElement) break;
                  if (p.querySelector('video') || p.querySelector('canvas')) break;

                  const className = (p.className || '').toString().toLowerCase();
                  const id = (p.id || '').toString().toLowerCase();
                  const isAdContainer = className.includes('ad') || className.includes('qc') || className.includes('banner') || className.includes('popup') || className.includes('overlay') ||
                                        id.includes('ad') || id.includes('qc') || id.includes('banner') || id.includes('popup') || id.includes('overlay');

                  const cs = getComputedStyle(p);
                  if (cs.position === 'fixed' || cs.position === 'absolute' || isAdContainer) {
                    p.remove(); return;
                  }
                  node = p;
                }
                el.remove();
              });
            } catch(e) {}
          };

          clean();
          setInterval(clean, 250);
        })();
      `
        )
        .catch(() => {})
    } catch (err) {
      console.error('[Desktop] Failed to inject frame:', err)
    }
  }

  mainWindow.webContents.on('did-frame-finish-load', (e, isMainFrame, frameProcessId, frameRoutingId) => {
    if (!isMainFrame) {
      const frame = webFrameMain.fromId(frameProcessId, frameRoutingId)
      if (frame) {
        injectIntoFrame(frame)
      }
    }
  })

  mainWindow.webContents.on('frame-created', (e, details) => {
    const frame = details.frame
    injectIntoFrame(frame)
    setTimeout(() => {
      injectIntoFrame(frame)
    }, 300)
    setTimeout(() => {
      injectIntoFrame(frame)
    }, 1000)
  })

  // Recover gracefully if a subframe or renderer process encounters an unexpected termination
  mainWindow.webContents.on('render-process-gone', (event, details) => {
    console.error('[Desktop] Renderer process gone:', details)
    if (details.reason !== 'clean-exit' && details.reason !== 'killed') {
      console.warn('[Desktop] Attempting automatic window reload after unexpected crash...')
      setTimeout(() => {
        if (mainWindow && !mainWindow.isDestroyed()) {
          mainWindow.reload()
        }
      }, 500)
    }
  })

  mainWindow.on('closed', () => {
    mainWindow = null
  })

  await mainWindow.loadURL(appUrl)
}

// IPC Handlers
ipcMain.on('window:minimize', () => {
  if (mainWindow && !mainWindow.isDestroyed()) mainWindow.minimize()
})

ipcMain.on('window:maximize', () => {
  if (mainWindow && !mainWindow.isDestroyed()) {
    if (mainWindow.isMaximized()) mainWindow.unmaximize()
    else mainWindow.maximize()
  }
})

ipcMain.on('window:close', () => {
  if (mainWindow && !mainWindow.isDestroyed()) mainWindow.close()
})

ipcMain.on('shell:openExternal', (event, url) => {
  if (typeof url === 'string' && /^https?:\/\//i.test(url)) {
    shell.openExternal(url)
  }
})

ipcMain.on('window:navigate', (_event, targetUrl) => {
  if (mainWindow && !mainWindow.isDestroyed() && typeof targetUrl === 'string') {
    const isAllowed =
      targetUrl.startsWith('http://localhost') ||
      targetUrl.startsWith('http://127.0.0.1') ||
      targetUrl.includes('.trycloudflare.com') ||
      /^https?:\/\/(192\.168\.|10\.|172\.(1[6-9]|2\d|3[01])\.|100\.)/.test(targetUrl)

    if (isAllowed) {
      mainWindow.loadURL(targetUrl)
    }
  }
})

ipcMain.on('window:returnHome', () => {
  if (mainWindow && !mainWindow.isDestroyed() && serverInstance?.url) {
    mainWindow.loadURL(serverInstance.url)
  }
})

// Protocol Registration
if (process.defaultApp) {
  if (process.argv.length >= 2) {
    app.setAsDefaultProtocolClient('nekostream', process.execPath, [path.resolve(process.argv[1])])
  }
} else {
  app.setAsDefaultProtocolClient('nekostream')
}

function handleDeepLink(link) {
  if (!mainWindow || mainWindow.isDestroyed()) return
  try {
    if (link.startsWith('nekostream://')) {
      const parsed = new URL(link)
      const targetUrl = parsed.searchParams.get('url')
      const code = parsed.searchParams.get('code')
      if (targetUrl) {
        mainWindow.loadURL(targetUrl)
        return
      }
      if (code && serverInstance?.port) {
        mainWindow.loadURL(`http://localhost:${serverInstance.port}/?party=${encodeURIComponent(code)}`)
        return
      }
    } else if (link.includes('.trycloudflare.com') || link.includes('?party=')) {
      mainWindow.loadURL(link)
    }
  } catch (err) {
    console.warn('[Desktop] Error handling deep link:', err)
  }
}

// App Lifecycle
app.on('second-instance', (_event, commandLine) => {
  if (mainWindow) {
    if (mainWindow.isMinimized()) mainWindow.restore()
    mainWindow.focus()

    const deepLink = commandLine.find(
      (arg) => typeof arg === 'string' && (arg.startsWith('nekostream://') || arg.includes('trycloudflare.com') || arg.includes('?party='))
    )
    if (deepLink) {
      handleDeepLink(deepLink)
    }
  }
})

app.whenReady().then(async () => {
  try {
    setupSessionSecurity()
    serverInstance = await startBackendServer()
    await createMainWindow(serverInstance.url)
  } catch (err) {
    console.error('Fatal Desktop launch error:', err)
    app.quit()
  }
})

app.on('window-all-closed', () => {
  if (process.platform !== 'darwin') {
    app.quit()
  }
})

app.on('before-quit', async () => {
  try {
    const { clearDiscordPresence } = require('./dist/discord')
    clearDiscordPresence()
  } catch {}
  if (serverInstance && typeof serverInstance.close === 'function') {
    await serverInstance.close().catch(() => {})
  }
})

