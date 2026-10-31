/**
 * Watch Party — Frontend Party Client
 *
 * Manages WebSocket connection to the party signaling server,
 * dispatches sync events to the video player, and emits
 * events for the UI (chat, danmaku, reactions, members).
 */

import { reactive } from 'vue'
import type {
  RoomPublicInfo,
  PartyMember,
  ChatMessage,
  DanmakuItem,
  ReactionItem,
  SignalingMessage,
  RoomSettings,
  PartyNavigateData,
  HomeFeedData,
} from '@/types/party'

export interface PartyState {
  isConnected: boolean
  roomId: string | null
  room: RoomPublicInfo | null
  selfMember: PartyMember | null
  members: PartyMember[]
  chatMessages: ChatMessage[]
  speakingPeers: Set<string>
  isVoiceConnected: boolean
  isMuted: boolean
  isDeafened: boolean
  isGuestSession: boolean
}

export const partyState = reactive<PartyState>({
  isConnected: false,
  roomId: null,
  room: null,
  selfMember: null,
  members: [],
  chatMessages: [],
  speakingPeers: new Set<string>(),
  isVoiceConnected: false,
  isMuted: false,
  isDeafened: false,
  isGuestSession:
    typeof window !== 'undefined'
      ? (!Boolean((window as any).desktopApi?.isElectron || /electron/i.test(navigator.userAgent)) &&
          (Boolean(new URLSearchParams(window.location.search).get('party')) ||
            sessionStorage.getItem('neko_guest_mode') === 'true'))
      : false,
})

// ── Drift compensation constants ─────────────────────────────────────────────

const DRIFT_THRESHOLD_SMOOTH = 0.4 // seconds: below this, no adjustment
const DRIFT_THRESHOLD_SEEK = 1.8 // seconds: above this, hard seek
const RATE_FAST = 1.05
const RATE_SLOW = 0.95

export type SyncAction = {
  action: 'play' | 'pause' | 'seek' | 'episode'
  time: number
  timestamp: number
  animeId?: string
  episodeId?: string
}

export type PartyEventMap = {
  sync: (action: SyncAction) => void
  driftAdjust: (rate: number) => void
  chat: (msg: ChatMessage) => void
  danmaku: (item: DanmakuItem) => void
  reaction: (item: ReactionItem) => void
  membersUpdate: (members: PartyMember[]) => void
  settingsUpdate: (settings: RoomSettings) => void
  memberJoined: (member: PartyMember) => void
  memberLeft: (peerId: string) => void
  kicked: (reason?: string) => void
  dissolved: (reason: string) => void
  speakingUpdate: (peerId: string, speaking: boolean) => void
  voiceRelay: (fromPeerId: string, kind: 'offer' | 'answer' | 'ice', payload: unknown) => void
  navigate: (data: PartyNavigateData) => void
  homeFeed: (feed: HomeFeedData) => void
  connected: () => void
  disconnected: () => void
  error: (reason: string) => void
}

type EventListeners = {
  [K in keyof PartyEventMap]: PartyEventMap[K][]
}

export class PartyClient {
  private ws: WebSocket | null = null
  private peerId = ''
  private _roomId = ''
  private _nickname = ''
  private _room: RoomPublicInfo | null = null
  private _selfMember: PartyMember | null = null
  private listeners: EventListeners = {
    sync: [],
    driftAdjust: [],
    chat: [],
    danmaku: [],
    reaction: [],
    membersUpdate: [],
    settingsUpdate: [],
    memberJoined: [],
    memberLeft: [],
    kicked: [],
    dissolved: [],
    speakingUpdate: [],
    voiceRelay: [],
    navigate: [],
    homeFeed: [],
    connected: [],
    disconnected: [],
    error: [],
  }

  // Current player time getter — set by VideoPlayerModal for drift correction
  getPlayerTime: () => number = () => 0

