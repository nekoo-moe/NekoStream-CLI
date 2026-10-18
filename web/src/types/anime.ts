export interface AnimeSearchResult {
  id: string
  source: string
  title: string
  titleAlt?: string
  originalTitle?: string
  thumbnail?: string
  cover?: string
  banner?: string
  year?: number
  status?: string
  rating?: number
  imdbScore?: number
  totalEpisodes?: number
  tags?: string[]
  description?: string
  synopsis?: string
  genres?: string[]
  airingTime?: string
  airingDelay?: string
  airingInSeconds?: number
}

export interface AnimeDetail {
  id: string
  source: string
  title: string
  titleAlt?: string
  thumbnail?: string
  cover?: string
  banner?: string
  description?: string
  genres: string[]
  status?: string
  year?: number
  rating?: number
  episodeCount?: number
}

export interface Episode {
  id: string
  animeId: string
  number: number
  title?: string
  thumbnail?: string
  href?: string
}

export interface VideoServer {
  name: string
  embedUrl: string
  quality?: string
  type?: string
  source?: string
}

export interface StreamInfo {
  url: string
  type: 'hls' | 'mp4' | 'dash' | 'iframe'
  quality: string
  headers?: Record<string, string>
  qualities?: Array<{
    url: string
    quality: string
    bandwidth?: number
  }>
}

export interface HistoryItem {
  provider: string
  animeId: string
  animeTitle: string
  episodeId: string
  episodeTitle: string
  timestamp: number
  progress?: number
  duration?: number
}

export interface ProviderItem {
  id: string
  name: string
  isDefault: boolean
  isDeprecated: boolean
  warning?: string
}

export interface DailySchedule {
  day: string
  animes: AnimeSearchResult[]
  fetchedAt?: number
}

