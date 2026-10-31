/**
 * Watch Party — Frontend Type Definitions
 * Mirrors cli/party/types.ts for the Vue frontend.
 */

export interface PartyMember {
  peerId: string
  nickname: string
  isHost: boolean
  micMuted: boolean
  deafened: boolean
  speaking: boolean
  connectedAt: number
}

export interface PlaybackState {
  animeId: string
  episodeId: string
  time: number
  playing: boolean
  rate: number
  updatedAt: number
}

export interface RoomSettings {
  allowPeerControl: boolean
  locked: boolean
  turnServer?: { urls: string; username?: string; credential?: string }
}

export interface HomeFeedData {
  billboard?: any
  trending?: any[]
  latest?: any[]
  upcoming?: any[]
  continueWatching?: any[]
}

export interface RoomPublicInfo {
  id: string
  hostPeerId: string
  members: PartyMember[]
  playback: PlaybackState
  settings: RoomSettings
  tunnelUrl?: string | null
  homeFeed?: HomeFeedData
}

export interface TailscaleContext {
  installed: boolean
  active: boolean
  ip: string | null
  ipv6: string | null
  magicDns: string | null
  nodeName: string | null
  backendState: string
  funnelAvailable: boolean
  funnelRunning: boolean
  funnelUrl: string | null
}

export interface CreateRoomResponse {
  roomId: string
  hostPeerId: string
  localLink: string
  lanLinks: string[]
  tailscaleLink?: string | null
  tunnelLink: string | null
  tunnelRunning: boolean
}

export interface SystemContext {
  isDesktop: boolean
  platform: string
  cloudflaredStatus: 'ready' | 'not_installed' | 'checking'
  tailscale?: TailscaleContext
}

export interface PartyNavigateData {
  anime: { id: string; title: string; source?: string }
  episode?: { id: string; title?: string }
  serverName?: string
  payload?: {
    animeDetail?: any
    episodes?: any[]
    server?: any
    stream?: any
  }
}

// All message types (subset used by frontend)
export type SignalingMessage =
  | { type: 'party_joined'; member: PartyMember; room: RoomPublicInfo }
  | { type: 'party_join_error'; reason: string }
  | { type: 'party_member_left'; peerId: string; nickname: string }
  | { type: 'party_kicked'; reason?: string }
  | { type: 'room_dissolved'; reason: string }
  | { type: 'room_member_joined'; member: PartyMember }
  | {
      type: 'party_navigate_broadcast'
      anime: { id: string; title: string; source?: string }
      episode?: { id: string; title?: string }
      serverName?: string
      payload?: {
        animeDetail?: any
        episodes?: any[]
        server?: any
        stream?: any
      }
    }
  | { type: 'sync_action'; action: 'play' | 'pause' | 'seek' | 'episode'; time: number; timestamp: number; animeId?: string; episodeId?: string }
  | { type: 'sync_heartbeat'; time: number; playing: boolean; rate: number; timestamp: number }
  | { type: 'chat_broadcast'; peerId: string; nickname: string; text: string; videoTime: number; ts: number }
  | { type: 'danmaku_broadcast'; text: string; color: string; nickname: string; peerId: string }
  | { type: 'reaction_broadcast'; emoji: string; nickname: string; peerId: string }
  | { type: 'voice_relay'; fromPeerId: string; kind: 'offer' | 'answer' | 'ice'; payload: unknown }
  | { type: 'voice_speaking_broadcast'; peerId: string; speaking: boolean }
  | { type: 'room_settings_broadcast'; settings: RoomSettings }
  | { type: 'party_home_broadcast'; feed: HomeFeedData }

export interface ChatMessage {
  peerId: string
  nickname: string
  text: string
  videoTime: number
  ts: number
  isSelf: boolean
}

export interface DanmakuItem {
  id: string
  text: string
  color: string
  nickname: string
}

export interface ReactionItem {
  id: string
  emoji: string
  nickname: string
  x: number // random x position 0-100
}