  get roomId() { return this._roomId }
  get nickname() { return this._nickname }
  get room() { return this._room }
  get selfMember() { return this._selfMember }
  get isConnected() { return this.ws?.readyState === WebSocket.OPEN }

  on<K extends keyof PartyEventMap>(event: K, listener: PartyEventMap[K]): this {
    if (!this.listeners[event]) {
      this.listeners[event] = [] as any
    }
    ;(this.listeners[event] as PartyEventMap[K][]).push(listener)
    return this
  }

  off<K extends keyof PartyEventMap>(event: K, listener: PartyEventMap[K]): this {
    const arr = this.listeners[event] as PartyEventMap[K][] | undefined
    if (arr) {
      const idx = arr.indexOf(listener)
      if (idx !== -1) arr.splice(idx, 1)
    }
    return this
  }

  private emit<K extends keyof PartyEventMap>(
    event: K,
    ...args: Parameters<PartyEventMap[K]>
  ): void {
    const list = this.listeners[event] as ((...a: Parameters<PartyEventMap[K]>) => void)[] | undefined
    if (list) {
      for (const fn of list) {
        try {
          fn(...args)
        } catch (err) {
          console.error(`Error in event listener for ${event}:`, err)
        }
      }
    }
  }

  /**
   * Connect to the party WebSocket and join `roomId`.
   * `wsUrl` is derived from window.location (same host, ws: protocol).
   */
  connect(roomId: string, nickname: string, existingPeerId?: string): void {
    if (this.ws) this.disconnect()

    this._roomId = roomId
    this._nickname = nickname
    this.peerId = existingPeerId ?? `peer-${Date.now()}-${Math.random().toString(36).slice(2, 7)}`

    partyState.roomId = roomId

    const proto = window.location.protocol === 'https:' ? 'wss:' : 'ws:'
    const wsUrl = `${proto}//${window.location.host}/ws/party`
    this.ws = new WebSocket(wsUrl)

    this.ws.onopen = () => {
      this.send({ type: 'party_join', roomId, nickname, peerId: this.peerId })
    }

    this.ws.onmessage = (evt) => {
      let msg: SignalingMessage
      try { msg = JSON.parse(evt.data as string) as SignalingMessage }
      catch { return }
      this.handleMessage(msg)
    }

    this.ws.onclose = () => {
      this.emit('disconnected')
      this.ws = null
      partyState.isConnected = false
    }

    this.ws.onerror = () => {
      this.emit('error', 'Kết nối WebSocket thất bại')
      partyState.isConnected = false
    }
  }

  disconnect(): void {
    if (this.ws) {
      this.send({ type: 'party_leave', roomId: this._roomId })
      this.ws.close()
      this.ws = null
    }
    this._room = null
    this._selfMember = null

    partyState.isConnected = false
    partyState.roomId = null
    partyState.room = null
    partyState.selfMember = null
    partyState.members = []
    partyState.speakingPeers.clear()
    partyState.isVoiceConnected = false
  }

  private send(msg: object): void {
    if (this.ws?.readyState === WebSocket.OPEN) {
      this.ws.send(JSON.stringify(msg))
    }
  }

