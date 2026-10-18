<script setup lang="ts">
import { ref, onMounted, onUnmounted, watch } from 'vue'
import { X, ArrowLeft, Server, Monitor } from 'lucide-vue-next'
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
    title: `${props.title} - ${props.episodeTitle}`,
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
          if (art.hls) art.hls.destroy()
          const hls = new Hls({
            enableWorker: true,
            lowLatencyMode: true,
          })
          hls.loadSource(url)
          hls.attachMedia(video)
          art.hls = hls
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
})

onUnmounted(() => {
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
    <div class="relative w-full h-full flex flex-col bg-black">
      <!-- Player Top Bar Overlay (Auto-hiding / hover) -->
      <header
        class="absolute top-0 left-0 right-0 z-40 flex items-center justify-between p-4 sm:p-6 bg-gradient-to-b from-black/90 via-black/40 to-transparent transition-opacity duration-300"
      >
        <div class="flex items-center gap-4">
          <button
            @click="emit('close')"
            class="w-10 h-10 rounded-full bg-white/10 hover:bg-white/20 text-white flex items-center justify-center transition-transform hover:scale-105 active:scale-95"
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
              @click="showServerMenu = !showServerMenu"
              class="inline-flex items-center gap-2 px-3.5 py-1.5 rounded-full bg-white/15 hover:bg-white/25 text-white text-xs font-mono font-semibold transition-colors"
            >
              <Server class="w-3.5 h-3.5 text-md-primary" />
              <span>Đổi Server</span>
            </button>

            <!-- Server dropdown -->
            <div
              v-if="showServerMenu"
              class="absolute right-0 mt-2 w-48 rounded-2xl bg-md-surface-container-high border border-white/15 p-2 shadow-2xl flex flex-col gap-1 z-50 backdrop-blur-2xl"
            >
              <button
                v-for="srv in servers"
                :key="srv.name + srv.embedUrl"
                @click="emit('switchServer', srv); showServerMenu = false"
                :class="[
                  'w-full flex items-center justify-between px-3 py-2 rounded-xl text-xs font-mono font-semibold text-left transition-colors',
                  currentServer?.name === srv.name
                    ? 'bg-md-primary text-md-on-primary'
                    : 'text-white hover:bg-white/10'
                ]"
              >
                <span>{{ srv.name }}</span>
                <span class="text-[10px] opacity-75">{{ srv.quality || 'Auto' }}</span>
              </button>
            </div>
          </div>

          <!-- Close Button -->
          <button
            @click="emit('close')"
            class="w-10 h-10 rounded-full bg-white/10 hover:bg-white/20 text-white flex items-center justify-center transition-transform hover:scale-105 active:scale-95"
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

        <!-- Sandboxed Iframe (DU / Abyss Streams) -->
        <iframe
          v-else
          :src="stream.url"
          class="w-full h-full border-0"
          allow="accelerometer; autoplay; clipboard-write; encrypted-media; gyroscope; picture-in-picture; fullscreen"
          allowfullscreen
          sandbox="allow-forms allow-scripts allow-same-origin allow-popups"
        />
      </div>
    </div>
  </div>
</template>
