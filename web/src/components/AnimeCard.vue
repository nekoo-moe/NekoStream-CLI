<script setup lang="ts">
import { ref, computed, onMounted, onUnmounted } from 'vue'
import { Play, Info, Star, Plus } from 'lucide-vue-next'
import type { AnimeSearchResult } from '../types/anime'
import { fetchEnrichment } from '../lib/api'

const props = withDefaults(
  defineProps<{
    anime: AnimeSearchResult
    rank?: number
    isRail?: boolean
  }>(),
  {
    isRail: false,
  }
)

const emit = defineEmits<{
  (e: 'click', anime: AnimeSearchResult): void
  (e: 'play', anime: AnimeSearchResult): void
}>()

const cardRef = ref<HTMLElement | null>(null)
const showPreview = ref(false)
const previewPos = ref({ top: 0, left: 0, width: 320, minHeight: 360 })

let hoverTimer: ReturnType<typeof setTimeout> | null = null
let closeTimer: ReturnType<typeof setTimeout> | null = null

// Helper to remove raw HTML tags and entities like <br>, <p>, &quot;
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

// Lazy enriched data from AniList
const enrichedBanner = ref<string | undefined>(props.anime.banner)
const enrichedCover = ref<string | undefined>(props.anime.cover)
const enrichedSynopsis = ref<string | undefined>(props.anime.description || props.anime.synopsis)
const enrichedGenres = ref<string[] | undefined>(props.anime.genres || props.anime.tags)
const enrichedRating = ref<number | undefined>(props.anime.rating)

const effectiveCover = computed(() => {
  return enrichedCover.value || props.anime.cover || props.anime.thumbnail || ''
})

const effectiveBanner = computed(() => {
  return enrichedBanner.value || enrichedCover.value || props.anime.banner || props.anime.cover || props.anime.thumbnail || ''
})

const effectiveSynopsis = computed(() => {
  const raw = enrichedSynopsis.value || props.anime.description || props.anime.synopsis || props.anime.titleAlt || ''
  return cleanText(raw)
})

const effectiveGenres = computed(() => {
  const g = enrichedGenres.value || props.anime.genres || props.anime.tags || []
  return g.slice(0, 3).join(' • ')
})

const effectiveRating = computed(() => {
  const r = enrichedRating.value ?? props.anime.rating
  if (!r) return undefined
  return r > 10 ? (r / 10).toFixed(1) : r.toFixed(1)
})

function onMouseEnter() {
  if (closeTimer) {
    clearTimeout(closeTimer)
    closeTimer = null
  }
  hoverTimer = setTimeout(() => {
    openPreview()
  }, 280)
}

function onMouseLeave() {
  if (hoverTimer) {
    clearTimeout(hoverTimer)
    hoverTimer = null
  }
  closeTimer = setTimeout(() => {
    showPreview.value = false
  }, 160)
}

function onPreviewEnter() {
  if (closeTimer) {
    clearTimeout(closeTimer)
    closeTimer = null
  }
}

function onPreviewLeave() {
  closeTimer = setTimeout(() => {
    showPreview.value = false
  }, 160)
}

async function openPreview() {
  if (!cardRef.value) return
  const rect = cardRef.value.getBoundingClientRect()
  const previewWidth = Math.max(300, Math.min(350, Math.round(rect.width * 1.32)))
  const minHeight = Math.max(350, Math.round(rect.height + 28))

  let left = rect.left + rect.width / 2 - previewWidth / 2
  // Viewport clamp
  left = Math.max(12, Math.min(window.innerWidth - previewWidth - 12, left))
  let top = rect.top - 18
  // If top is offscreen or too close to window top
  if (top < 10) {
    top = Math.max(10, rect.top)
  }

  previewPos.value = { top, left, width: previewWidth, minHeight }
  showPreview.value = true

  // Lazy-load AniList metadata if not present
  if (!enrichedBanner.value || !enrichedSynopsis.value) {
    try {
      const meta = await fetchEnrichment(
        props.anime.title,
        props.anime.titleAlt || props.anime.originalTitle
      )
      if (meta) {
        if (meta.banner) enrichedBanner.value = meta.banner
        if (meta.cover && (!props.anime.cover || props.anime.cover.includes('animevietsub'))) {
          enrichedCover.value = meta.cover
        }
        if (meta.synopsis) enrichedSynopsis.value = meta.synopsis
        if (meta.genres) enrichedGenres.value = meta.genres
        if (meta.score && !enrichedRating.value) enrichedRating.value = meta.score / 10
      }
    } catch {
      /* non-fatal */
    }
  }
}

