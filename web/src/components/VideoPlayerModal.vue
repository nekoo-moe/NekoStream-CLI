<script setup lang="ts">
import { ref, onMounted, onUnmounted, watch } from 'vue'
import { X, ExternalLink } from 'lucide-vue-next'
import Artplayer from 'artplayer'
import Hls from 'hls.js'
import type { StreamInfo } from '../types/anime'

const props = defineProps<{
  stream: StreamInfo | null
  title: string
  episodeTitle: string
}>()

const emit = defineEmits<{
  (e: 'close'): void
}>()

const artContainer = ref<HTMLDivElement | null>(null)
let playerInstance: Artplayer | null = null

function initPlayer() {
  if (!props.stream || !artContainer.value) return

  // If iframe stream, we let the iframe render
  if (props.stream.type === 'iframe') {
    return
  }

  // Destroy previous player instance if any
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
    theme: '#ff5c93', // Neko Pink
    customType: {
      m3u8: (video: HTMLMediaElement, url: string, art: Artplayer) => {
        if (Hls.isSupported()) {
          if (art.hls) art.hls.destroy()
          const hls = new Hls()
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
    class="fixed inset-0 z-50 flex items-center justify-center p-2 sm:p-6 bg-bg/95 backdrop-blur-2xl animate-fade-in"
    @click.self="emit('close')"
  >
    <div
      class="relative w-full max-w-5xl aspect-video rounded-3xl overflow-hidden glass-panel border border-cream/20 shadow-2xl flex flex-col bg-bg"
    >
      <!-- Top Bar Title & Close -->
      <div
        class="absolute top-0 left-0 right-0 z-30 flex items-center justify-between p-4 bg-gradient-to-b from-bg/90 to-transparent pointer-events-auto"
      >
        <div class="space-y-0.5">
          <h2 class="text-base sm:text-lg font-bold text-cream font-sans drop-shadow-md">
            {{ title }}
          </h2>
          <p class="text-xs sm:text-sm text-cream-75 font-mono drop-shadow-sm">
            {{ episodeTitle }}
          </p>
        </div>

        <button
          @click="emit('close')"
          class="p-2.5 rounded-full bg-bg/80 text-cream-75 hover:text-cream hover:bg-bg border border-cream/15 transition-all duration-200"
        >
          <X class="w-5 h-5" />
        </button>
      </div>

      <!-- Video Canvas Area -->
      <div class="relative w-full h-full flex-1">
        <!-- Direct ArtPlayer Container -->
        <div
          v-if="stream.type !== 'iframe'"
          ref="artContainer"
          class="w-full h-full"
        />

        <!-- Protected Iframe Player Container -->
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