  private handleMessage(msg: SignalingMessage): void {
    switch (msg.type) {
      case 'party_joined':
        this._room = msg.room
        this._selfMember = msg.member
        partyState.isConnected = true
        partyState.roomId = msg.room.id
        partyState.room = msg.room
        partyState.selfMember = msg.member
        partyState.members = [...msg.room.members]
        this.emit('connected')
        this.emit('membersUpdate', msg.room.members)
        if (msg.room.homeFeed) {
          this.emit('homeFeed', msg.room.homeFeed)
        }
        break
      case 'party_join_error':
        partyState.isConnected = false
        this.emit('error', msg.reason)
        this.ws?.close()
        break
      case 'room_member_joined':
        if (this._room) {
          if (!Array.isArray(this._room.members)) {
            this._room.members = []
          }
          this._room.members.push(msg.member)
          partyState.room = this._room
          partyState.members = [...this._room.members]
          this.emit('memberJoined', msg.member)
          this.emit('membersUpdate', this._room.members)
        }
        break
      case 'party_member_left':
        if (this._room) {
          if (!Array.isArray(this._room.members)) {
            this._room.members = []
          }
          this._room.members = this._room.members.filter((m) => m.peerId !== msg.peerId)
          partyState.room = this._room
          partyState.members = [...this._room.members]
          partyState.speakingPeers.delete(msg.peerId)
          this.emit('memberLeft', msg.peerId)
          this.emit('membersUpdate', this._room.members)
        }
        break
      case 'party_kicked':
        partyState.isConnected = false
        partyState.room = null
        partyState.selfMember = null
        partyState.members = []
        partyState.speakingPeers.clear()
        this.emit('kicked', msg.reason)
        this.ws?.close()
        break
      case 'room_dissolved':
        partyState.isConnected = false
        partyState.room = null
        partyState.selfMember = null
        partyState.members = []
        partyState.speakingPeers.clear()
        this.emit('dissolved', msg.reason)
        this.ws?.close()
        break
      case 'sync_action':
        if (this._room && this._room.playback) {
          if (msg.animeId) this._room.playback.animeId = msg.animeId
          if (msg.episodeId) this._room.playback.episodeId = msg.episodeId
          this._room.playback.time = msg.time
          partyState.room = this._room
        }
        this.emit('sync', {
          action: msg.action,
          time: msg.time,
          timestamp: msg.timestamp,
          animeId: msg.animeId,
          episodeId: msg.episodeId,
        })
        break
      case 'party_navigate_broadcast':
        if (this._room && this._room.playback) {
          this._room.playback.animeId = msg.anime.id
          this._room.playback.episodeId = msg.episode?.id || ''
          partyState.room = this._room
        }
        this.emit('navigate', {
          anime: msg.anime,
          episode: msg.episode,
          serverName: msg.serverName,
          payload: msg.payload,
        })
        break
      case 'sync_heartbeat':
        this.applyDriftCorrection(msg.time, msg.playing, msg.rate, msg.timestamp)
        break
      case 'chat_broadcast': {
        const chatItem: ChatMessage = {
          peerId: msg.peerId,
          nickname: msg.nickname,
          text: msg.text,
          videoTime: msg.videoTime,
          ts: msg.ts,
          isSelf: msg.peerId === this.peerId,
        }
        partyState.chatMessages.push(chatItem)
        this.emit('chat', chatItem)
        break
      }
      case 'danmaku_broadcast':
        this.emit('danmaku', {
          id: `dan-${Date.now()}-${Math.random()}`,
          text: msg.text,
          color: msg.color,
          nickname: msg.nickname,
        })
        break
      case 'reaction_broadcast':
        this.emit('reaction', {
          id: `rxn-${Date.now()}-${Math.random()}`,
          emoji: msg.emoji,
          nickname: msg.nickname,
          x: Math.random() * 80 + 10, // 10–90%
        })
        break
      case 'voice_relay':
        this.emit('voiceRelay', msg.fromPeerId, msg.kind, msg.payload)
        break
      case 'voice_speaking_broadcast':
        if (msg.speaking) {
          partyState.speakingPeers.add(msg.peerId)
        } else {
          partyState.speakingPeers.delete(msg.peerId)
        }
        if (this._room) {
          const m = this._room.members.find((x) => x.peerId === msg.peerId)
          if (m) m.speaking = msg.speaking
          partyState.members = [...this._room.members]
        }
        this.emit('speakingUpdate', msg.peerId, msg.speaking)
        break
      case 'room_settings_broadcast':
        if (this._room) {
          this._room.settings = msg.settings
          partyState.room = this._room
        }
        this.emit('settingsUpdate', msg.settings)
        break
      case 'party_home_broadcast':
        if (this._room) {
          this._room.homeFeed = msg.feed
          partyState.room = this._room
        }
        this.emit('homeFeed', msg.feed)
        break
    }
  }

