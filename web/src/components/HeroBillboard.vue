<script setup lang="ts">
import { ref, computed, onMounted, onUnmounted, watch } from 'vue'
import { Play, Info, Star } from 'lucide-vue-next'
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

const currentAnime = computed<AnimeSearchResult | null>(() => {
  if (!props.items || props.items.length === 0) return null
  return props.items[currentIndex.value] || props.items[0]
})

const backdropUrl = computed(() => {
  if (!currentAnime.value) return ''
  return currentAnime.value.banner || currentAnime.value.cover || currentAnime.value.thumbnail || ''
})

const displayDescription = computed(() => {
  if (!currentAnime.value) return ''
  return (
    currentAnime.value.description ||
    currentAnime.value.synopsis ||
    currentAnime.value.titleAlt ||
    ''
  )
})

const displayGenres = computed(() => {
  if (!currentAnime.value) return ''
  const g = currentAnime.value.genres || currentAnime.value.tags || []
  return g.slice(0, 3).join(' • ')
})

// Auto-enrich current slide if banner or description is missing
async function checkAndEnrich(anime: AnimeSearchResult | null) {
  if (!anime) return
  if (!anime.banner || !anime.description) {
    try {
      const meta = await fetchEnrichment(anime.title, anime.titleAlt || anime.originalTitle)
      if (meta) {
        if (meta.banner && !anime.banner) anime.banner = meta.banner
        if (meta.cover && (!anime.cover || anime.cover.includes('animevietsub'))) anime.cover = meta.cover
        if (meta.synopsis && !anime.description) anime.description = meta.synopsis
        if (meta.genres && !anime.genres) anime.genres = meta.genres
        if (meta.score && !anime.rating) anime.rating = meta.score / 10
      }
    } catch {
      /* non-fatal */
    }
  }
}

watch(currentAnime, (newAnime) => {
  checkAndEnrich(newAnime)
}, { immediate: true })

function nextSlide() {
  if (!props.items || props.items.length === 0) return
  currentIndex.value = (currentIndex.value + 1) % Math.min(props.items.length, 5)
}

function selectSlide(idx: number) {
  currentIndex.value = idx
  resetTimer()
}

function resetTimer() {
  if (autoSlideTimer) clearInterval(autoSlideTimer)
  autoSlideTimer = setInterval(nextSlide, 8000)
}

onMounted(() => {
  resetTimer()
})

onUnmounted(() => {
  if (autoSlideTimer) clearInterval(autoSlideTimer)
})
</script>

<template>
  <div v-if="currentAnime" class="relative w-full h-[65vh] min-h-[480px] max-h-[720px] overflow-hidden select-none bg-md-surface">
    <!-- Cinematic High-Res Backdrop Image with Smooth Fade -->
    <div
      class="absolute inset-0 bg-cover bg-center transition-all duration-1000 ease-out transform scale-105"
      :style="{ backgroundImage: `url(${backdropUrl})` }"
    />

    <!-- Multi-layered Cinema Gradients (Stremio & Netflix style) -->
    <!-- Bottom fade into surface -->
    <div class="absolute inset-0 bg-gradient-to-t from-md-surface via-md-surface/65 to-transparent" />
    <!-- Left fade for high text readability -->
    <div class="absolute inset-0 bg-gradient-to-r from-md-surface via-md-surface/85 to-transparent max-w-4xl" />
    <!-- Top subtle shadow -->
    <div class="absolute inset-0 bg-gradient-to-b from-md-surface/40 via-transparent to-transparent" />

    <!-- Content Stage (Aligned to bottom-left with MD3 layout spacing) -->
    <div class="relative z-10 h-full max-w-7xl mx-auto px-4 sm:px-8 flex flex-col justify-end pb-12 sm:pb-16">
      <div class="max-w-2xl space-y-4">
        <!-- Clean Material 3 Metadata Row (Replaces cluttered bubbles) -->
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
          class="text-3xl sm:text-5xl lg:text-6xl font-extrabold tracking-tight text-md-on-surface leading-[1.08] line-clamp-2 drop-shadow-lg font-sans"
        >
          {{ currentAnime.title }}
        </h1>

        <!-- Movie/Anime Synopsis Description (Truncated cleanly) -->
        <p
          v-if="displayDescription"
          class="text-sm sm:text-base text-md-on-surface-variant/95 font-normal leading-relaxed line-clamp-3 max-w-2xl drop-shadow font-sans"
        >
          {{ displayDescription }}
        </p>

        <!-- CTAs: Material 3 Filled Button + Outlined Button -->
        <div class="flex items-center gap-3.5 pt-2">
          <!-- Play Now (Filled Button) -->
          <button
            @click="emit('play', currentAnime)"
            class="inline-flex items-center gap-2.5 px-7 py-3.5 rounded-full bg-gradient-to-r from-md-primary via-rose to-orange text-md-on-primary font-bold text-sm sm:text-base transition-all duration-200 hover:scale-105 active:scale-95 shadow-elevation-3 cursor-pointer"
          >
            <Play class="w-5 h-5 fill-current" />
            <span>Xem ngay</span>
          </button>

          <!-- More Details (Tonal / Outlined Button) -->
          <button
            @click="emit('detail', currentAnime)"
            class="inline-flex items-center gap-2 px-6 py-3.5 rounded-full bg-md-surface-container-high/80 hover:bg-md-surface-container-highest border border-md-outline-variant text-md-on-surface font-semibold text-sm sm:text-base transition-all duration-200 hover:scale-105 active:scale-95 backdrop-blur-md shadow-elevation-1 cursor-pointer"
          >
            <Info class="w-5 h-5 text-md-on-surface-variant" />
            <span>Chi tiết</span>
          </button>
        </div>
      </div>

      <!-- Slide Indicator Dots -->
      <div v-if="items && items.length > 1" class="absolute bottom-6 right-6 sm:right-8 flex items-center gap-2">
        <button
          v-for="(_, idx) in Math.min(items.length, 5)"
          :key="idx"
          @click="selectSlide(idx)"
          :class="[
            'h-2 rounded-full transition-all duration-300 cursor-pointer',
            currentIndex === idx ? 'w-8 bg-md-primary' : 'w-2 bg-md-surface-container-highest hover:bg-md-on-surface-variant'
          ]"
        />
      </div>
    </div>
  </div>

  <!-- Loading Skeleton -->
  <div v-else class="w-full h-[60vh] skeleton-shimmer" />
</template>
