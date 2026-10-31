const { contextBridge, ipcRenderer } = require('electron')

contextBridge.exposeInMainWorld('desktopApi', {
  isElectron: true,
  platform: process.platform,
  version: process.env.NEKOSTREAM_VERSION || '2026.4.5',
  minimize: () => ipcRenderer.send('window:minimize'),
  maximize: () => ipcRenderer.send('window:maximize'),
  close: () => ipcRenderer.send('window:close'),
  openExternal: (url) => ipcRenderer.send('shell:openExternal', url),
  navigate: (url) => ipcRenderer.send('window:navigate', url),
  returnHome: () => ipcRenderer.send('window:returnHome')
})