  private applyDriftCorrection(
    hostTime: number,
    playing: boolean,
    _rate: number,
    hostTimestamp: number
  ): void {
    // Estimate current host time accounting for network latency
    const nowMs = Date.now()
    const elapsedSinceHeartbeat = (nowMs - hostTimestamp) / 1000
    const estimatedHostTime = playing ? hostTime + elapsedSinceHeartbeat : hostTime

    const guestTime = this.getPlayerTime()
    const drift = estimatedHostTime - guestTime

    if (!playing) return // don't adjust when paused
    if (Math.abs(drift) < DRIFT_THRESHOLD_SMOOTH) {
      this.emit('driftAdjust', 1.0)
    } else if (Math.abs(drift) < DRIFT_THRESHOLD_SEEK) {
      this.emit('driftAdjust', drift > 0 ? RATE_FAST : RATE_SLOW)
    } else {
      // Large drift — emit sync seek
      this.emit('sync', {
        action: 'seek',
        time: estimatedHostTime,
        timestamp: nowMs,
      })
      this.emit('driftAdjust', 1.0)
    }
  }

  // ── Send helpers ─────────────────────────────────────────────────────────────

  sendNavigate(
    anime: { id: string; title: string; source?: string },
    episode?: { id: string; title?: string },
    serverName?: string,
    payload?: {
      animeDetail?: any
      episodes?: any[]
      server?: any
      stream?: any
    }
  ): void {
    this.send({ type: 'party_navigate', anime, episode, serverName, payload })
  }

  sendHomeSync(feed: any): void {
    this.send({ type: 'party_home_sync', feed })
  }

  sendChat(text: string, videoTime: number): void {
    this.send({ type: 'chat_message', text, videoTime })
  }

  sendDanmaku(text: string, color?: string): void {
    this.send({ type: 'danmaku_message', text, color: color ?? '#ffffff' })
  }

  sendReaction(emoji: string): void {
    this.send({ type: 'reaction', emoji })
  }

  sendSyncPlay(time: number): void {
    this.send({ type: 'sync_play', time, timestamp: Date.now() })
  }

  sendSyncPause(time: number): void {
    this.send({ type: 'sync_pause', time, timestamp: Date.now() })
  }

  sendSyncSeek(time: number): void {
    this.send({ type: 'sync_seek', time, timestamp: Date.now() })
  }

  sendSyncEpisode(animeId: string, episodeId: string, time = 0): void {
    this.send({ type: 'sync_episode', animeId, episodeId, time })
  }

  sendVoiceOffer(targetPeerId: string, sdp: RTCSessionDescriptionInit): void {
    this.send({ type: 'voice_sdp_offer', targetPeerId, sdp })
  }

  sendVoiceAnswer(targetPeerId: string, sdp: RTCSessionDescriptionInit): void {
    this.send({ type: 'voice_sdp_answer', targetPeerId, sdp })
  }

  sendVoiceIce(targetPeerId: string, candidate: RTCIceCandidateInit): void {
    this.send({ type: 'voice_ice_candidate', targetPeerId, candidate })
  }

  sendSpeakingStart(): void {
    this.send({ type: 'voice_speaking_start', peerId: this.peerId })
  }

  sendSpeakingStop(): void {
    this.send({ type: 'voice_speaking_stop', peerId: this.peerId })
  }

  sendSettingsUpdate(patch: Partial<{ allowPeerControl: boolean; locked: boolean }>): void {
    this.send({ type: 'room_settings_update', ...patch })
  }

  kickMember(targetPeerId: string): void {
    this.send({ type: 'party_kick', targetPeerId })
  }
}

// Singleton instance — shared across all Vue components
export const partyClient = new PartyClient()

