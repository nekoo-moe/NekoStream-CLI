<script setup lang="ts">
import { ref, computed, onMounted, onUnmounted, watch, nextTick } from 'vue'
import {
  X,
  ArrowLeft,
  Server,
  AlertTriangle,
  ChevronDown,
  ListVideo,
  SkipBack,
  SkipForward,
  Play,
  ExternalLink,
} from 'lucide-vue-next'
import Artplayer from 'artplayer'
import Hls from 'hls.js'
import type { Episode, StreamInfo, VideoServer } from '../types/anime'
import type { PartyMember, ChatMessage, RoomSettings } from '../types/party'
import { partyClient, partyState } from '../lib/party-client'
import { voiceEngine } from '../lib/webrtc-voice'
import CreatePartyDialog from './party/CreatePartyDialog.vue'
import PartySideSheet from './party/PartySideSheet.vue'
import PartyFloatingReactions from './party/PartyFloatingReactions.vue'
import VoiceControlBar from './party/VoiceControlBar.vue'

const props = defineProps<{
  stream: StreamInfo | null
  title: string
  episodeTitle: string
  episodes?: Episode[]
  currentEpisode?: Episode | null
  servers?: VideoServer[]
  currentServer?: VideoServer | null
}>()

const emit = defineEmits<{
  (e: 'close'): void
  (e: 'switchServer', server: VideoServer): void
  (e: 'selectEpisode', episode: Episode): void
}>()

const artContainer = ref<HTMLDivElement | null>(null)
const iframeEl = ref<HTMLIFrameElement | null>(null)
let playerInstance: Artplayer | null = null
const showServerMenu = ref(false)
const showEpisodeDrawer = ref(false)
const episodeListEl = ref<HTMLDivElement | null>(null)

// Watch Party State
const showCreatePartyModal = ref(false)
const showPartySideSheet = ref(false)
const partyMembers = computed(() => partyState.members)
const partyChatMessages = computed(() => partyState.chatMessages)
const partySettings = ref<RoomSettings>({ allowPeerControl: false, locked: false })
const unreadChatCount = ref(0)
const voiceConnected = computed(() => partyState.isVoiceConnected)
const floatingReactionsRef = ref<any>(null)
let isApplyingRemoteSync = false
const currentVideoTime = ref(0)

const isPartyActive = computed(() => partyState.isConnected && !!partyState.room)
const canControlPlayback = computed(() => {
  if (!isPartyActive.value) return true
  if (partyState.selfMember?.isHost) return true
  return partySettings.value.allowPeerControl
})

// Top Controls Auto-hiding Logic
const isControlsVisible = ref(true)
let hideTimer: ReturnType<typeof setTimeout> | null = null

function showControls() {
  isControlsVisible.value = true
  if (hideTimer) clearTimeout(hideTimer)
  if (showServerMenu.value) return
  hideTimer = setTimeout(() => {
    isControlsVisible.value = false
  }, 4500)
}

function onMouseMove() {
  showControls()
}

function attachGlobalListeners() {
  window.addEventListener('mousemove', handleGlobalMouseMove)
  window.addEventListener('keydown', handleKeyDown)
}

function detachGlobalListeners() {
  window.removeEventListener('mousemove', handleGlobalMouseMove)
  window.removeEventListener('keydown', handleKeyDown)
}

function handleGlobalMouseMove(e: MouseEvent) {
  if (!props.stream) return
  if (e.clientY <= 90) {
    showControls()
  }
}

function onHeaderMouseEnter() {
  if (hideTimer) clearTimeout(hideTimer)
  isControlsVisible.value = true
}

function onHeaderMouseLeave() {
  if (!showServerMenu.value) {
    showControls()
  }
}

watch(showServerMenu, (open) => {
  if (open) {
    if (hideTimer) clearTimeout(hideTimer)
    isControlsVisible.value = true
  } else {
    showControls()
  }
})

const isDUServer = computed(() => {
  return props.currentServer?.name.includes('DU') || false
})

const hdxServer = computed(() => {
  return props.servers?.find((s) => s.name.includes('HDX') || s.name.includes('HYDRAX') || s.name.includes('ABYSS'))
})

// ── Episode navigation ─────────────────────────────────────────────────────

const episodeIndex = computed(() => {
  if (!props.episodes || !props.currentEpisode) return -1
  return props.episodes.findIndex((ep) => ep.id === props.currentEpisode!.id)
})

