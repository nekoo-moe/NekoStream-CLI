<script setup lang="ts">
import { ref, computed } from 'vue'
import { X, Play, Sparkles, Film, Server, ChevronRight } from 'lucide-vue-next'
import type { AnimeDetail, Episode, VideoServer } from '../types/anime'

const props = defineProps<{
  detail: AnimeDetail | null
  episodes: Episode[]
  selectedEpisode: Episode | null
  servers: VideoServer[]
  isLoadingServers: boolean
}>()

const emit = defineEmits<{
  (e: 'close'): void
  (e: 'selectEpisode', episode: Episode): void
  (e: 'playServer', server: VideoServer): void
}>()

const episodeSearch = ref('')

const filteredEpisodes = computed(() => {
  if (!episodeSearch.value.trim()) return props.episodes
  const q = episodeSearch.value.toLowerCase()
  return props.episodes.filter(
    (ep) =>
      ep.number.toString().includes(q) ||
      (ep.title && ep.title.toLowerCase().includes(q))
  )
})
</script>

<template>
  <div
    v-if="detail"
    class="fixed inset-0 z-50 flex items-center justify-center p-3 sm:p-6 overflow-y-auto bg-bg/85 backdrop-blur-xl animate-fade-in"
    @click.self="emit('close')"
  >
    <div
      class="relative w-full max-w-4xl rounded-modal glass-panel border border-cream/15 overflow-hidden shadow-2xl my-auto transition-transform duration-300"
    >
      <!-- Close Button -->
      <button
        @click="emit('close')"
        class="absolute top-4 right-4 z-30 p-2.5 rounded-full bg-bg/80 text-cream-75 hover:text-cream hover:bg-bg border border-cream/10 transition-all duration-200"
      >
        <X class="w-5 h-5" />
      </button>

      <!-- Backdrop Banner -->
      <div class="relative w-full h-64 sm:h-80 overflow-hidden bg-bg-3">
        <img
          :src="detail.banner || detail.cover || detail.thumbnail || ''"
          :alt="detail.title"
          class="w-full h-full object-cover"
        />
        <div class="absolute inset-0 bg-gradient-to-t from-bg-2 via-bg-2/50 to-transparent" />
        <div class="absolute inset-0 bg-gradient-to-r from-bg-2 via-transparent to-transparent" />

        <!-- Title & Badges on Banner -->
        <div class="absolute bottom-6 left-6 right-6 space-y-2">
          <div class="flex items-center gap-2 flex-wrap">
            <span
              v-if="detail.rating"
              class="inline-flex items-center gap-1 px-3 py-1 rounded-full text-xs font-bold bg-mint/20 text-mint border border-mint/30 font-mono"
            >
              <Sparkles class="w-3.5 h-3.5" />
              <span>{{ Math.round(detail.rating) }}% Match</span>
            </span>
            <span v-if="detail.year" class="px-2.5 py-1 rounded-full text-xs font-mono bg-cream/10 text-cream-75">
              {{ detail.year }}
            </span>
            <span v-if="detail.status" class="px-2.5 py-1 rounded-full text-xs font-mono bg-sky/20 text-sky">
              {{ detail.status }}
            </span>
          </div>

          <h1 class="text-2xl sm:text-4xl font-extrabold text-cream tracking-tight line-clamp-2 font-sans">
            {{ detail.title }}
          </h1>
        </div>
      </div>

      <!-- Modal Body Content -->
      <div class="p-6 sm:p-8 space-y-8 bg-bg-2">
        <!-- Genres Tags -->
        <div v-if="detail.genres && detail.genres.length > 0" class="flex items-center gap-2 flex-wrap">
          <span
            v-for="g in detail.genres"
            :key="g"
            class="px-3 py-1 rounded-full text-xs font-medium bg-bg-3 text-cream-75 border border-cream/10"
          >
            {{ g }}
          </span>
        </div>

        <!-- Synopsis Description -->
        <p v-if="detail.description" class="text-sm sm:text-base text-cream-75 leading-relaxed font-sans">
          {{ detail.description }}
        </p>

        <!-- Episode Selector Section -->
        <div class="space-y-4">
          <div class="flex items-center justify-between gap-4 flex-wrap">
            <div class="flex items-center gap-2">
              <Film class="w-5 h-5 text-accent" />
              <h3 class="text-lg font-bold text-cream font-sans">
                Danh sách tập ({{ episodes.length }})
              </h3>
            </div>

            <input
              v-if="episodes.length > 12"
              v-model="episodeSearch"
              type="text"
              placeholder="Tìm số tập..."
              class="px-3.5 py-1.5 rounded-full bg-bg-3 border border-cream/10 text-xs text-cream placeholder-cream-50 focus:outline-none focus:border-accent font-mono"
            />
          </div>

          <!-- Episode Pills Grid -->
          <div class="grid grid-cols-4 sm:grid-cols-6 md:grid-cols-8 gap-2.5 max-h-60 overflow-y-auto p-1">
            <button
              v-for="ep in filteredEpisodes"
              :key="ep.id"
              @click="emit('selectEpisode', ep)"
              :class="[
                'py-2.5 px-2 rounded-xl text-xs sm:text-sm font-mono font-semibold transition-all duration-200 hover:scale-105 active:scale-95 border',
                selectedEpisode?.id === ep.id
                  ? 'bg-accent text-bg border-accent shadow-lg shadow-accent/25'
                  : 'bg-bg-3 text-cream-75 hover:text-cream border-cream/10 hover:border-cream/25'
              ]"
            >
              {{ ep.number ? `Tập ${ep.number}` : ep.title || 'Tập' }}
            </button>
          </div>
        </div>

        <!-- Server Selector (When episode is chosen) -->
        <div v-if="selectedEpisode" class="space-y-3 p-4 rounded-2xl bg-bg-3/60 border border-cream/10">
          <div class="flex items-center justify-between">
            <div class="flex items-center gap-2">
              <Server class="w-4 h-4 text-mint" />
              <h4 class="text-sm font-bold text-cream font-sans">
                Chọn server phát cho {{ selectedEpisode.title || `Tập ${selectedEpisode.number}` }}
              </h4>
            </div>
            <span v-if="isLoadingServers" class="text-xs text-cream-50 font-mono animate-pulse">
              Đang tải server...
            </span>
          </div>

          <div v-if="servers.length > 0" class="flex flex-wrap gap-2.5 pt-1">
            <button
              v-for="srv in servers"
              :key="srv.name + srv.embedUrl"
              @click="emit('playServer', srv)"
              class="inline-flex items-center gap-2 px-4 py-2.5 rounded-full bg-accent/20 hover:bg-accent text-accent hover:text-bg text-xs sm:text-sm font-mono font-bold transition-all duration-200 hover:scale-105 shadow-md"
            >
              <Play class="w-3.5 h-3.5 fill-current" />
              <span>{{ srv.name }}</span>
              <span class="text-[10px] opacity-75">[{{ srv.quality || 'Auto' }}]</span>
            </button>
          </div>
          <p v-else-if="!isLoadingServers" class="text-xs text-cream-50 italic">
            Không tìm thấy server phát khả dụng cho tập này.
          </p>
        </div>
      </div>
    </div>
  </div>
</template>

