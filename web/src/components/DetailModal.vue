<script setup lang="ts">
import { ref, computed, onMounted, onUnmounted } from 'vue'
import { X, Play, Star, ChevronLeft, ChevronRight } from 'lucide-vue-next'
import type { AnimeDetail, Episode, VideoServer } from '../types/anime'

const props = defineProps<{
  detail: AnimeDetail | null
  episodes: Episode[]
  selectedEpisode: Episode | null
  servers: VideoServer[]
  isLoadingServers: boolean
  isLoading?: boolean
}>()

const emit = defineEmits<{
  (e: 'close'): void
  (e: 'selectEpisode', episode: Episode): void
  (e: 'playServer', server: VideoServer): void
}>()

const episodeSearch = ref('')
const activeDetailTab = ref<'episodes' | 'servers'>('episodes')

const filteredEpisodes = computed(() => {
  if (!episodeSearch.value.trim()) return props.episodes
  const q = episodeSearch.value.toLowerCase()
  return props.episodes.filter(
    (ep) =>
      ep.number.toString().includes(q) ||
      (ep.title && ep.title.toLowerCase().includes(q))
  )
})

function cleanText(text?: string): string {
  if (!text) return ''
  return text
    .replace(/<br\s*\/?>/gi, ' ')
    .replace(/<\/p>/gi, ' ')
    .replace(/<[^>]+>/g, '')
    .replace(/&quot;/g, '"')
    .replace(/&#039;/g, "'")
    .replace(/&apos;/g, "'")
    .replace(/&amp;/g, '&')
    .replace(/&lt;/g, '<')
    .replace(/&gt;/g, '>')
    .replace(/&nbsp;/g, ' ')
    .replace(/\s+/g, ' ')
    .trim()
}

const cleanedDescription = computed(() => {
  const raw = cleanText(props.detail?.description)
  if (/kanefusa|fansub|webdescription|vua hải tặc đảo hải tặc|hoạt hình trung quốc/i.test(raw)) {
    return ''
  }
  return raw
})

const formattedRating = computed(() => {
  const r = props.detail?.rating
  if (!r) return undefined
  const val = r > 10 ? r / 10 : r
  return val.toFixed(1)
})

function handleKeyDown(e: KeyboardEvent) {
  if (e.key === 'Escape' && props.detail) {
    emit('close')
  }
}

onMounted(() => {
  window.addEventListener('keydown', handleKeyDown)
})

onUnmounted(() => {
  window.removeEventListener('keydown', handleKeyDown)
})
</script>

<template>
  <Transition name="md3-dialog">
    <div
      v-if="detail"
      class="fixed inset-0 z-50 flex items-end sm:items-center justify-center p-0 sm:p-6 overflow-y-auto bg-md-surface/85 backdrop-blur-2xl select-none"
      @click.self="emit('close')"
    >
      <div
        @click.stop
        class="relative w-full max-w-5xl rounded-t-3xl sm:rounded-modal bg-md-surface-container border-t sm:border border-md-outline-variant/30 overflow-hidden shadow-elevation-5 sm:my-auto max-h-[95vh] sm:max-h-[92vh] overflow-y-auto custom-scrollbar md3-dialog-surface"
      >
      <!-- Sticky Top Navigation Strip -->
      <div class="sticky top-0 z-40 px-4 sm:px-6 py-3 pt-[calc(0.75rem+env(safe-area-inset-top,0px))] sm:pt-3.5 flex items-center justify-between bg-md-surface-container/95 backdrop-blur-xl border-b border-md-outline-variant/30">
        <!-- Back Button -->
        <button
          @click="emit('close')"
          class="inline-flex items-center gap-2 px-4 py-2 rounded-full bg-md-surface-container-highest hover:bg-md-primary hover:text-md-on-primary text-md-on-surface text-xs sm:text-sm font-semibold transition-all duration-200 cursor-pointer shadow-elevation-1"
        >
          <ChevronLeft class="w-4 h-4" />
          <span>Quay lại</span>
        </button>

        <!-- Close Icon Button -->
        <button
          @click="emit('close')"
          class="w-9 h-9 rounded-full bg-md-surface-container-highest hover:bg-md-on-surface/10 text-md-on-surface flex items-center justify-center transition-all duration-200 cursor-pointer"
          title="Đóng (ESC)"
        >
          <X class="w-4 h-4" />
        </button>
      </div>

      <!-- Backdrop Banner Stage -->
      <div class="relative w-full h-52 sm:h-96 overflow-hidden bg-md-surface-container-lowest">
        <img
          :src="detail.banner || detail.cover || detail.thumbnail || ''"
          :alt="detail.title"
          class="w-full h-full object-cover"
        />
        <!-- Multi-layer Gradients -->
        <div class="absolute inset-0 bg-gradient-to-t from-md-surface-container via-md-surface-container/60 to-transparent" />
        <div class="absolute inset-0 bg-gradient-to-r from-md-surface-container/90 via-transparent to-transparent max-w-2xl" />

        <!-- Title, Badges & Metadata Overlay -->
        <div class="absolute bottom-6 left-6 right-6 flex flex-col sm:flex-row items-start sm:items-end gap-6 z-20">
          <!-- Poster Thumbnail (Stremio style floating card) -->
          <div class="hidden sm:block w-36 aspect-[2/3] rounded-2xl overflow-hidden border-2 border-md-outline-variant/50 shadow-elevation-4 shrink-0 bg-md-surface-container-high">
            <img :src="detail.cover || detail.thumbnail || ''" :alt="detail.title" class="w-full h-full object-cover" />
          </div>

          <div class="space-y-2.5 flex-1">
            <!-- Clean Material 3 Meta Row (Removed neon bubble pills) -->
            <div class="flex items-center gap-2.5 text-xs sm:text-sm font-semibold flex-wrap">
              <span
                v-if="formattedRating"
                class="inline-flex items-center gap-1 text-amber-400 font-mono font-bold"
              >
                <Star class="w-4 h-4 fill-current" />
                <span>{{ formattedRating }}</span>
              </span>

              <span v-if="formattedRating && (detail.year || detail.status)" class="text-md-outline-variant/60">•</span>

              <span v-if="detail.year" class="font-mono text-md-on-surface">
                {{ detail.year }}
              </span>

              <span v-if="detail.year && detail.status" class="text-md-outline-variant/60">•</span>

              <span v-if="detail.status" class="text-md-tertiary font-sans font-medium">
                {{ detail.status }}
              </span>

              <span class="text-md-outline-variant/60">•</span>

              <span class="px-1.5 py-0.5 rounded text-[10px] font-mono font-bold border border-md-outline-variant/40 text-md-on-surface-variant">
                HD
              </span>
            </div>

            <!-- Title -->
            <h1 class="text-2xl sm:text-4xl font-extrabold text-md-on-surface tracking-tight line-clamp-2 font-sans">
              {{ detail.title }}
            </h1>

            <p v-if="detail.titleAlt" class="text-xs sm:text-sm text-md-on-surface-variant font-medium italic line-clamp-1">
              {{ detail.titleAlt }}
            </p>
          </div>
        </div>
      </div>

      <!-- Modal Body Content -->
      <div class="p-6 sm:p-8 space-y-6 bg-md-surface-container">
        <!-- Genres Chips (MD3 Filter Chips) -->
        <div v-if="detail.genres && detail.genres.length > 0" class="flex items-center gap-2 flex-wrap">
          <span
            v-for="g in detail.genres"
            :key="g"
            class="px-3 py-1 rounded-full text-xs font-medium bg-md-surface-container-high text-md-on-surface-variant border border-md-outline-variant/30"
          >
            {{ g }}
          </span>
        </div>

        <!-- Synopsis -->
        <p v-if="cleanedDescription" class="text-sm sm:text-base text-md-on-surface-variant leading-relaxed font-sans">
          {{ cleanedDescription }}
        </p>

        <!-- Segmented Tab Bar: Danh sách tập vs Server phát -->
        <div class="border-b border-md-outline-variant/30 flex items-center gap-6">
          <button
            @click="activeDetailTab = 'episodes'"
            :class="[
              'pb-3 text-sm font-bold transition-all relative font-sans',
              activeDetailTab === 'episodes'
                ? 'text-md-primary'
                : 'text-md-on-surface-variant hover:text-md-on-surface'
            ]"
          >
            <span class="inline-flex items-center gap-1.5">
              <span>Danh sách tập</span>
              <span
                v-if="isLoading"
                class="px-2 py-0.5 rounded-full text-[10px] font-mono font-bold bg-md-primary/20 text-md-primary animate-pulse"
              >
                Đang tải...
              </span>
              <span v-else>({{ episodes.length }})</span>
            </span>
            <div
              v-if="activeDetailTab === 'episodes'"
              class="absolute bottom-0 left-0 right-0 h-0.5 bg-md-primary rounded-full"
            />
          </button>

          <button
            @click="activeDetailTab = 'servers'"
            :class="[
              'pb-3 text-sm font-bold transition-all relative font-sans',
              activeDetailTab === 'servers'
                ? 'text-md-primary'
                : 'text-md-on-surface-variant hover:text-md-on-surface'
            ]"
          >
            <span>Nguồn phát (Servers)</span>
            <div
              v-if="activeDetailTab === 'servers'"
              class="absolute bottom-0 left-0 right-0 h-0.5 bg-md-primary rounded-full"
            />
          </button>
        </div>

        <!-- Tab 1: Episode Grid -->
        <div v-if="activeDetailTab === 'episodes'" class="space-y-4">
          <div class="flex items-center justify-between gap-4">
            <span class="text-xs text-md-on-surface-variant font-medium">
              Chọn tập để xem hoặc chuyển server:
            </span>

            <input
              v-if="episodes.length > 12 && !isLoading"
              v-model="episodeSearch"
              type="text"
              placeholder="Lọc số tập..."
              class="px-3.5 py-1.5 rounded-full bg-md-surface-container-high border border-md-outline-variant/30 text-xs text-md-on-surface placeholder-md-on-surface-variant/50 focus:outline-none focus:border-md-primary font-mono"
            />
          </div>

          <!-- Skeleton Loading Shimmer when episodes are fetching -->
          <div
            v-if="isLoading"
            class="grid grid-cols-4 sm:grid-cols-6 md:grid-cols-8 gap-2.5 max-h-64 overflow-hidden p-1"
          >
            <div
              v-for="i in 24"
              :key="i"
              class="h-10 rounded-xl bg-md-surface-container-high/60 animate-pulse border border-md-outline-variant/20 flex items-center justify-center"
            >
              <div class="w-10 h-3 rounded bg-md-outline-variant/30" />
            </div>
          </div>

          <!-- Empty State -->
          <div
            v-else-if="filteredEpisodes.length === 0"
            class="py-8 text-center text-xs font-mono text-md-on-surface-variant italic"
          >
            Chưa có tập phim nào khả dụng cho anime này.
          </div>

          <!-- Episode Pills Grid -->
          <div
            v-else
            class="grid grid-cols-3 sm:grid-cols-6 md:grid-cols-8 gap-2 max-h-64 overflow-y-auto p-1 custom-scrollbar touch-scroll"
          >
            <button
              v-for="ep in filteredEpisodes"
              :key="ep.id"
              @click="emit('selectEpisode', ep)"
              :class="[
                'min-h-[44px] py-2 px-1.5 rounded-xl text-xs sm:text-sm font-mono font-bold flex items-center justify-center transition-all duration-200 hover:scale-105 active:scale-95 border touch-manipulation',
                selectedEpisode?.id === ep.id
                  ? 'bg-md-primary text-md-on-primary border-md-primary shadow-elevation-2'
                  : 'bg-md-surface-container-high text-md-on-surface hover:bg-md-surface-container-highest border-md-outline-variant/30'
              ]"
            >
              {{ ep.number ? `Tập ${ep.number}` : ep.title || 'Tập' }}
            </button>
          </div>
        </div>

        <!-- Tab 2: Server / Stream Picker (Stremio style) -->
        <div v-else class="space-y-4">
          <div class="flex items-center justify-between">
            <h4 class="text-sm font-bold text-md-on-surface font-sans">
              Các luồng khả dụng cho {{ selectedEpisode ? (selectedEpisode.title || `Tập ${selectedEpisode.number}`) : 'Tập đang chọn' }}:
            </h4>
            <span v-if="isLoadingServers" class="text-xs text-md-primary font-mono animate-pulse">
              Đang phân giải server...
            </span>
          </div>

          <div v-if="servers.length > 0" class="grid grid-cols-1 sm:grid-cols-2 gap-3">
            <div
              v-for="srv in servers"
              :key="srv.name + srv.embedUrl"
              @click="emit('playServer', srv)"
              class="p-4 rounded-2xl bg-md-surface-container-high border border-md-outline-variant/30 hover:border-md-primary/60 cursor-pointer transition-all duration-200 hover:scale-[1.02] hover:shadow-elevation-2 flex items-center justify-between group"
            >
              <div class="flex items-center gap-3">
                <div class="w-10 h-10 rounded-full bg-md-primary/20 text-md-primary flex items-center justify-center group-hover:bg-md-primary group-hover:text-md-on-primary transition-colors">
                  <Play class="w-5 h-5 fill-current ml-0.5" />
                </div>
                <div>
                  <h5 class="text-sm font-bold text-md-on-surface font-sans group-hover:text-md-primary transition-colors">
                    {{ srv.name }}
                  </h5>
                  <p class="text-xs text-md-on-surface-variant font-mono">
                    {{ srv.type === 'iframe' ? 'Iframe Player' : 'Direct HLS Stream' }}
                  </p>
                </div>
              </div>

              <span class="px-2.5 py-1 rounded-full text-xs font-mono font-bold bg-md-tertiary-container text-md-on-tertiary-container">
                {{ srv.quality || '1080p' }}
              </span>
            </div>
          </div>
          <p v-else-if="!isLoadingServers" class="text-xs text-md-on-surface-variant italic py-4">
            Vui lòng chọn một tập phim từ tab "Danh sách tập" để tải danh sách server.
          </p>
        </div>

        <!-- Quick Play Drawer footer if episode selected -->
        <div v-if="selectedEpisode && activeDetailTab === 'episodes'" class="p-3.5 sm:p-4 rounded-2xl bg-md-surface-container-high border border-md-outline-variant/30 flex flex-col sm:flex-row items-stretch sm:items-center justify-between gap-3">
          <div class="space-y-0.5">
            <span class="text-xs font-mono text-md-on-surface-variant uppercase">Đang chọn:</span>
            <p class="text-sm font-bold text-md-on-surface font-sans">
              {{ selectedEpisode.title || `Tập ${selectedEpisode.number}` }}
            </p>
          </div>

          <div v-if="servers.length > 0" class="flex items-center gap-2">
            <button
              @click="emit('playServer', servers[0])"
              class="inline-flex items-center justify-center gap-2 px-5 py-3 sm:py-2.5 rounded-full bg-md-primary text-md-on-primary text-xs sm:text-sm font-bold transition-transform duration-200 hover:scale-105 active:scale-95 shadow-elevation-2 w-full sm:w-auto touch-manipulation"
            >
              <Play class="w-4 h-4 fill-current" />
              <span>Phát ngay ({{ servers[0].name }})</span>
            </button>
          </div>
          <span v-else-if="isLoadingServers" class="text-xs text-md-primary font-mono animate-pulse">
            Đang tải server...
          </span>
        </div>
      </div>
    </div>
  </div>
  </Transition>
</template>