const hasPrev = computed(() => episodeIndex.value > 0)
const hasNext = computed(() => props.episodes && episodeIndex.value >= 0 && episodeIndex.value < props.episodes.length - 1)

const nextEpisode = computed(() => {
  if (!props.episodes || !hasNext.value) return null
  return props.episodes[episodeIndex.value + 1]
})

function goPrevEpisode() {
  if (!hasPrev.value || !props.episodes) return
  cancelAutoNext()
  emit('selectEpisode', props.episodes[episodeIndex.value - 1])
}

function goNextEpisode() {
  if (!nextEpisode.value) return
  cancelAutoNext()
  emit('selectEpisode', nextEpisode.value)
}

// ── Autoplay next episode countdown ────────────────────────────────────────

const AUTO_NEXT_SECONDS = 10
const autoNextCountdown = ref<number | null>(null)
let autoNextTimer: ReturnType<typeof setInterval> | null = null

function beginAutoNextCountdown() {
  if (!nextEpisode.value) return
  cancelAutoNext()
  autoNextCountdown.value = AUTO_NEXT_SECONDS
  autoNextTimer = setInterval(() => {
    if (autoNextCountdown.value === null) {
      cancelAutoNext()
      return
    }
    autoNextCountdown.value -= 1
    if (autoNextCountdown.value <= 0) {
      const target = nextEpisode.value
      cancelAutoNext()
      if (target) emit('selectEpisode', target)
    }
  }, 1000)
}

function cancelAutoNext() {
  if (autoNextTimer) {
    clearInterval(autoNextTimer)
    autoNextTimer = null
  }
  autoNextCountdown.value = null
}

// ── Player init ────────────────────────────────────────────────────────────

function destroyPlayer() {
  if (playerInstance) {
    try {
      playerInstance.pause()
      playerInstance.destroy(false)
    } catch (err) {
      console.warn('Error destroying Artplayer instance:', err)
    }
    playerInstance = null
  }
}

function initPlayer() {
  if (!props.stream || !artContainer.value) return

  if (props.stream.type === 'iframe') {
    return
  }

  destroyPlayer()

  playerInstance = new Artplayer({
    container: artContainer.value,
    url: props.stream.url,
    type: props.stream.type === 'hls' || props.stream.url.includes('.m3u8') ? 'm3u8' : 'mp4',
    autoplay: true,
    autoSize: true,
    autoMini: true,
    fullscreen: true,
    fullscreenWeb: true,
    setting: true,
    pip: true,
    playbackRate: true,
    aspectRatio: true,
    hotkey: true,
    theme: '#ff5c93', // MD3 Neko Primary
    customType: {
      m3u8: (video: HTMLMediaElement, url: string, art: Artplayer) => {
        if (Hls.isSupported()) {
          const artHls = art as Artplayer & { hls?: Hls }
          if (artHls.hls) artHls.hls.destroy()
          const hls = new Hls({
            enableWorker: true,
            lowLatencyMode: true,
          })
          hls.loadSource(url)
          hls.attachMedia(video)
          artHls.hls = hls
          art.on('destroy', () => hls.destroy())
        } else if (video.canPlayType('application/vnd.apple.mpegurl')) {
          video.src = url
        } else {
          art.notice.show = 'Trình duyệt không hỗ trợ HLS stream'
        }
      },
    },
  })

  playerInstance.on('ended', () => {
    if (nextEpisode.value) beginAutoNextCountdown()
  })
}

watch(
  () => props.stream,
  async (newStream) => {
    if (newStream) {
      cancelAutoNext()
      attachGlobalListeners()
      showControls()
      await nextTick()
      initPlayer()
    } else {
      cancelAutoNext()
      detachGlobalListeners()
      if (hideTimer) {
        clearTimeout(hideTimer)
        hideTimer = null
      }
      showServerMenu.value = false
      showEpisodeDrawer.value = false
      if (iframeEl.value) {
        iframeEl.value.src = 'about:blank'
      }
      destroyPlayer()
    }
  }
)

watch(showEpisodeDrawer, async (open) => {
  if (open) {
    showControls()
    await nextTick()
    const active = episodeListEl.value?.querySelector('[data-active="true"]')
    active?.scrollIntoView({ block: 'center' })
  }
})

