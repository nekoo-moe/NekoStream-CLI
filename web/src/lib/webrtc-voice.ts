/**
 * Watch Party — WebRTC Voice Engine
 *
 * Manages a Full Mesh WebRTC audio network:
 *  - Captures local microphone audio
 *  - Exchanges SDP/ICE via the PartyClient signaling relay
 *  - Runs Voice Activity Detection (VAD) via AnalyserNode
 *  - Triggers Audio Ducking callbacks for the video player
 */

import { partyClient, partyState } from './party-client'

const ICE_SERVERS: RTCIceServer[] = [
  { urls: 'stun:stun.l.google.com:19302' },
  { urls: 'stun:stun1.l.google.com:19302' },
]

const VAD_THRESHOLD = 0.015 // RMS energy threshold for voice detection
const VAD_RELEASE_MS = 1200 // ms of silence before "stop speaking"
const DUCK_VOLUME = 0.4 // player volume when someone speaks
const DUCK_RAMP_MS = 150 // volume ramp duration in ms

export class WebRTCVoiceEngine {
  private audioCtx: AudioContext | null = null
  private localStream: MediaStream | null = null
  private peers = new Map<string, RTCPeerConnection>()
  private analyser: AnalyserNode | null = null
  private vadInterval: ReturnType<typeof setInterval> | null = null
  private speakingReleaseTimeout: ReturnType<typeof setTimeout> | null = null
  private isSpeaking = false
  private isMuted = false
  private isDeafened = false
  private signalingSetup = false

  /** Map of peerId -> persistent HTMLAudioElement (keeps audio playing and avoids GC) */
  private remoteAudioElements = new Map<string, HTMLAudioElement>()
  private remoteAudioNodes = new Map<string, GainNode>()

  /** Called with true/false when local user speaking state changes */
  onSpeakingChange: ((speaking: boolean) => void) | null = null
  /** Called with target volume (0–1) when ducking should be applied */
  onDuck: ((targetVolume: number, rampMs: number) => void) | null = null

  constructor() {
    this.setupSignalingHandlers()
  }

  async init(
    onDuck?: (targetVolume: number, rampMs: number) => void,
    onSpeakingChange?: (speaking: boolean) => void
  ): Promise<MediaStream> {
    if (onDuck) this.onDuck = onDuck
    if (onSpeakingChange) this.onSpeakingChange = onSpeakingChange

    if (!this.localStream) {
      this.localStream = await navigator.mediaDevices.getUserMedia({
        audio: { echoCancellation: true, noiseSuppression: true, autoGainControl: true },
        video: false,
      })

      const AudioCtxClass = window.AudioContext || (window as any).webkitAudioContext
      this.audioCtx = new AudioCtxClass()
      if (this.audioCtx.state === 'suspended') {
        await this.audioCtx.resume().catch(console.warn)
      }

      const source = this.audioCtx.createMediaStreamSource(this.localStream)
      this.analyser = this.audioCtx.createAnalyser()
      this.analyser.fftSize = 512
      source.connect(this.analyser)

      this.startVAD()
    } else {
      if (this.audioCtx && this.audioCtx.state === 'suspended') {
        await this.audioCtx.resume().catch(console.warn)
      }
    }

    partyState.isVoiceConnected = true
    partyState.isMuted = this.isMuted
    partyState.isDeafened = this.isDeafened

    // Update existing peer connections with local track
    const localTrack = this.localStream.getAudioTracks()[0]
    if (localTrack) {
      for (const [peerId, pc] of this.peers.entries()) {
        const senders = pc.getSenders()
        const audioSender = senders.find((s) => s.track?.kind === 'audio' || s.track === null)
        if (audioSender) {
          void audioSender.replaceTrack(localTrack).catch(console.warn)
        } else {
          pc.addTrack(localTrack, this.localStream)
          void pc.createOffer()
            .then((offer) => pc.setLocalDescription(offer))
            .then(() => {
              if (pc.localDescription) {
                partyClient.sendVoiceOffer(peerId, pc.localDescription)
              }
            })
            .catch(console.warn)
        }
      }
    }

    // Connect to all existing members in the room
    const members = partyClient.room?.members || []
    for (const m of members) {
      if (m.peerId !== partyClient.selfMember?.peerId && !this.peers.has(m.peerId)) {
        void this.connectPeer(m.peerId, true)
      }
    }

    return this.localStream
  }

