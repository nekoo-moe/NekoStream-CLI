<script setup lang="ts">
import { ref } from 'vue'
import { Play, Info, Sparkles } from 'lucide-vue-next'
import type { AnimeSearchResult } from '../types/anime'
import { animateCardHover } from '../lib/gsap'

const props = defineProps<{
  anime: AnimeSearchResult
  rank?: number
}>()

const emit = defineEmits<{
  (e: 'click', anime: AnimeSearchResult): void
  (e: 'play', anime: AnimeSearchResult): void
}>()

const cardRef = ref<HTMLElement | null>(null)
const isHovered = ref(false)

function onMouseEnter() {
  isHovered.value = true
  if (cardRef.value) animateCardHover(cardRef.value, true)
}

function onMouseLeave() {
  isHovered.value = false
  if (cardRef.value) animateCardHover(cardRef.value, false)
}
</script>

<template>
  <div
    ref="cardRef"
    @mouseenter="onMouseEnter"
    @mouseleave="onMouseLeave"
    @click="emit('click', anime)"
    class="relative flex-none w-[160px] sm:w-[200px] md:w-[220px] cursor-pointer select-none rounded-[24px] overflow-hidden bg-bg-2 border border-cream/10 transition-colors duration-200 group"
  >
    <!-- Rank Number for Top 10 (Netflix style) -->
    <div
      v-if="rank"
      class="absolute -left-3 bottom-0 text-[100px] font-black leading-none text-bg-3 font-sans opacity-80 pointer-events-none z-10 drop-shadow-lg select-none"
    >
      {{ rank }}
    </div>

    <!-- Poster Image Aspect Ratio 2:3 -->
    <div class="relative w-full aspect-[2/3] overflow-hidden bg-bg-3">
      <img
        :src="anime.cover || anime.thumbnail || ''"
        :alt="anime.title"
        loading="lazy"
        class="w-full h-full object-cover transition-transform duration-500 ease-out group-hover:scale-110"
      />

      <!-- Top Badges -->
      <div class="absolute top-2.5 right-2.5 flex flex-col gap-1.5 items-end z-20">
        <span
          v-if="anime.rating"
          class="inline-flex items-center gap-1 px-2 py-0.5 rounded-full text-[11px] font-bold bg-bg/80 text-mint border border-mint/20 backdrop-blur-md font-mono"
        >
          <Sparkles class="w-3 h-3" />
          <span>{{ Math.round(anime.rating) }}%</span>
        </span>
        <span
          v-if="anime.totalEpisodes"
          class="px-2 py-0.5 rounded-full text-[10px] font-mono bg-accent/80 text-cream backdrop-blur-md font-semibold"
        >
          {{ anime.totalEpisodes }} Tập
        </span>
      </div>

      <!-- Quick Action Hover Overlay -->
      <div
        class="absolute inset-0 bg-gradient-to-t from-bg via-bg/40 to-transparent opacity-0 group-hover:opacity-100 transition-opacity duration-300 flex items-center justify-center gap-3 z-20"
      >
        <button
          @click.stop="emit('play', anime)"
          class="p-3.5 rounded-full bg-accent text-bg hover:scale-110 active:scale-95 transition-transform shadow-lg shadow-accent/40"
          title="Xem ngay"
        >
          <Play class="w-5 h-5 fill-current" />
        </button>
        <button
          @click.stop="emit('click', anime)"
          class="p-3.5 rounded-full glass-pill text-cream hover:scale-110 active:scale-95 transition-transform"
          title="Chi tiết"
        >
          <Info class="w-5 h-5" />
        </button>
      </div>
    </div>

    <!-- Title and Metadata Info -->
    <div class="p-3.5 space-y-1">
      <h3 class="text-sm font-semibold text-cream line-clamp-1 group-hover:text-accent transition-colors font-sans">
        {{ anime.title }}
      </h3>
      <div class="flex items-center justify-between text-xs text-cream-50 font-mono">
        <span>{{ anime.year || '2026' }}</span>
        <span class="capitalize text-cream-75">{{ anime.status || 'Vietsub' }}</span>
      </div>
    </div>
  </div>
</template>