function handleKeyDown(e: KeyboardEvent) {
  if (!props.stream) return
  // Only when Artplayer has not already consumed the key.
  if ((e.target as HTMLElement)?.tagName === 'INPUT') return
  if (e.key.toLowerCase() === 'n') {
    goNextEpisode()
  } else if (e.key.toLowerCase() === 'p') {
    goPrevEpisode()
  } else if (e.key.toLowerCase() === 'e') {
    showEpisodeDrawer.value = !showEpisodeDrawer.value
  }
}

function episodeLabel(ep: Episode): string {
  return ep.title || `Tập ${ep.number}`
}

function openProviderTab() {
  if (props.stream?.url) window.open(props.stream.url, '_blank', 'noopener')
}

async function handlePartyJoined() {
  try {
    await voiceEngine.init(
      (targetVol) => {
        if (playerInstance) {
          playerInstance.volume = targetVol
        }
      },
      (speaking) => {
        partyClient.sendVoiceSpeaking(speaking)
      }
    )
  } catch (err) {
    console.warn('Microphone permission not granted or voice init failed:', err)
  }
}

function leavePartyRoom() {
  partyClient.disconnect()
  voiceEngine.destroy()
  showPartySideSheet.value = false
}

const isDesktopApp = computed(() => {
  if (typeof window === 'undefined') return false
  return Boolean((window as any).desktopApi?.isElectron || /electron/i.test(navigator.userAgent))
})

