<script setup lang="ts">
import { ref, computed, onMounted, onUnmounted, watch } from 'vue'
import { Play, Info, Star, ChevronLeft, ChevronRight } from 'lucide-vue-next'
import type { AnimeSearchResult } from '../types/anime'
import { fetchEnrichment } from '../lib/api'

const props = defineProps<{
  items: AnimeSearchResult[]
}>()

const emit = defineEmits<{
  (e: 'play', anime: AnimeSearchResult): void
  (e: 'detail', anime: AnimeSearchResult): void
}>()

const currentIndex = ref(0)
let autoSlideTimer: ReturnType<typeof setInterval> | null = null

const spotlightList = computed<AnimeSearchResult[]>(() => {
  return (props.items || []).slice(0, 5)
})

const currentAnime = computed<AnimeSearchResult | null>(() => {
  if (spotlightList.value.length === 0) return null
  return spotlightList.value[currentIndex.value] || spotlightList.value[0]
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

const displayDescription = computed(() => {
  if (!currentAnime.value) return ''
  const raw =
    currentAnime.value.description ||
    currentAnime.value.synopsis ||
    currentAnime.value.titleAlt ||
    ''
  return cleanText(raw)
})

const displayGenres = computed(() => {
  if (!currentAnime.value) return ''
  const g = currentAnime.value.genres || currentAnime.value.tags || []
  return g.slice(0, 3).join(' • ')
})

// Auto-enrich anime slide with AniList HD image and synopsis
async function checkAndEnrich(anime: AnimeSearchResult | null) {
  if (!anime) return
  if (!anime.banner || !anime.description) {
    try {
      const meta = await fetchEnrichment(anime.title, anime.titleAlt || anime.originalTitle)
      if (meta) {
        if (meta.banner && !anime.banner) anime.banner = meta.banner
        if (meta.cover && (!anime.cover || anime.cover.includes('animevietsub'))) {
          anime.cover = meta.cover
        }
        if (meta.synopsis && !anime.description) anime.description = meta.synopsis
        if (meta.genres && !anime.genres) anime.genres = meta.genres
        if (meta.score && !anime.rating) anime.rating = meta.score / 10
      }
    } catch {
      /* non-fatal */
    }
  }
}

// Preload image in browser cache
function preloadImage(url: string | undefined) {
  if (!url) return
  const img = new Image()
  img.src = url
}

// Watch active spotlight item to enrich & preload neighboring slides
watch(
  currentAnime,
  (newAnime) => {
    checkAndEnrich(newAnime)
    // Preload next slide's image so there's zero lag
    const nextIdx = (currentIndex.value + 1) % Math.max(1, spotlightList.value.length)
    const nextAnime = spotlightList.value[nextIdx]
    if (nextAnime) {
      checkAndEnrich(nextAnime)
      preloadImage(nextAnime.banner || nextAnime.cover || nextAnime.thumbnail)
    }
  },
  { immediate: true }
)

// Also eagerly enrich all 5 spotlight items in background
watch(
  spotlightList,
  (list) => {
    list.forEach((item) => {
      checkAndEnrich(item)
    })
  },
  { immediate: true }
)

function nextSlide() {
  if (spotlightList.value.length <= 1) return
  currentIndex.value = (currentIndex.value + 1) % spotlightList.value.length
  resetTimer()
}

function prevSlide() {
  if (spotlightList.value.length <= 1) return
  currentIndex.value =
    (currentIndex.value - 1 + spotlightList.value.length) % spotlightList.value.length
  resetTimer()
}

function selectSlide(idx: number) {
  currentIndex.value = idx
  resetTimer()
}

function resetTimer() {
  if (autoSlideTimer) clearInterval(autoSlideTimer)
  autoSlideTimer = setInterval(nextSlide, 8000)
}

function onPlayClick() {
  if (currentAnime.value) {
    emit('play', currentAnime.value)
  }
}

function onDetailClick() {
  if (currentAnime.value) {
    emit('detail', currentAnime.value)
  }
}

onMounted(() => {
  resetTimer()
})

onUnmounted(() => {
  if (autoSlideTimer) clearInterval(autoSlideTimer)
})
</script>

<template>
  <div
    v-if="currentAnime"
    class="relative w-full h-[54vh] sm:h-[65vh] min-h-[380px] sm:min-h-[500px] max-h-[720px] overflow-hidden select-none bg-md-surface group/billboard"
  >
    <!-- Stacked Cinematic Backdrop Slides with True Cross-Fade -->
    <div
      v-for="(slide, idx) in spotlightList"
      :key="slide.id || idx"
      class="absolute inset-0 transition-opacity duration-1000 ease-md-standard pointer-events-none"
      :class="currentIndex === idx ? 'opacity-100 z-0' : 'opacity-0 z-0'"
    >
      <!-- Ken Burns Cinematic Zoom Effect -->
      <div
        class="absolute inset-0 bg-cover bg-center transition-transform duration-[8000ms] ease-md-standard-decelerate"
        :class="currentIndex === idx ? 'scale-105' : 'scale-100'"
        :style="{ backgroundImage: `url(${slide.banner || slide.cover || slide.thumbnail || ''})` }"
      />
    </div>

    <!-- Multi-layered Cinema Gradients (Stremio & Netflix style) -->
    <!-- Bottom fade into surface -->
    <div class="absolute inset-0 bg-gradient-to-t from-md-surface via-md-surface/65 to-transparent pointer-events-none z-1" />
    <!-- Left fade for high text readability -->
    <div class="absolute inset-0 bg-gradient-to-r from-md-surface via-md-surface/85 to-transparent max-w-4xl pointer-events-none z-1" />
    <!-- Top subtle shadow -->
    <div class="absolute inset-0 bg-gradient-to-b from-md-surface/40 via-transparent to-transparent pointer-events-none z-1" />

    <!-- Content Stage with Animated Text Transition -->
    <div class="relative z-10 h-full max-w-7xl mx-auto px-4 sm:px-8 flex flex-col justify-end pb-8 sm:pb-16 pointer-events-none">
      <Transition name="hero-content" mode="out-in">
        <div :key="currentAnime.id" class="max-w-2xl space-y-4 pointer-events-auto">
          <!-- Clean Material 3 Metadata Row -->
          <div class="flex items-center gap-2.5 sm:gap-3 text-xs sm:text-sm font-medium text-md-on-surface-variant flex-wrap">
            <!-- Star Rating -->
            <span
              v-if="currentAnime.rating"
              class="inline-flex items-center gap-1 font-bold text-yellow-400 bg-yellow-400/10 px-2 py-0.5 rounded-md border border-yellow-400/20 font-mono"
            >
              <Star class="w-3.5 h-3.5 fill-current" />
              <span>{{ (currentAnime.rating > 10 ? currentAnime.rating / 10 : currentAnime.rating).toFixed(1) }}</span>
            </span>

            <span v-if="currentAnime.rating" class="text-md-outline-variant/60">•</span>

            <span v-if="currentAnime.year" class="font-mono text-md-on-surface">
              {{ currentAnime.year }}
            </span>

            <span v-if="currentAnime.year && currentAnime.totalEpisodes" class="text-md-outline-variant/60">•</span>

            <span v-if="currentAnime.totalEpisodes" class="font-mono text-md-on-surface">
              {{ currentAnime.totalEpisodes }} Tập
            </span>

            <span v-if="displayGenres" class="hidden sm:inline text-md-outline-variant/60">•</span>

            <span v-if="displayGenres" class="hidden sm:inline text-md-on-surface/90 font-sans">
              {{ displayGenres }}
            </span>

            <span class="px-1.5 py-0.5 rounded text-[10px] font-mono font-bold border border-md-outline-variant/40 text-md-on-surface-variant">
              HD
            </span>
          </div>

          <!-- Cinema Headline -->
          <h1
            class="text-2xl sm:text-4xl md:text-5xl lg:text-6xl font-extrabold tracking-tight text-md-on-surface leading-[1.12] line-clamp-2 drop-shadow-lg font-sans"
          >
            {{ currentAnime.title }}
          </h1>

          <!-- Movie/Anime Synopsis Description (Truncated cleanly) -->
          <p
            v-if="displayDescription"
            class="text-xs sm:text-sm md:text-base text-md-on-surface-variant/95 font-normal leading-relaxed line-clamp-2 sm:line-clamp-3 max-w-2xl drop-shadow font-sans"
          >
            {{ displayDescription }}
          </p>

          <!-- CTAs: Material 3 Filled Button + Outlined Button -->
          <div class="flex items-center gap-3.5 pt-2">
            <!-- Play Now (M3 Filled Button) -->
            <button
              @click="onPlayClick"
              class="inline-flex items-center gap-2 px-5 sm:px-7 py-2.5 sm:py-3.5 rounded-full bg-md-primary text-md-on-primary font-bold text-xs sm:text-sm md:text-base transition-[transform,box-shadow] duration-200 ease-md-emphasized hover:scale-105 active:scale-95 shadow-elevation-2 hover:shadow-elevation-3 cursor-pointer touch-manipulation"
            >
              <Play class="w-5 h-5 fill-current" />
              <span>Xem ngay</span>
            </button>

            <!-- More Details (Tonal / Outlined Button) -->
            <button
              @click="onDetailClick"
              class="inline-flex items-center gap-1.5 sm:gap-2 px-4 sm:px-6 py-2.5 sm:py-3.5 rounded-full bg-md-surface-container-high/80 hover:bg-md-surface-container-highest border border-md-outline-variant text-md-on-surface font-semibold text-xs sm:text-sm md:text-base transition-[transform,background-color,border-color,box-shadow] duration-200 ease-md-emphasized hover:scale-105 active:scale-95 backdrop-blur-md shadow-elevation-1 hover:shadow-elevation-2 cursor-pointer touch-manipulation"
            >
              <Info class="w-5 h-5 text-md-on-surface-variant" />
              <span>Chi tiết</span>
            </button>
          </div>
        </div>
      </Transition>

      <!-- Carousel Navigation Strip (Chevron Controls + Indicator Dots) -->
      <div v-if="spotlightList.length > 1" class="absolute bottom-6 right-6 sm:right-8 flex items-center gap-3 pointer-events-auto z-20">
        <!-- Prev Slide Button -->
        <button
          @click="prevSlide"
          class="w-8 h-8 rounded-full bg-md-surface-container-highest/70 hover:bg-md-primary hover:text-md-on-primary text-md-on-surface flex items-center justify-center transition-[opacity,transform,background-color,color] duration-200 ease-md-standard hover:scale-105 active:scale-95 backdrop-blur-md opacity-0 group-hover/billboard:opacity-100 cursor-pointer"
          title="Phim trước"
        >
          <ChevronLeft class="w-4 h-4" />
        </button>

        <!-- Slide Indicator Pills -->
        <div class="flex items-center gap-2">
          <button
            v-for="(_, idx) in spotlightList.length"
            :key="idx"
            @click="selectSlide(idx)"
            class="h-2 w-2.5 rounded-full cursor-pointer transition-[transform,background-color,box-shadow] duration-500 ease-md-emphasized origin-center"
            :class="[
              currentIndex === idx
                ? 'scale-x-[3.2] bg-md-primary shadow-sm shadow-md-primary/50'
                : 'bg-md-surface-container-highest/80 hover:bg-md-on-surface-variant'
            ]"
            :title="`Chuyển đến phim ${idx + 1}`"
          />
        </div>

        <!-- Next Slide Button -->
        <button
          @click="nextSlide"
          class="w-8 h-8 rounded-full bg-md-surface-container-highest/70 hover:bg-md-primary hover:text-md-on-primary text-md-on-surface flex items-center justify-center transition-[opacity,transform,background-color,color] duration-200 ease-md-standard hover:scale-105 active:scale-95 backdrop-blur-md opacity-0 group-hover/billboard:opacity-100 cursor-pointer"
          title="Phim tiếp theo"
        >
          <ChevronRight class="w-4 h-4" />
        </button>
      </div>
    </div>
  </div>

  <!-- Loading Skeleton -->
  <div v-else class="w-full h-[60vh] skeleton-shimmer" />
</template>

<style scoped>
/* Slide text cascade: each line enters on its own beat (MD3 emphasized decel). */
.hero-content-enter-active {
  transition: none;
}
.hero-content-enter-active > * {
  transition:
    opacity var(--md-sys-motion-duration-long3, 550ms) var(--md-sys-motion-easing-emphasized-decelerate, cubic-bezier(0.05, 0.7, 0.1, 1)),
    transform var(--md-sys-motion-duration-long3, 550ms) var(--md-sys-motion-easing-emphasized-decelerate, cubic-bezier(0.05, 0.7, 0.1, 1));
}
.hero-content-enter-active > *:nth-child(1) { transition-delay: 0ms; }
.hero-content-enter-active > *:nth-child(2) { transition-delay: 70ms; }
.hero-content-enter-active > *:nth-child(3) { transition-delay: 140ms; }
.hero-content-enter-active > *:nth-child(4) { transition-delay: 210ms; }

.hero-content-leave-active {
  transition:
    opacity var(--md-sys-motion-duration-medium1, 250ms) var(--md-sys-motion-easing-emphasized-accelerate, cubic-bezier(0.3, 0, 0.8, 0.15)),
    transform var(--md-sys-motion-duration-medium1, 250ms) var(--md-sys-motion-easing-emphasized-accelerate, cubic-bezier(0.3, 0, 0.8, 0.15));
}
.hero-content-enter-from > * {
  opacity: 0;
  transform: translateY(26px);
}
.hero-content-enter-from > *:nth-child(2) { transform: translateY(34px); }
.hero-content-leave-to {
  opacity: 0;
  transform: translateY(-12px);
}

@media (prefers-reduced-motion: reduce) {
  .hero-content-enter-active > *,
  .hero-content-leave-active {
    transition: opacity 150ms linear !important;
    transform: none !important;
    transition-delay: 0ms !important;
  }
  .hero-content-enter-from > *,
  .hero-content-leave-to {
    opacity: 0 !important;
    transform: none !important;
  }
}
</style>