  private startVAD(): void {
    if (!this.analyser) return
    const buffer = new Float32Array(this.analyser.fftSize)
    if (this.vadInterval) clearInterval(this.vadInterval)

    this.vadInterval = setInterval(() => {
      if (!this.analyser || this.isMuted) return
      this.analyser.getFloatTimeDomainData(buffer)
      let sum = 0
      for (const v of buffer) sum += v * v
      const rms = Math.sqrt(sum / buffer.length)

      if (rms > VAD_THRESHOLD) {
        if (this.speakingReleaseTimeout) {
          clearTimeout(this.speakingReleaseTimeout)
          this.speakingReleaseTimeout = null
        }
        if (!this.isSpeaking) {
          this.isSpeaking = true
          this.onSpeakingChange?.(true)
          partyClient.sendSpeakingStart()
        }
      } else if (this.isSpeaking) {
        if (!this.speakingReleaseTimeout) {
          this.speakingReleaseTimeout = setTimeout(() => {
            this.isSpeaking = false
            this.speakingReleaseTimeout = null
            this.onSpeakingChange?.(false)
            partyClient.sendSpeakingStop()
          }, VAD_RELEASE_MS)
        }
      }
    }, 80)
  }

  private setupSignalingHandlers(): void {
    if (this.signalingSetup) return
    this.signalingSetup = true

    partyClient.on('voiceRelay', (fromPeerId, kind, payload) => {
      if (kind === 'offer') {
        void this.handleOffer(fromPeerId, payload as RTCSessionDescriptionInit)
      } else if (kind === 'answer') {
        void this.handleAnswer(fromPeerId, payload as RTCSessionDescriptionInit)
      } else if (kind === 'ice') {
        void this.handleIce(fromPeerId, payload as RTCIceCandidateInit)
      }
    })

    partyClient.on('memberJoined', (member) => {
      // Avoid connecting to self
      if (member.peerId === partyClient.selfMember?.peerId) return
      // Deterministic tie-breaker: only one peer initiates offer to prevent glare and invalid state
      const selfId = partyClient.selfMember?.peerId || ''
      const isInitiator = selfId > member.peerId
      if (isInitiator) {
        void this.connectPeer(member.peerId, true)
      } else {
        void this.connectPeer(member.peerId, false)
      }
    })

    partyClient.on('memberLeft', (peerId) => {
      this.disconnectPeer(peerId)
    })

    partyClient.on('speakingUpdate', (_peerId, speaking) => {
      if (speaking) {
        this.onDuck?.(DUCK_VOLUME, DUCK_RAMP_MS)
      } else {
        const anyoneSpeaking = partyClient.room?.members.some(
          (m) => m.speaking && m.peerId !== partyClient.selfMember?.peerId
        ) ?? false
        if (!anyoneSpeaking) {
          this.onDuck?.(1.0, DUCK_RAMP_MS)
        }
      }
    })
  }

  async connectPeer(peerId: string, isInitiator: boolean): Promise<void> {
    if (this.peers.has(peerId)) return

    const turnCfg = partyClient.room?.settings.turnServer
    const iceServers = turnCfg ? [...ICE_SERVERS, turnCfg] : ICE_SERVERS
    const pc = new RTCPeerConnection({ iceServers })
    this.peers.set(peerId, pc)

    // Add local audio track if captured, otherwise add transceiver to allow receiving
    if (this.localStream) {
      for (const track of this.localStream.getTracks()) {
        pc.addTrack(track, this.localStream)
      }
    } else {
      try {
        pc.addTransceiver('audio', { direction: 'recvonly' })
      } catch (err) {
        console.warn('Transceiver add warning:', err)
      }
    }

    // Handle remote incoming audio
    pc.ontrack = (evt) => {
      const remoteStream = evt.streams[0] || new MediaStream([evt.track])
      if (!remoteStream) return

      let audioEl = this.remoteAudioElements.get(peerId)
      if (!audioEl) {
        audioEl = document.createElement('audio')
        audioEl.autoplay = true
        audioEl.style.display = 'none'
        document.body.appendChild(audioEl)
        this.remoteAudioElements.set(peerId, audioEl)
      }
      audioEl.srcObject = remoteStream
      audioEl.muted = this.isDeafened
      audioEl.play().catch((err) => {
        console.warn('[Voice] Autoplay blocked, waiting for user gesture:', err)
      })

      // Route through AudioContext for volume ducking
      if (this.audioCtx) {
        try {
          const src = this.audioCtx.createMediaStreamSource(remoteStream)
          const gain = this.audioCtx.createGain()
          src.connect(gain)
          gain.connect(this.audioCtx.destination)
          this.remoteAudioNodes.set(peerId, gain)
        } catch {
          /* ignore AudioContext routing errors */
        }
      }
    }

    // ICE candidates
    pc.onicecandidate = ({ candidate }) => {
      if (candidate) partyClient.sendVoiceIce(peerId, candidate.toJSON())
    }

    if (isInitiator) {
      try {
        const offer = await pc.createOffer()
        await pc.setLocalDescription(offer)
        partyClient.sendVoiceOffer(peerId, offer)
      } catch (err) {
        console.warn('Create offer error:', err)
      }
    }
  }

