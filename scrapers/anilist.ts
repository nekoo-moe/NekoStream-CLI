/**
 * Shared AniList GraphQL utility for image enrichment.
 *
 * Delegates to the unified, rate-limited and cached AniListApiService in anilist-api.ts
 * so all AniList queries share a single rate-limit quota, queue, and cache.
 *
 * Non-throwing — returns empty object on any network or parse error.
 */

import { anilistApi } from './anilist-api'

export interface AniListImageResult {
  cover?: string   // coverImage.extraLarge — high-res portrait thumbnail
  banner?: string  // bannerImage — 1900×400 landscape background
  anilistId?: number
}

export async function enrichWithAniList(
  rawTitle: string,
  _timeoutMs = 8000
): Promise<AniListImageResult> {
  try {
    const data = await anilistApi.getEnhancedMetadata(rawTitle)
    if (!data) return {}
    return {
      cover: data.cover,
      banner: data.banner,
      anilistId: data.anilistId,
    }
  } catch {
    return {}
  }
}
