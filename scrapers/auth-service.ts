/**
 * Auth Service Facade for NekoStream CLI
 * Re-exports shared auth types, session management, and provider-specific
 * authentication / list fetching modules.
 */

export type {
  ProviderAuthStatus,
  UserDataItem,
  NotificationItem,
  UserDataResult,
  Anime47ListStatus
} from './auth/auth-types'

export { getAuthStatus, logoutProvider } from './auth/auth-session-service'

export { getProviderCookieHeader } from '../storage'

// AnimeVietsub Auth
export { loginAnimeVietsubInteractive } from './auth/animevietsub/login'
export {
  fetchAvsPage,
  fetchAnimeVietsubList,
  fetchAllAnimeVietsubList,
  fetchAnimeVietsubNotifications
} from './auth/animevietsub/lists'

// Anime47 Auth & Streaming
export { fetchA47Page } from './auth/anime47/client'
export { interceptA47StreamUrl } from './auth/anime47/stream-interceptor'
export { loginAnime47Interactive } from './auth/anime47/login'
export {
  fetchAnime47List,
  fetchAllAnime47List,
  fetchAnime47Notifications,
  fetchAnime47Profile
} from './auth/anime47/lists'