  private async handleOffer(fromPeerId: string, sdp: RTCSessionDescriptionInit): Promise<void> {
    let pc = this.peers.get(fromPeerId)
    if (!pc || pc.signalingState === 'closed') {
      await this.connectPeer(fromPeerId, false)
      pc = this.peers.get(fromPeerId)
    }
    if (!pc) return
    try {
      if (pc.signalingState !== 'stable') {
        try {
          await pc.setLocalDescription({ type: 'rollback' })
        } catch {}
      }
      await pc.setRemoteDescription(new RTCSessionDescription(sdp))
      const answer = await pc.createAnswer()
      await pc.setLocalDescription(answer)
      partyClient.sendVoiceAnswer(fromPeerId, answer)
    } catch (err) {
      console.warn('Handle offer error:', err)
    }
  }

  private async handleAnswer(fromPeerId: string, sdp: RTCSessionDescriptionInit): Promise<void> {
    const pc = this.peers.get(fromPeerId)
    if (!pc) return
    // Guard against setting remote answer in invalid state (must be in have-local-offer)
    if (pc.signalingState !== 'have-local-offer') {
      console.warn(`[Voice] Ignoring answer from ${fromPeerId}: signalingState is '${pc.signalingState}' (expected 'have-local-offer')`)
      return
    }
    try {
      await pc.setRemoteDescription(new RTCSessionDescription(sdp))
    } catch (err) {
      console.warn('Handle answer error:', err)
    }
  }

  private async handleIce(fromPeerId: string, candidate: RTCIceCandidateInit): Promise<void> {
    const pc = this.peers.get(fromPeerId)
    if (pc && pc.signalingState !== 'closed' && pc.remoteDescription) {
      try {
        await pc.addIceCandidate(new RTCIceCandidate(candidate))
      } catch (err) {
        console.warn('Handle ICE error:', err)
      }
    }
  }

  disconnectPeer(peerId: string): void {
    this.peers.get(peerId)?.close()
    this.peers.delete(peerId)
    this.remoteAudioNodes.delete(peerId)

    const el = this.remoteAudioElements.get(peerId)
    if (el) {
      el.pause()
      el.srcObject = null
      el.remove()
      this.remoteAudioElements.delete(peerId)
    }
  }

  setMuted(muted: boolean): void {
    this.isMuted = muted
    partyState.isMuted = muted
    this.localStream?.getAudioTracks().forEach((t) => {
      t.enabled = !muted
    })
  }

  setDeafened(deafened: boolean): void {
    this.isDeafened = deafened
    partyState.isDeafened = deafened
    for (const el of this.remoteAudioElements.values()) {
      el.muted = deafened
    }
    for (const gain of this.remoteAudioNodes.values()) {
      gain.gain.value = deafened ? 0 : 1
    }
  }

  destroy(): void {
    if (this.vadInterval) clearInterval(this.vadInterval)
    if (this.speakingReleaseTimeout) clearTimeout(this.speakingReleaseTimeout)
    this.localStream?.getTracks().forEach((t) => t.stop())
    for (const pc of this.peers.values()) pc.close()
    this.peers.clear()
    this.remoteAudioNodes.clear()

    for (const el of this.remoteAudioElements.values()) {
      el.pause()
      el.srcObject = null
      el.remove()
    }
    this.remoteAudioElements.clear()

    if (this.audioCtx) {
      void this.audioCtx.close().catch(console.warn)
      this.audioCtx = null
    }
    this.localStream = null
    this.analyser = null
    partyState.isVoiceConnected = false
  }
}

export const voiceEngine = new WebRTCVoiceEngine()
