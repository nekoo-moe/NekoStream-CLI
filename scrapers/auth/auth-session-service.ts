import { loadAuthSession, clearAuthSession } from '../../storage'
import type { AccountProviderId } from '../../provider-types'
import type { ProviderAuthStatus } from './auth-types'
import { hasAuthLikeCookie } from './browser-login'

export function getAuthStatus(provider: AccountProviderId): ProviderAuthStatus {
  const session = loadAuthSession(provider)
  if (!session) return { provider, loggedIn: false, cookieCount: 0, hasAuthLikeCookie: false }

  const nowEpoch = Date.now() / 1000
  const valid = session.cookies.filter(c => !c.expirationDate || c.expirationDate > nowEpoch)
  const authCookie = hasAuthLikeCookie(valid)
  return {
    provider,
    loggedIn: Boolean(session.authConfirmed || session.userDisplayName || authCookie),
    cookieCount: valid.length,
    hasAuthLikeCookie: authCookie,
    authConfirmed: session.authConfirmed,
    userDisplayName: session.userDisplayName,
    username: session.username,
    userAvatarUrl: session.userAvatarUrl,
    userId: session.userId
  }
}

export function logoutProvider(provider: AccountProviderId): void {
  clearAuthSession(provider)
}