function getEmbedUrl(url: string, referer?: string): string {
  if (!url) return ''
  // On desktop Electron app, direct embed URLs run isolated in their own subframe process
  // with Electron session.webRequest providing Referer/Origin headers natively
  if (isDesktopApp.value && /^https?:\/\//i.test(url)) {
    return url
  }
  if (url.startsWith('/api/embed')) return url
  const params = new URLSearchParams()
  params.set('url', url)
  // Extract slug from embed URL so Abyss / Hydrax players can retrieve it via window.location.search (?v=...)
  const slugMatch = url.match(/\/([a-zA-Z0-9_-]{7,17})(?:[?#]|$)/)
  if (slugMatch && slugMatch[1]) {
    params.set('v', slugMatch[1])
  }
  if (referer) {
    params.set('referer', referer)
  }
  return `/api/embed?${params.toString()}`
}

onMounted(() => {
  if (props.stream) {
    attachGlobalListeners()
    showControls()
    initPlayer()
  }
})

onUnmounted(() => {
  detachGlobalListeners()
  window.removeEventListener('mousemove', handleGlobalMouseMove)
  window.removeEventListener('keydown', handleKeyDown)
  cancelAutoNext()
  if (hideTimer) {
    clearTimeout(hideTimer)
    hideTimer = null
  }
  destroyPlayer()
})
</script>

<template>
  <Transition name="md3-player-modal">
    <div
      v-if="stream"
      class="fixed inset-0 z-[60] flex items-center justify-center bg-black/95 backdrop-blur-2xl select-none"
    >
      <div
        class="relative w-full h-full flex flex-col bg-black overflow-hidden"
        @mousemove="onMouseMove"
        @click="showControls"
      >
        <!-- Top Hover Trigger Strip: captures cursor near top even when mouse is over iframe -->
        <div
          class="absolute top-0 left-0 right-0 h-20 z-30 pointer-events-auto cursor-default"
          @mouseenter="showControls"
          @mousemove="showControls"
        />

        <!-- Floating reveal chevron arrow when controls are hidden -->
        <button
          v-if="!isControlsVisible"
          @mouseenter="showControls"
          @click.stop="showControls"
          class="absolute top-2 left-1/2 -translate-x-1/2 z-40 p-1 text-white/80 hover:text-white transition-all duration-200 cursor-pointer hover:scale-125 active:scale-95 group focus:outline-none"
          title="Hiện thanh điều khiển"
          aria-label="Hiện thanh điều khiển"
        >
          <ChevronDown class="w-7 h-7 text-white/90 group-hover:text-md-primary drop-shadow-[0_2px_5px_rgba(0,0,0,0.9)] animate-bounce transition-colors" />
        </button>

        <!-- Player Top Bar Overlay (Auto-hiding / hover) -->
        <header
          @mouseenter="onHeaderMouseEnter"
          @mouseleave="onHeaderMouseLeave"
          :class="[
            'absolute top-0 left-0 right-0 z-40 flex items-center justify-between p-3 sm:p-6 pt-[calc(0.75rem+env(safe-area-inset-top,0px))] sm:pt-[calc(1.5rem+env(safe-area-inset-top,0px))] bg-gradient-to-b from-black/95 via-black/50 to-transparent transition-[transform,opacity] will-change-transform',
            isControlsVisible
              ? 'opacity-100 translate-y-0 pointer-events-auto duration-300 ease-md-emphasized-decelerate'
              : 'opacity-0 -translate-y-6 pointer-events-none duration-200 ease-md-emphasized-accelerate'
          ]"
        >
        <div class="flex items-center gap-4 min-w-0">
          <button
            @click="emit('close')"
            class="w-10 h-10 rounded-full bg-white/10 hover:bg-white/20 text-white flex items-center justify-center transition-transform hover:scale-105 active:scale-95 cursor-pointer"
            title="Quay lại"
          >
            <ArrowLeft class="w-5 h-5" />
          </button>

          <div class="space-y-0.5 min-w-0">
            <h2 class="text-base sm:text-lg font-bold text-white font-sans drop-shadow-md truncate">
              {{ title }}
            </h2>
            <p class="text-xs sm:text-sm text-white/70 font-mono drop-shadow-sm flex items-center gap-2">
              <span class="truncate">{{ episodeTitle }}</span>
              <span v-if="currentServer" class="px-2 py-0.5 rounded-full bg-white/10 text-white/90 text-[10px] shrink-0">
                {{ currentServer.name }} [{{ currentServer.quality || '1080p' }}]
              </span>
            </p>
          </div>
        </div>

        <!-- Right: Episode nav + Server switch + Episode list + Close -->
        <div class="flex items-center gap-2 sm:gap-3">
          <!-- Prev / Next episode (M3 icon buttons) -->
          <div
            v-if="episodes && episodes.length > 1"
            class="flex items-center gap-1.5 px-1.5 py-1.5 rounded-full bg-white/10"
          >
            <button
              :disabled="!hasPrev"
              @click="goPrevEpisode"
              class="w-8 h-8 rounded-full hover:bg-white/20 disabled:opacity-30 disabled:pointer-events-none text-white flex items-center justify-center transition-all hover:scale-105 active:scale-95 cursor-pointer"
              :title="hasPrev ? 'Tập trước (P)' : 'Đã là tập đầu'"
            >
              <SkipBack class="w-4 h-4" />
            </button>
            <span class="text-[11px] font-mono text-white/80 tabular-nums px-0.5">
              {{ episodeIndex + 1 }}/{{ episodes.length }}
            </span>
            <button
              :disabled="!hasNext"
              @click="goNextEpisode"
              class="w-8 h-8 rounded-full hover:bg-white/20 disabled:opacity-30 disabled:pointer-events-none text-white flex items-center justify-center transition-all hover:scale-105 active:scale-95 cursor-pointer"
              :title="hasNext ? 'Tập tiếp theo (N)' : 'Đã là tập cuối'"
            >
              <SkipForward class="w-4 h-4" />
            </button>
          </div>

          <!-- Watch Party Button & Badge (Desktop Only) -->
          <button
            v-if="isDesktopApp"
            @click="isPartyActive ? (showPartySideSheet = !showPartySideSheet) : (showCreatePartyModal = true)"
            :class="[
              'flex items-center gap-1.5 px-3 py-2 rounded-full transition-all hover:scale-105 active:scale-95 cursor-pointer text-xs font-medium',
              isPartyActive
                ? 'bg-md-primary text-md-on-primary shadow-lg shadow-md-primary/20'
                : 'bg-white/10 hover:bg-white/20 text-white'
            ]"
            :title="isPartyActive ? 'Xem thông tin phòng xem chung' : 'Tạo phòng xem chung (Watch Party)'"
          >
            <span class="material-symbols-rounded text-base">groups</span>
            <span class="hidden sm:inline">{{ isPartyActive ? 'Xem chung' : 'Tạo phòng' }}</span>
            <span
              v-if="isPartyActive"
              class="px-1.5 py-0.2 rounded-full bg-white/20 text-[10px] font-bold"
            >
              {{ partyMembers.length }}
            </span>
          </button>

          <!-- Episode drawer toggle -->
          <button
            v-if="episodes && episodes.length > 0"
            @click="showEpisodeDrawer = !showEpisodeDrawer"
            :class="[
              'w-10 h-10 rounded-full flex items-center justify-center transition-all hover:scale-105 active:scale-95 cursor-pointer',
              showEpisodeDrawer ? 'bg-md-primary text-md-on-primary' : 'bg-white/10 hover:bg-white/20 text-white'
            ]"
            title="Danh sách tập (E)"
          >
            <ListVideo class="w-5 h-5" />
          </button>

          <!-- Server Selector (if multiple servers provided) -->
          <div v-if="servers && servers.length > 1" class="relative">
            <button
              @click.stop="showServerMenu = !showServerMenu"
              class="inline-flex items-center gap-2 px-3.5 py-2 rounded-full bg-white/15 hover:bg-white/25 text-white text-xs font-mono font-semibold transition-colors cursor-pointer"
            >
              <Server class="w-3.5 h-3.5 text-md-primary" />
              <span>Đổi Server</span>
            </button>

            <!-- Server dropdown -->
            <Transition name="md3-menu">
              <div
                v-if="showServerMenu"
                class="absolute right-0 mt-2 w-56 rounded-2xl bg-md-surface-container-high border border-white/15 p-2 shadow-2xl flex flex-col gap-1 z-50 backdrop-blur-2xl origin-top-right"
              >
                <button
                  v-for="srv in servers"
                  :key="srv.name + srv.embedUrl"
                  @click="emit('switchServer', srv); showServerMenu = false"
                  :class="[
                    'w-full flex items-center justify-between px-3 py-2 rounded-xl text-xs font-mono font-semibold text-left transition-colors cursor-pointer',
                    currentServer?.name === srv.name
                      ? 'bg-md-primary text-md-on-primary'
                      : 'text-white hover:bg-white/10'
                  ]"
                >
                  <span class="line-clamp-1 mr-2">{{ srv.name }}</span>
                  <span class="text-[10px] opacity-75 shrink-0">{{ srv.quality || 'Auto' }}</span>
                </button>
              </div>
            </Transition>
          </div>

          <!-- Open raw stream in new tab (escape hatch for stubborn iframe pages) -->
          <button
            v-if="stream?.type === 'iframe'"
            @click="openProviderTab"
            class="w-10 h-10 rounded-full bg-white/10 hover:bg-white/20 text-white flex items-center justify-center transition-transform hover:scale-105 active:scale-95 cursor-pointer"
            title="Mở tab gốc của server này"
          >
            <ExternalLink class="w-5 h-5" />
          </button>

          <!-- Close Button -->
          <button
            @click="emit('close')"
            class="w-10 h-10 rounded-full bg-white/10 hover:bg-white/20 text-white flex items-center justify-center transition-transform hover:scale-105 active:scale-95 cursor-pointer"
          >
            <X class="w-5 h-5" />
          </button>
        </div>
      </header>

      <!-- Video Viewport -->
      <div class="relative w-full h-full flex-1 flex items-center justify-center bg-black">
        <!-- Direct ArtPlayer Container -->
        <div
          v-if="stream.type !== 'iframe'"
          ref="artContainer"
          class="w-full h-full"
        />

        <!-- Iframe Player (DU / Abyss Streams with Anti-Ad Shield & Sandbox) -->
        <iframe
          v-else-if="stream"
          ref="iframeEl"
          :key="stream.url"
          :src="getEmbedUrl(stream.url, stream.headers?.Referer)"
          class="w-full h-full border-0"
          sandbox="allow-scripts allow-same-origin allow-forms allow-presentation"
          allow="accelerometer; autoplay; clipboard-write; encrypted-media; gyroscope; picture-in-picture; fullscreen"
          allowfullscreen
        />

        <!-- Friendly Advisory Notice when DU server is active and HDX server is available -->
        <div
          v-if="isDUServer && hdxServer"
          :class="[
            'absolute bottom-6 left-1/2 -translate-x-1/2 z-40 max-w-lg w-[90%] px-4 py-2.5 rounded-2xl bg-md-surface-container-high/95 border border-amber-500/40 text-xs text-amber-200 shadow-elevation-4 backdrop-blur-xl flex items-center justify-between gap-3 transition-all duration-300',
            isControlsVisible ? 'opacity-100 translate-y-0' : 'opacity-0 translate-y-4 pointer-events-none'
          ]"
        >
          <div class="flex items-center gap-2">
            <AlertTriangle class="w-4 h-4 text-amber-400 shrink-0" />
            <span>Máy chủ DU có thể chứa banner bên thứ 3. Khuyên bạn nên đổi sang HDX.</span>
          </div>
          <button
            @click="emit('switchServer', hdxServer)"
            class="px-3 py-1 rounded-xl bg-amber-500 hover:bg-amber-400 text-black font-bold font-mono transition-transform hover:scale-105 active:scale-95 cursor-pointer whitespace-nowrap"
          >
            Đổi sang HDX
          </button>
        </div>

        <!-- Watch Party Overlays (Desktop Only) -->
        <template v-if="isDesktopApp">
          <!-- Floating Danmaku and Reactions Overlay -->
          <PartyFloatingReactions
            ref="floatingReactionsRef"
            :show-reactions-bar="isPartyActive"
          />

          <!-- Voice Control Floating Pill (Bottom Left) -->
          <div
            v-if="isPartyActive"
            class="absolute bottom-6 left-6 z-40 transition-all duration-300"
            :class="isControlsVisible ? 'opacity-100 translate-y-0' : 'opacity-0 translate-y-4 pointer-events-none'"
          >
            <VoiceControlBar
              :members="partyMembers"
              :voice-connected="voiceConnected"
              :unread-count="unreadChatCount"
              @toggle-chat="showPartySideSheet = !showPartySideSheet; unreadChatCount = 0"
            />
          </div>

          <!-- Party Side Sheet (Left Docked Drawer) -->
          <PartySideSheet
            :is-open="showPartySideSheet"
            :members="partyMembers"
            :chat-messages="partyChatMessages"
            :settings="partySettings"
            :current-video-time="currentVideoTime"
            @close="showPartySideSheet = false"
            @seek-to="(time) => { if (playerInstance) playerInstance.currentTime = time }"
            @share="showCreatePartyModal = true"
            @leave="leavePartyRoom"
          />

          <!-- Create / Share Party Dialog -->
          <CreatePartyDialog
            v-model="showCreatePartyModal"
            :anime-id="props.currentEpisode?.id"
            :episode-id="props.currentEpisode?.id"
            @joined="handlePartyJoined"
          />
        </template>

        <!-- Autoplay Next Episode Countdown (Netflix style) -->
        <Transition name="auto-next">
          <div
            v-if="autoNextCountdown !== null && nextEpisode"
            class="absolute bottom-[calc(1rem+env(safe-area-inset-bottom,0px))] sm:bottom-8 right-4 sm:right-8 z-50 w-80 max-w-[90%] rounded-3xl bg-md-surface-container-high/95 border border-md-outline-variant/50 shadow-elevation-5 backdrop-blur-xl overflow-hidden"
          >
            <div class="px-5 pt-4 pb-3">
              <p class="text-[11px] font-mono font-bold uppercase tracking-wider text-md-on-surface-variant">
                Tập tiếp theo sau {{ autoNextCountdown }}s
              </p>
              <p class="text-sm font-bold text-md-on-surface font-sans mt-1 line-clamp-1">
                {{ episodeLabel(nextEpisode) }}
              </p>
            </div>
            <div class="flex items-center gap-2 px-3 pb-3">
              <button
                @click="nextEpisode && emit('selectEpisode', nextEpisode)"
                class="flex-1 inline-flex items-center justify-center gap-2 px-4 py-2.5 rounded-full bg-md-primary text-md-on-primary text-xs font-bold transition-transform hover:scale-[1.02] active:scale-95 cursor-pointer"
              >
                <Play class="w-3.5 h-3.5 fill-current" />
                <span>Xem ngay</span>
              </button>
              <button
                @click="cancelAutoNext"
                class="px-4 py-2.5 rounded-full bg-md-surface-container-highest text-md-on-surface-variant hover:text-md-on-surface text-xs font-bold transition-colors cursor-pointer"
              >
                Hủy
              </button>
            </div>
            <!-- Countdown progress bar -->
            <div class="h-1 bg-md-surface-container-highest overflow-hidden">
              <div
                class="h-full w-full bg-md-primary origin-left transition-transform duration-1000 ease-linear"
                :style="{ transform: `scaleX(${autoNextCountdown / 10})` }"
              />
            </div>
          </div>
        </Transition>
      </div>

      <!-- Episode Drawer (right side sheet, M3) -->
      <Transition name="drawer">
        <aside
          v-if="showEpisodeDrawer && episodes"
          class="absolute top-0 right-0 bottom-0 z-50 w-80 max-w-[85vw] bg-md-surface-container/95 backdrop-blur-2xl border-l border-md-outline-variant/40 flex flex-col shadow-elevation-5 pt-[env(safe-area-inset-top,0px)] pb-[env(safe-area-inset-bottom,0px)]"
          @mouseenter="onHeaderMouseEnter"
        >
          <div class="flex items-center justify-between px-5 py-4 border-b border-md-outline-variant/30">
            <div>
              <h3 class="text-sm font-bold text-md-on-surface font-sans">Danh sách tập</h3>
              <p class="text-[11px] font-mono text-md-on-surface-variant mt-0.5">{{ episodes.length }} tập khả dụng</p>
            </div>
            <button
              @click="showEpisodeDrawer = false"
              class="w-8 h-8 rounded-full bg-md-surface-container-highest hover:bg-rose/20 hover:text-rose text-md-on-surface flex items-center justify-center transition-all cursor-pointer"
              title="Đóng"
            >
              <X class="w-4 h-4" />
            </button>
          </div>

          <div ref="episodeListEl" class="flex-1 overflow-y-auto p-2.5 space-y-1.5 custom-scrollbar">
            <button
              v-for="ep in episodes"
              :key="ep.id"
              :data-active="currentEpisode?.id === ep.id"
              @click="emit('selectEpisode', ep)"
              :class="[
                'w-full flex items-center gap-3 px-3.5 py-2.5 rounded-2xl text-left transition-all duration-200 cursor-pointer border',
                currentEpisode?.id === ep.id
                  ? 'bg-md-primary text-md-on-primary border-md-primary shadow-elevation-2'
                  : 'bg-md-surface-container-high/60 text-md-on-surface hover:bg-md-surface-container-highest border-transparent'
              ]"
            >
              <span
                :class="[
                  'w-8 h-8 rounded-full flex items-center justify-center text-xs font-mono font-bold shrink-0',
                  currentEpisode?.id === ep.id
                    ? 'bg-md-on-primary/20'
                    : 'bg-md-surface-container-highest text-md-on-surface-variant'
                ]"
              >
                {{ ep.number || '•' }}
              </span>
              <span class="text-xs sm:text-sm font-semibold line-clamp-1">{{ episodeLabel(ep) }}</span>
            </button>
          </div>
        </aside>
      </Transition>
    </div>
  </div>
  </Transition>
