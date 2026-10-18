<script setup lang="ts">
import { ref, computed, onMounted, onUnmounted, watch } from 'vue'
import { X, ArrowLeft, Server, Monitor, AlertTriangle, ChevronDown } from 'lucide-vue-next'
import Artplayer from 'artplayer'
import Hls from 'hls.js'
import type { StreamInfo, VideoServer } from '../types/anime'

const props = defineProps<{
  stream: StreamInfo | null
  title: string
  episodeTitle: string
  servers?: VideoServer[]
  currentServer?: VideoServer | null
}>()

const emit = defineEmits<{
  (e: 'close'): void
  (e: 'switchServer', server: VideoServer): void
}>()

const artContainer = ref<HTMLDivElement | null>(null)
let playerInstance: Artplayer | null = null
const showServerMenu = ref(false)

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

function handleGlobalMouseMove(e: MouseEvent) {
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

function initPlayer() {
  if (!props.stream || !artContainer.value) return

  if (props.stream.type === 'iframe') {
    return
  }

  if (playerInstance) {
    playerInstance.destroy(false)
    playerInstance = null
  }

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
}

watch(() => props.stream, () => {
  initPlayer()
})

onMounted(() => {
  initPlayer()
  showControls()
  window.addEventListener('mousemove', handleGlobalMouseMove)
})

onUnmounted(() => {
  window.removeEventListener('mousemove', handleGlobalMouseMove)
  if (hideTimer) {
    clearTimeout(hideTimer)
    hideTimer = null
  }
  if (playerInstance) {
    playerInstance.destroy(false)
    playerInstance = null
  }
})
</script>

<template>
  <div
    v-if="stream"
    class="fixed inset-0 z-[60] flex items-center justify-center bg-black/95 backdrop-blur-2xl animate-fade-in select-none"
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
        class="absolute top-2.5 left-1/2 -translate-x-1/2 z-40 w-8 h-8 rounded-full bg-black/40 hover:bg-black/75 text-white/70 hover:text-white border border-white/10 hover:border-white/25 backdrop-blur-md flex items-center justify-center transition-all duration-200 cursor-pointer shadow-elevation-2 hover:scale-110 active:scale-95 group"
        title="Hiện thanh điều khiển"
        aria-label="Hiện thanh điều khiển"
      >
        <ChevronDown class="w-4 h-4 text-white/80 group-hover:text-md-primary animate-bounce transition-colors" />
      </button>

      <!-- Player Top Bar Overlay (Auto-hiding / hover) -->
      <header
        @mouseenter="onHeaderMouseEnter"
        @mouseleave="onHeaderMouseLeave"
        :class="[
          'absolute top-0 left-0 right-0 z-40 flex items-center justify-between p-4 sm:p-6 bg-gradient-to-b from-black/95 via-black/50 to-transparent transition-all duration-300 ease-out',
          isControlsVisible ? 'opacity-100 translate-y-0 pointer-events-auto' : 'opacity-0 -translate-y-6 pointer-events-none'
        ]"
      >
        <div class="flex items-center gap-4">
          <button
            @click="emit('close')"
            class="w-10 h-10 rounded-full bg-white/10 hover:bg-white/20 text-white flex items-center justify-center transition-transform hover:scale-105 active:scale-95 cursor-pointer"
            title="Quay lại"
          >
            <ArrowLeft class="w-5 h-5" />
          </button>

          <div class="space-y-0.5">
            <h2 class="text-base sm:text-lg font-bold text-white font-sans drop-shadow-md">
              {{ title }}
            </h2>
            <p class="text-xs sm:text-sm text-white/70 font-mono drop-shadow-sm flex items-center gap-2">
              <span>{{ episodeTitle }}</span>
              <span v-if="currentServer" class="px-2 py-0.5 rounded-full bg-white/10 text-white/90 text-[10px]">
                {{ currentServer.name }} [{{ currentServer.quality || '1080p' }}]
              </span>
            </p>
          </div>
        </div>

        <!-- Right: Server Quick Switch + Close -->
        <div class="flex items-center gap-3">
          <!-- Server Selector (if multiple servers provided) -->
          <div v-if="servers && servers.length > 1" class="relative">
            <button
              @click.stop="showServerMenu = !showServerMenu"
              class="inline-flex items-center gap-2 px-3.5 py-1.5 rounded-full bg-white/15 hover:bg-white/25 text-white text-xs font-mono font-semibold transition-colors cursor-pointer"
            >
              <Server class="w-3.5 h-3.5 text-md-primary" />
              <span>Đổi Server</span>
            </button>

            <!-- Server dropdown -->
            <div
              v-if="showServerMenu"
              class="absolute right-0 mt-2 w-56 rounded-2xl bg-md-surface-container-high border border-white/15 p-2 shadow-2xl flex flex-col gap-1 z-50 backdrop-blur-2xl"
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
          </div>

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

        <!-- Iframe Player (DU / Abyss Streams) -->
        <iframe
          v-else
          :key="stream.url"
          :src="stream.url"
          class="w-full h-full border-0"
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
      </div>
    </div>
  </div>
</template>
