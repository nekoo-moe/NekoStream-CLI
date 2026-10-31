/**
 * Watch Party — Type Definitions (Backend + Shared)
 */

export interface PartyMember {
  peerId: string;
  nickname: string;
  isHost: boolean;
  micMuted: boolean;
  deafened: boolean;
  speaking: boolean;
  connectedAt: number;
}

export interface PlaybackState {
  animeId: string;
  episodeId: string;
  time: number;
  playing: boolean;
  rate: number;
  updatedAt: number; // Date.now() on Host when this state was set
  mediaContext?: {
    animeDetail?: any;
    episodes?: any[];
    episode?: any;
    server?: any;
    stream?: any;
  };
}

export interface RoomSettings {
  allowPeerControl: boolean;
  locked: boolean;
  turnServer?: { urls: string; username?: string; credential?: string };
}

export interface HomeFeedData {
  billboard?: any;
  trending?: any[];
  latest?: any[];
  upcoming?: any[];
  continueWatching?: any[];
}

export interface PartyRoom {
  id: string; // format: NEKO-XXXXXX
  hostPeerId: string;
  members: Map<string, PartyMember>;
  playback: PlaybackState;
  settings: RoomSettings;
  createdAt: number;
  tunnelUrl?: string | null;
  homeFeed?: HomeFeedData;
}

// ── Signaling message types ──────────────────────────────────────────────────

export type SignalingMessage =
  // Join / Leave
  | { type: 'party_join'; roomId: string; nickname: string; peerId: string }
  | { type: 'party_joined'; member: PartyMember; room: RoomPublicInfo }
  | { type: 'party_join_error'; reason: string }
  | { type: 'party_leave'; roomId: string }
  | { type: 'party_member_left'; peerId: string; nickname: string }
  | { type: 'party_kick'; targetPeerId: string }
  | { type: 'party_kicked'; reason?: string }
  | { type: 'room_dissolved'; reason: string }
  | { type: 'room_member_joined'; member: PartyMember }
  // Navigation & Lobby
  | {
      type: 'party_navigate';
      anime: { id: string; title: string; source?: string };
      episode?: { id: string; title?: string };
      serverName?: string;
      payload?: {
        animeDetail?: any;
        episodes?: any[];
        server?: any;
        stream?: any;
      };
    }
  | {
      type: 'party_navigate_broadcast';
      anime: { id: string; title: string; source?: string };
      episode?: { id: string; title?: string };
      serverName?: string;
      payload?: {
        animeDetail?: any;
        episodes?: any[];
        server?: any;
        stream?: any;
      };
    }
  // Sync
  | { type: 'sync_play'; time: number; timestamp: number }
  | { type: 'sync_pause'; time: number; timestamp: number }
  | { type: 'sync_seek'; time: number; timestamp: number }
  | { type: 'sync_episode'; animeId: string; episodeId: string; time: number }
  | { type: 'sync_heartbeat'; time: number; playing: boolean; rate: number; timestamp: number }
  | { type: 'sync_action'; action: 'play' | 'pause' | 'seek' | 'episode'; time: number; timestamp: number; animeId?: string; episodeId?: string }
  // Chat & Reactions
  | { type: 'chat_message'; text: string; videoTime: number }
  | { type: 'chat_broadcast'; peerId: string; nickname: string; text: string; videoTime: number; ts: number }
  | { type: 'danmaku_message'; text: string; color?: string }
  | { type: 'danmaku_broadcast'; text: string; color: string; nickname: string; peerId: string }
  | { type: 'reaction'; emoji: string }
  | { type: 'reaction_broadcast'; emoji: string; nickname: string; peerId: string }
  // Voice WebRTC signaling
  | { type: 'voice_sdp_offer'; targetPeerId: string; sdp: RTCSessionDescriptionInit }
  | { type: 'voice_sdp_answer'; targetPeerId: string; sdp: RTCSessionDescriptionInit }
  | { type: 'voice_ice_candidate'; targetPeerId: string; candidate: RTCIceCandidateInit }
  | { type: 'voice_relay'; fromPeerId: string; kind: 'offer' | 'answer' | 'ice'; payload: unknown }
  | { type: 'voice_speaking_start'; peerId: string }
  | { type: 'voice_speaking_stop'; peerId: string }
  | { type: 'voice_speaking_broadcast'; peerId: string; speaking: boolean }
  // Room settings
  | { type: 'room_settings_update'; allowPeerControl?: boolean; locked?: boolean; turnServer?: RoomSettings['turnServer'] }
  | { type: 'room_settings_broadcast'; settings: RoomSettings }
  | { type: 'room_host_transfer'; newHostPeerId: string }
  // Host Home Feed Mirror
  | { type: 'party_home_sync'; feed: HomeFeedData }
  | { type: 'party_home_broadcast'; feed: HomeFeedData };

/** Public (safe-to-broadcast) room info sent to joining clients */
export interface RoomPublicInfo {
  id: string;
  hostPeerId: string;
  members: PartyMember[];
  playback: PlaybackState;
  settings: RoomSettings;
  tunnelUrl?: string | null;
  homeFeed?: HomeFeedData;
}

export type CloudflaredStatus = 'ready' | 'not_installed' | 'checking';

export interface TailscaleContext {
  installed: boolean;
  active: boolean;
  ip: string | null;
  ipv6: string | null;
  magicDns: string | null;
  nodeName: string | null;
  backendState: string;
  funnelAvailable: boolean;
  funnelRunning: boolean;
  funnelUrl: string | null;
}

export interface SystemContext {
  isDesktop: boolean;
  platform: NodeJS.Platform;
  cloudflaredStatus: CloudflaredStatus;
  tailscale?: TailscaleContext;
}

