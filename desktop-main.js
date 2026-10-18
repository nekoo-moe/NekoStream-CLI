/**
 * NekoStream Desktop Application Main Process (Electron)
 * Bridges the Material 3 Web interface with native Windows desktop capabilities.
 */

const { app, BrowserWindow, session, ipcMain, shell } = require('electron')
const path = require('path')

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
    const { startWebServer } = require('./dist/cli/web-server')

    ensureDataDir()
    await resolveProviderDomains().catch((err) => {
      console.warn('[Desktop Startup] Warning resolving domains:', err.message)
    })
    await initDiscord().catch(() => {})

    // Bind to ephemeral port on 127.0.0.1 for maximum isolation and speed
    const instance = await startWebServer(0, '127.0.0.1')
    return instance
  } catch (err) {
    console.error('[Desktop Startup] Failed to start internal web server:', err)
    throw err
  }
}

function setupSessionSecurity() {
  // Relax CORS and inject appropriate Referer for video streaming CDNs
  session.defaultSession.webRequest.onBeforeSendHeaders((details, callback) => {
    const headers = { ...details.requestHeaders }
    const url = details.url.toLowerCase()

    // Provider stream CDN referers
    if (url.includes('abyss') || url.includes('hydrax') || url.includes('iamcdn') || url.includes('short.ink')) {
      headers['Referer'] = 'https://animevietsub.sale/'
      headers['Origin'] = 'https://animevietsub.sale'
    } else if (url.includes('anime47')) {
      headers['Referer'] = 'https://anime47.com/'
    }

    callback({ requestHeaders: headers })
  })

  // Block popup windows and open external URLs in system browser
  session.defaultSession.setPermissionRequestHandler((webContents, permission, callback) => {
    if (permission === 'fullscreen') {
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

  // Prevent internal navigation to external sites
  mainWindow.webContents.setWindowOpenHandler(({ url }) => {
    if (url.startsWith('http://localhost') || url.startsWith('http://127.0.0.1')) {
      return { action: 'allow' }
    }
    shell.openExternal(url)
    return { action: 'deny' }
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

// App Lifecycle
app.on('second-instance', () => {
  if (mainWindow) {
    if (mainWindow.isMinimized()) mainWindow.restore()
    mainWindow.focus()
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