</template>

<style scoped>
/* Autoplay-next card: MD3 enter/exit */
.auto-next-enter-active {
  transition: transform 400ms cubic-bezier(0.05, 0.7, 0.1, 1),
              opacity 400ms cubic-bezier(0.05, 0.7, 0.1, 1);
  will-change: transform, opacity;
}
.auto-next-leave-active {
  transition: transform 200ms cubic-bezier(0.3, 0, 0.8, 0.15),
              opacity 200ms cubic-bezier(0.3, 0, 0.8, 0.15);
  will-change: transform, opacity;
}
.auto-next-enter-from,
.auto-next-leave-to {
  opacity: 0;
  transform: translateY(24px) scale(0.96);
}

/* Side sheet: shared-axis X slide (MD3 side sheet spec) */
.drawer-enter-active {
  transition: transform 400ms cubic-bezier(0.05, 0.7, 0.1, 1);
  will-change: transform;
}
.drawer-leave-active {
  transition: transform 200ms cubic-bezier(0.3, 0, 0.8, 0.15);
  will-change: transform;
}
.drawer-enter-from,
.drawer-leave-to {
  transform: translateX(100%);
}

@media (prefers-reduced-motion: reduce) {
  .auto-next-enter-active,
  .auto-next-leave-active {
    transition: opacity 150ms linear !important;
    transform: none !important;
  }
  .auto-next-enter-from,
  .auto-next-leave-to {
    transform: none !important;
    opacity: 0 !important;
  }
  .drawer-enter-active,
  .drawer-leave-active {
    transition-duration: 0.01ms !important;
    transform: none !important;
  }
  .drawer-enter-from,
  .drawer-leave-to {
    transform: none !important;
  }
}
</style>
