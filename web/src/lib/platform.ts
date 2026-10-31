/**
 * Platform Detection Helper
 * Distinguishes between native NekoStream Desktop (Electron) and Web Browser environments.
 */

export function isDesktopApp(): boolean {
  if (typeof window === 'undefined') return false
  const w = window as any
  return Boolean(
    w.desktopApi?.isElectron ||
    /electron/i.test(navigator.userAgent) ||
    w.__NEKO_DESKTOP__
  )
}

export function isWebBrowser(): boolean {
  return !isDesktopApp()
}

export interface DesktopApi {
  isElectron: boolean
  platform: string
  version: string
  minimize: () => void
  maximize: () => void
  close: () => void
  openExternal: (url: string) => void
  navigate?: (url: string) => void
  returnHome?: () => void
}

export function getDesktopApi(): DesktopApi | null {
  if (typeof window === 'undefined') return null
  const w = window as any
  return w.desktopApi ?? null
}

