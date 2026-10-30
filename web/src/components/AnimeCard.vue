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
  if (typeof window !== 'undefined' && window.matchMedia('(hover: none), (pointer: coarse)').matches) {
    return
  }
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

function onQuickPlay(e: Event) {
  e.stopPropagation()
  showPreview.value = false
  emit('play', props.anime)
}

function onOpenDetail(e: Event) {
  e.stopPropagation()
  closePreviewImmediately()
  emit('click', props.anime)
}

function onCardClick() {
  closePreviewImmediately()
  emit('click', props.anime)
}
</script>

<template>
  <div
    ref="cardRef"
    @mouseenter="onMouseEnter"
    @mouseleave="onMouseLeave"
    @click="onCardClick"
    :class="[
      isRail ? 'flex-none w-[165px] sm:w-[195px] md:w-[215px]' : 'w-full',
      showPreview ? 'opacity-0' : 'opacity-100',
      'relative cursor-pointer select-none rounded-2xl overflow-hidden bg-md-surface-container border border-md-outline-variant/30 transition-[transform,border-color,box-shadow] duration-300 ease-md-emphasized hover:scale-[1.03] hover:shadow-elevation-3 hover:border-md-primary/50 group'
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
        class="w-full h-full object-cover transition-transform duration-500 ease-md-emphasized group-hover:scale-105"
      />

      <!-- Scrim gradient for contrast -->
      <div class="absolute inset-0 bg-gradient-to-t from-md-surface-container/80 via-transparent to-transparent opacity-60 pointer-events-none" />
    </div>

    <!-- Card Metadata Header -->
    <div class="p-3 space-y-1.5 bg-md-surface-container">
      <h3
        class="text-sm font-semibold text-md-on-surface line-clamp-1 group-hover:text-md-primary transition-colors font-sans"
        :title="anime.title"
      >
        {{ anime.title }}
      </h3>
      <div class="flex items-center justify-between text-xs font-mono">
        <div class="flex items-center gap-1.5 text-md-on-surface-variant">
          <span>{{ anime.year || '2026' }}</span>
          <span v-if="effectiveRating" class="text-md-outline-variant/60">•</span>
          <span v-if="effectiveRating" class="inline-flex items-center gap-0.5 text-amber-400 font-bold">
            <Star class="w-3 h-3 fill-current" />
            <span>{{ effectiveRating }}</span>
          </span>
        </div>
        <span class="text-md-tertiary font-bold tracking-tight">
          {{ anime.status || (anime.totalEpisodes ? `TẬP ${anime.totalEpisodes}` : 'VIETSUB') }}
        </span>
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
        class="fixed z-[999] rounded-2xl overflow-hidden bg-md-surface-container-high border border-md-outline-variant/60 shadow-elevation-5 cursor-pointer select-none flex flex-col justify-between"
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
            class="w-full h-full object-cover transition-transform duration-500 ease-md-emphasized hover:scale-105"
          />
          <!-- Bottom fade to body -->
          <div class="absolute inset-0 bg-gradient-to-t from-md-surface-container-high via-transparent to-transparent opacity-90" />
        </div>

        <!-- Content & Action Area -->
        <div class="p-4 space-y-3">
          <!-- Action Buttons Bar -->
          <div class="flex items-center justify-between">
            <div class="flex items-center gap-2">
              <!-- Quick Play Button -->
              <button
                @click.stop="onQuickPlay"
                class="w-10 h-10 rounded-full bg-md-primary text-md-on-primary flex items-center justify-center shadow-elevation-3 transition-[transform,box-shadow] duration-200 ease-md-emphasized hover:scale-110 active:scale-95 hover:shadow-elevation-4 cursor-pointer"
                title="Xem ngay"
              >
                <Play class="w-5 h-5 fill-current ml-0.5" />
              </button>

              <!-- Open Details Button -->
              <button
                @click.stop="onOpenDetail"
                class="w-9 h-9 rounded-full bg-md-surface-container-highest border border-md-outline-variant/40 text-md-on-surface flex items-center justify-center hover:bg-md-primary hover:text-md-on-primary transition-[background-color,color,border-color,transform] duration-200 ease-md-standard hover:scale-105 active:scale-95 cursor-pointer"
                title="Thông tin chi tiết"
              >
                <Info class="w-4 h-4" />
              </button>
            </div>

            <!-- HD Badge & Vietsub & Star Rating -->
            <div class="flex items-center gap-2 text-xs font-mono">
              <span v-if="effectiveRating" class="inline-flex items-center gap-0.5 text-amber-400 font-bold">
                <Star class="w-3.5 h-3.5 fill-current" />
                <span>{{ effectiveRating }}</span>
              </span>
              <span class="px-1.5 py-0.5 rounded text-[10px] border border-md-outline-variant/40 text-md-on-surface-variant font-semibold">HD</span>
              <span class="px-1.5 py-0.5 rounded text-[10px] bg-md-tertiary/15 text-md-tertiary font-semibold">Vietsub</span>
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
.preview-pop-enter-active {
  transition:
    opacity 250ms var(--md-sys-motion-easing-emphasized-decelerate, cubic-bezier(0.05, 0.7, 0.1, 1)),
    transform 250ms var(--md-sys-motion-easing-emphasized-decelerate, cubic-bezier(0.05, 0.7, 0.1, 1));
}

.preview-pop-leave-active {
  transition:
    opacity 150ms var(--md-sys-motion-easing-emphasized-accelerate, cubic-bezier(0.3, 0, 0.8, 0.15)),
    transform 150ms var(--md-sys-motion-easing-emphasized-accelerate, cubic-bezier(0.3, 0, 0.8, 0.15));
}

.preview-pop-enter-from {
  opacity: 0;
  transform: scale(0.85);
}

.preview-pop-leave-to {
  opacity: 0;
  transform: scale(0.9);
}

@media (prefers-reduced-motion: reduce) {
  .preview-pop-enter-active,
  .preview-pop-leave-active {
    transition: opacity 150ms linear !important;
    transform: none !important;
  }
  .preview-pop-enter-from,
  .preview-pop-leave-to {
    opacity: 0 !important;
    transform: none !important;
  }
}
</style>
