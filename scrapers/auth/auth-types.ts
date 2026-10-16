import type { AccountProviderId } from '../../provider-types'

export interface ProviderAuthStatus {
  provider: AccountProviderId
  loggedIn: boolean
  cookieCount: number
  hasAuthLikeCookie: boolean
  authConfirmed?: boolean
  userDisplayName?: string
  userAvatarUrl?: string
  userId?: string | number
}

export interface UserDataItem {
  animeId: string
  title: string
  thumbnail?: string
  url: string
  episodeNumber?: number
  status?: string // watching, completed, favorite, etc.
}

export interface NotificationItem {
  id: string
  animeId?: string
  title: string
  message: string
  url: string
  thumbnail?: string
  timeAgo: string
  isRead: boolean
}

export interface UserDataResult {
  success: boolean
  authenticated: boolean
  items: UserDataItem[]
  notifications?: NotificationItem[]
  totalPages?: number
  currentPage?: number
  error?: string
}

export type Anime47ListStatus =
  | 'favorite'
  | 'watching'
  | 'completed'
  | 'on_hold'
  | 'dropped'
  | 'plan_to_watch'
  | 'history'

