<script setup lang="ts">
import { computed } from 'vue'
import { Play, Info, Star, Sparkles } from 'lucide-vue-next'
import type { AnimeSearchResult } from '../types/anime'

const props = defineProps<{
  anime: AnimeSearchResult | null
}>()

const emit = defineEmits<{
  (e: 'play', anime: AnimeSearchResult): void
  (e: 'detail', anime: AnimeSearchResult): void
}>()

const backdropImage = computed(() => {
  if (!props.anime) return ''
  return props.anime.banner || props.anime.cover || props.anime.thumbnail || ''
})
</script>

<template>
  <div v-if="anime" class="relative w-full h-[68vh] min-h-[500px] max-h-[780px] overflow-hidden select-none">
    <!-- Backdrop Image -->
    <div
      class="absolute inset-0 bg-cover bg-center transition-transform duration-1000 ease-out transform scale-105"
      :style="{ backgroundImage: `url(${backdropImage})` }"
    />

    <!-- Vignette & Bottom Fades -->
    <div class="absolute inset-0 bg-gradient-to-t from-bg via-bg/60 to-transparent" />
    <div class="absolute inset-0 bg-gradient-to-r from-bg via-bg/70 to-transparent" />

    <!-- Content Stage -->
    <div class="relative z-10 h-full max-w-7xl mx-auto px-4 sm:px-8 flex flex-col justify-end pb-16 sm:pb-20">
      <div class="max-w-2xl space-y-4">
        <!-- Badges Strip -->
        <div class="flex items-center gap-2.5 flex-wrap">
          <span class="inline-flex items-center gap-1.5 px-3 py-1 rounded-full text-xs font-semibold bg-mint/20 text-mint border border-mint/30 font-mono shadow-sm">
            <Sparkles class="w-3.5 h-3.5" />
            <span>{{ anime.rating ? `${Math.round(anime.rating)}% Độ phù hợp` : 'Nổi bật' }}</span>
          </span>
          <span class="px-2.5 py-1 rounded-full text-xs font-mono bg-sky/20 text-sky border border-sky/30">
            1080p VIP
          </span>
          <span v-if="anime.year" class="px-2.5 py-1 rounded-full text-xs font-mono bg-cream/10 text-cream-75">
            {{ anime.year }}
          </span>
          <span v-if="anime.totalEpisodes" class="px-2.5 py-1 rounded-full text-xs font-mono bg-cream/10 text-cream-75">
            {{ anime.totalEpisodes }} Tập
          </span>
        </div>

        <!-- Title -->
        <h1
          class="text-3xl sm:text-5xl lg:text-6xl font-extrabold tracking-tight text-cream leading-[1.05] line-clamp-2 drop-shadow-md font-sans"
        >
          {{ anime.title }}
        </h1>

        <!-- Alt Title / Subtitle -->
        <p v-if="anime.titleAlt" class="text-sm sm:text-base text-cream-75 font-medium line-clamp-1 italic">
          {{ anime.titleAlt }}
        </p>

        <!-- CTAs -->
        <div class="flex items-center gap-3.5 pt-3">
          <button
            @click="emit('play', anime)"
            class="inline-flex items-center gap-2.5 px-6 sm:px-8 py-3.5 rounded-full bg-gradient-to-r from-accent via-rose to-orange text-bg font-bold text-sm sm:text-base transition-all duration-200 hover:scale-105 active:scale-95 shadow-xl shadow-accent/25"
          >
            <Play class="w-5 h-5 fill-current" />
            <span>Xem ngay</span>
          </button>

          <button
            @click="emit('detail', anime)"
            class="inline-flex items-center gap-2 px-5 sm:px-7 py-3.5 rounded-full glass-pill text-cream font-semibold text-sm sm:text-base transition-all duration-200 hover:scale-105 active:scale-95"
          >
            <Info class="w-5 h-5 text-cream-75" />
            <span>Chi tiết</span>
          </button>
        </div>
      </div>
    </div>
  </div>

  <!-- Loading Skeleton Billboard -->
  <div v-else class="w-full h-[60vh] skeleton-shimmer" />
</template>