function closePreviewImmediately() {
  if (hoverTimer) clearTimeout(hoverTimer)
  if (closeTimer) clearTimeout(closeTimer)
  showPreview.value = false
}

onMounted(() => {
  window.addEventListener('scroll', closePreviewImmediately, { passive: true })
  window.addEventListener('resize', closePreviewImmediately, { passive: true })
})

onUnmounted(() => {
  window.removeEventListener('scroll', closePreviewImmediately)
  window.removeEventListener('resize', closePreviewImmediately)
  if (hoverTimer) clearTimeout(hoverTimer)
  if (closeTimer) clearTimeout(closeTimer)
})
</script>

<template>
  <div
    ref="cardRef"
    @mouseenter="onMouseEnter"
    @mouseleave="onMouseLeave"
    @click="emit('click', anime)"
    :class="[
      isRail ? 'flex-none w-[165px] sm:w-[195px] md:w-[215px]' : 'w-full',
      showPreview ? 'opacity-0' : 'opacity-100',
      'relative cursor-pointer select-none rounded-2xl overflow-hidden bg-md-surface-container border border-md-outline-variant/30 transition-all duration-300 hover:scale-[1.03] hover:shadow-elevation-3 hover:border-md-primary/50 group'
    ]"
  >
    <!-- Netflix Style Rank Number (for Top 10) -->
    <div
      v-if="rank"
      class="absolute -left-3 bottom-12 text-[100px] font-black leading-none text-md-surface-container-highest font-sans opacity-90 pointer-events-none z-10 drop-shadow-2xl select-none"
    >
      {{ rank }}
    </div>

    <!-- Poster Frame (2:3 aspect ratio) -->
    <div class="relative w-full aspect-[2/3] overflow-hidden bg-md-surface-container-low">
      <img
        :src="effectiveCover"
        :alt="anime.title"
        loading="lazy"
        class="w-full h-full object-cover transition-transform duration-500 ease-out group-hover:scale-105"
      />

      <!-- Scrim gradient for contrast -->
      <div class="absolute inset-0 bg-gradient-to-t from-md-surface-container via-transparent to-transparent opacity-80" />

      <!-- Top Badges Strip (Stremio style) -->
      <div class="absolute top-2.5 left-2.5 right-2.5 flex items-center justify-between z-20">
        <!-- Episode Count Badge -->
        <span
          v-if="anime.totalEpisodes"
          class="px-2 py-0.5 rounded-md text-[10px] font-mono font-bold bg-md-surface/85 text-md-on-surface border border-md-outline-variant/30 backdrop-blur-md"
        >
          {{ anime.totalEpisodes }} Tập
        </span>
        <span v-else class="px-2 py-0.5 rounded-md text-[10px] font-mono font-bold bg-md-surface/85 text-md-tertiary border border-md-outline-variant/30 backdrop-blur-md">
          Mới
        </span>

        <!-- Rating Badge -->
        <span
          v-if="effectiveRating"
          class="inline-flex items-center gap-1 px-2 py-0.5 rounded-md text-[10px] font-mono font-bold bg-md-tertiary-container/90 text-md-on-tertiary-container border border-md-tertiary/30 backdrop-blur-md"
        >
          <Star class="w-3 h-3 fill-current text-yellow-400" />
          <span>{{ effectiveRating }}</span>
        </span>
      </div>
    </div>

    <!-- Card Metadata Header -->
    <div class="p-3.5 space-y-1 bg-md-surface-container">
      <h3
        class="text-sm font-semibold text-md-on-surface line-clamp-1 group-hover:text-md-primary transition-colors font-sans"
        :title="anime.title"
      >
        {{ anime.title }}
      </h3>
      <div class="flex items-center justify-between text-xs text-md-on-surface-variant font-mono">
        <span>{{ anime.year || '2026' }}</span>
        <span class="text-md-tertiary font-medium capitalize">{{ anime.status || 'Vietsub' }}</span>
      </div>
    </div>
  </div>

  <!-- Teleported Expandable Netflix Hover Preview Card -->
  <Teleport to="body">
    <Transition name="preview-pop">
      <div
        v-if="showPreview"
        @mouseenter="onPreviewEnter"
        @mouseleave="onPreviewLeave"
        @click="emit('click', anime)"
        class="fixed z-[999] rounded-2xl overflow-hidden bg-md-surface-container-high border border-md-outline-variant/60 shadow-elevation-5 cursor-pointer transition-all duration-200 select-none flex flex-col justify-between"
        :style="{
          top: `${previewPos.top}px`,
          left: `${previewPos.left}px`,
          width: `${previewPos.width}px`,
          minHeight: `${previewPos.minHeight}px`
        }"
      >
        <!-- Top 16:9 Landscape Media Banner -->
        <div class="relative w-full aspect-video overflow-hidden bg-md-surface-container-lowest">
          <img
            :src="effectiveBanner"
            :alt="anime.title"
            class="w-full h-full object-cover transition-transform duration-700 ease-out hover:scale-105"
          />
          <!-- Bottom fade to body -->
          <div class="absolute inset-0 bg-gradient-to-t from-md-surface-container-high via-transparent to-transparent opacity-90" />

          <!-- Top corner badges -->
          <div class="absolute top-2.5 left-2.5 right-2.5 flex items-center justify-between z-10">
            <span
              v-if="anime.totalEpisodes"
              class="px-2 py-0.5 rounded text-[10px] font-mono font-bold bg-md-surface/85 text-md-on-surface backdrop-blur-md border border-md-outline-variant/30"
            >
              {{ anime.totalEpisodes }} Tập
            </span>
            <span
              v-if="effectiveRating"
              class="inline-flex items-center gap-1 px-2 py-0.5 rounded text-[10px] font-mono font-bold bg-md-tertiary-container/90 text-md-on-tertiary-container backdrop-blur-md"
            >
              <Star class="w-3 h-3 fill-current text-yellow-400" />
              <span>{{ effectiveRating }}</span>
            </span>
          </div>
        </div>

        <!-- Content & Action Area -->
        <div class="p-4 space-y-3">
          <!-- Action Buttons Bar -->
          <div class="flex items-center justify-between">
            <div class="flex items-center gap-2">
              <!-- Quick Play Button -->
              <button
                @click.stop="emit('play', anime); showPreview = false"
                class="w-10 h-10 rounded-full bg-md-primary text-md-on-primary flex items-center justify-center shadow-elevation-3 transition-transform duration-200 hover:scale-110 active:scale-95 cursor-pointer"
                title="Xem ngay"
              >
                <Play class="w-5 h-5 fill-current ml-0.5" />
              </button>

              <!-- Open Details Button -->
              <button
                @click.stop="emit('click', anime); showPreview = false"
                class="w-9 h-9 rounded-full bg-md-surface-container-highest border border-md-outline-variant/40 text-md-on-surface flex items-center justify-center hover:bg-md-primary hover:text-md-on-primary transition-all duration-200 hover:scale-105 cursor-pointer"
                title="Thông tin chi tiết"
              >
                <Info class="w-4 h-4" />
              </button>
            </div>

            <!-- HD Badge & Vietsub -->
            <div class="flex items-center gap-1.5 text-[10px] font-mono font-semibold text-md-on-surface-variant">
              <span class="px-1.5 py-0.5 rounded border border-md-outline-variant/40">HD</span>
              <span class="px-1.5 py-0.5 rounded bg-md-tertiary/15 text-md-tertiary">Vietsub</span>
            </div>
          </div>

          <!-- Title -->
          <h4 class="text-sm font-bold text-md-on-surface line-clamp-1 font-sans">
            {{ anime.title }}
          </h4>

          <!-- Genres / Categories -->
          <p v-if="effectiveGenres" class="text-[11px] font-semibold text-md-tertiary line-clamp-1 font-sans">
            {{ effectiveGenres }}
          </p>

          <!-- Overview Synopsis Snippet -->
          <p
            v-if="effectiveSynopsis"
            class="text-xs text-md-on-surface-variant/90 line-clamp-2 leading-relaxed font-sans"
          >
            {{ effectiveSynopsis }}
          </p>
        </div>
      </div>
    </Transition>
  </Teleport>
</template>

<style scoped>
.preview-pop-enter-active,
.preview-pop-leave-active {
  transition: all 0.22s cubic-bezier(0.16, 1, 0.3, 1);
}

.preview-pop-enter-from,
.preview-pop-leave-to {
  opacity: 0;
  transform: scale(0.92);
}
</style>
