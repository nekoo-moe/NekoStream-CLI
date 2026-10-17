<script setup lang="ts">
import { ref, computed, onMounted, onUnmounted } from 'vue'
import { Play, Info, Plus, Star, Film, Volume2, VolumeX, Sparkles } from 'lucide-vue-next'
import type { AnimeSearchResult } from '../types/anime'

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
    <!-- Cinematic High-Res Backdrop Image -->
    <div
      class="absolute inset-0 bg-cover bg-center transition-all duration-1000 ease-out transform scale-105"
      :style="{ backgroundImage: `url(${backdropUrl})` }"
    />

    <!-- Multi-layered Cinema Gradients (Stremio & Netflix style) -->
    <!-- Bottom fade into surface -->
    <div class="absolute inset-0 bg-gradient-to-t from-md-surface via-md-surface/60 to-transparent" />
    <!-- Left fade for high text readability -->
    <div class="absolute inset-0 bg-gradient-to-r from-md-surface via-md-surface/80 to-transparent max-w-4xl" />
    <!-- Top subtle shadow -->
    <div class="absolute inset-0 bg-gradient-to-b from-md-surface/40 via-transparent to-transparent" />

    <!-- Content Stage (Aligned to bottom-left with MD3 layout spacing) -->
    <div class="relative z-10 h-full max-w-7xl mx-auto px-4 sm:px-8 flex flex-col justify-end pb-12 sm:pb-16">
      <div class="max-w-2xl space-y-4">
        <!-- Badges & Ratings Strip -->
        <div class="flex items-center gap-2.5 flex-wrap">
          <span
            v-if="currentAnime.rating"
            class="inline-flex items-center gap-1.5 px-3 py-1 rounded-full text-xs font-bold bg-md-tertiary-container text-md-on-tertiary-container border border-md-tertiary/40 font-mono shadow-sm"
          >
            <Star class="w-3.5 h-3.5 fill-current" />
            <span>{{ (currentAnime.rating / 10).toFixed(1) }}</span>
          </span>

          <span class="px-2.5 py-1 rounded-full text-xs font-mono font-semibold bg-sky/20 text-sky border border-sky/30">
            1080p VIP
          </span>

          <span v-if="currentAnime.year" class="px-2.5 py-1 rounded-full text-xs font-mono bg-md-surface-container-high text-md-on-surface-variant">
            {{ currentAnime.year }}
          </span>

          <span v-if="currentAnime.totalEpisodes" class="px-2.5 py-1 rounded-full text-xs font-mono bg-md-surface-container-high text-md-on-surface-variant">
            {{ currentAnime.totalEpisodes }} Tập
          </span>

          <span class="px-2.5 py-1 rounded-full text-xs font-mono bg-md-surface-container-high text-md-tertiary font-semibold">
            Vietsub
          </span>
        </div>

        <!-- Cinema Headline -->
        <h1
          class="text-3xl sm:text-5xl lg:text-6xl font-extrabold tracking-tight text-md-on-surface leading-[1.08] line-clamp-2 drop-shadow-lg font-sans"
        >
          {{ currentAnime.title }}
        </h1>

        <!-- Subtitle / Japanese Title -->
        <p v-if="currentAnime.titleAlt" class="text-sm sm:text-base text-md-on-surface-variant font-medium line-clamp-1 italic">
          {{ currentAnime.titleAlt }}
        </p>

        <!-- CTAs: Material 3 Filled Button + Outlined Button -->
        <div class="flex items-center gap-3.5 pt-2">
          <!-- Play Now (Filled Button) -->
          <button
            @click="emit('play', currentAnime)"
            class="inline-flex items-center gap-2.5 px-7 py-3.5 rounded-full bg-gradient-to-r from-md-primary via-rose to-orange text-md-on-primary font-bold text-sm sm:text-base transition-all duration-200 hover:scale-105 active:scale-95 shadow-elevation-3"
          >
            <Play class="w-5 h-5 fill-current" />
            <span>Xem ngay</span>
          </button>

          <!-- More Details (Tonal / Outlined Button) -->
          <button
            @click="emit('detail', currentAnime)"
            class="inline-flex items-center gap-2 px-6 py-3.5 rounded-full bg-md-surface-container-high/80 hover:bg-md-surface-container-highest border border-md-outline-variant text-md-on-surface font-semibold text-sm sm:text-base transition-all duration-200 hover:scale-105 active:scale-95 backdrop-blur-md shadow-elevation-1"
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
            'h-2 rounded-full transition-all duration-300',
            currentIndex === idx ? 'w-8 bg-md-primary' : 'w-2 bg-md-surface-container-highest hover:bg-md-on-surface-variant'
          ]"
        />
      </div>
    </div>
  </div>

  <!-- Loading Skeleton -->
  <div v-else class="w-full h-[60vh] skeleton-shimmer" />
</template>
