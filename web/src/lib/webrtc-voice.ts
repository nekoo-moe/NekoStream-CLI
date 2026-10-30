/**
 * Watch Party — WebRTC Voice Engine
 *
 * Manages a Full Mesh WebRTC audio network:
 *  - Captures local microphone audio
 *  - Exchanges SDP/ICE via the PartyClient signaling relay
 *  - Runs Voice Activity Detection (VAD) via AnalyserNode
 *  - Triggers Audio Ducking callbacks for the video player
 */

import { partyClient } from './party-client'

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

  /** Called with true/false when local user speaking state changes */
  onSpeakingChange: ((speaking: boolean) => void) | null = null
  /** Called with target volume (0–1) when ducking should be applied */
  onDuck: ((targetVolume: number, rampMs: number) => void) | null = null

  private remoteAudioNodes = new Map<string, GainNode>()

  async init(
    onDuck: (targetVolume: number, rampMs: number) => void,
    onSpeakingChange: (speaking: boolean) => void
  ): Promise<MediaStream> {
    this.onDuck = onDuck
    this.onSpeakingChange = onSpeakingChange

    this.localStream = await navigator.mediaDevices.getUserMedia({
      audio: { echoCancellation: true, noiseSuppression: true, autoGainControl: true },
      video: false,
    })

    this.audioCtx = new AudioContext()
    const source = this.audioCtx.createMediaStreamSource(this.localStream)
    this.analyser = this.audioCtx.createAnalyser()
    this.analyser.fftSize = 512
    source.connect(this.analyser)

    this.startVAD()
    this.setupSignalingHandlers()

    return this.localStream
  }

  private startVAD(): void {
    if (!this.analyser) return
    const buffer = new Float32Array(this.analyser.fftSize)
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
      // We are the existing peer — initiate connection to new member
      void this.connectPeer(member.peerId, true)
    })

    partyClient.on('memberLeft', (peerId) => {
      this.disconnectPeer(peerId)
    })

    partyClient.on('speakingUpdate', (_peerId, speaking) => {
      // Any remote peer speaking → duck the player volume
      if (speaking) {
        this.onDuck?.(DUCK_VOLUME, DUCK_RAMP_MS)
      } else {
        // Check if anyone else is still speaking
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

    // Add local audio track
    if (this.localStream) {
      for (const track of this.localStream.getTracks()) {
        pc.addTrack(track, this.localStream)
      }
    }

    // Handle remote audio
    pc.ontrack = (evt) => {
      const remoteStream = evt.streams[0]
      if (!remoteStream || this.isDeafened) return
      const audioEl = new Audio()
      audioEl.srcObject = remoteStream
      audioEl.autoplay = true

      // Route through AudioContext for future volume control
      if (this.audioCtx) {
        const src = this.audioCtx.createMediaStreamSource(remoteStream)
        const gain = this.audioCtx.createGain()
        src.connect(gain)
        gain.connect(this.audioCtx.destination)
        this.remoteAudioNodes.set(peerId, gain)
      }
    }

    // ICE candidates
    pc.onicecandidate = ({ candidate }) => {
      if (candidate) partyClient.sendVoiceIce(peerId, candidate.toJSON())
    }

    if (isInitiator) {
      const offer = await pc.createOffer()
      await pc.setLocalDescription(offer)
      partyClient.sendVoiceOffer(peerId, offer)
    }
  }

  private async handleOffer(fromPeerId: string, sdp: RTCSessionDescriptionInit): Promise<void> {
    await this.connectPeer(fromPeerId, false)
    const pc = this.peers.get(fromPeerId)
    if (!pc) return
    await pc.setRemoteDescription(sdp)
    const answer = await pc.createAnswer()
    await pc.setLocalDescription(answer)
    partyClient.sendVoiceAnswer(fromPeerId, answer)
  }

  private async handleAnswer(fromPeerId: string, sdp: RTCSessionDescriptionInit): Promise<void> {
    const pc = this.peers.get(fromPeerId)
    if (pc) await pc.setRemoteDescription(sdp)
  }

  private async handleIce(fromPeerId: string, candidate: RTCIceCandidateInit): Promise<void> {
    const pc = this.peers.get(fromPeerId)
    if (pc?.remoteDescription) {
      await pc.addIceCandidate(new RTCIceCandidate(candidate))
    }
  }

  disconnectPeer(peerId: string): void {
    this.peers.get(peerId)?.close()
    this.peers.delete(peerId)
    this.remoteAudioNodes.delete(peerId)
  }

  setMuted(muted: boolean): void {
    this.isMuted = muted
    this.localStream?.getAudioTracks().forEach((t) => { t.enabled = !muted })
  }

  setDeafened(deafened: boolean): void {
    this.isDeafened = deafened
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
    this.audioCtx?.close()
    this.audioCtx = null
    this.localStream = null
    this.analyser = null
  }
}

export const voiceEngine = new WebRTCVoiceEngine()

