<script setup lang="ts">
import { ref } from 'vue'
import { Play, Info, Star } from 'lucide-vue-next'
import type { AnimeSearchResult } from '../types/anime'

const props = defineProps<{
  anime: AnimeSearchResult
  rank?: number
}>()

const emit = defineEmits<{
  (e: 'click', anime: AnimeSearchResult): void
  (e: 'play', anime: AnimeSearchResult): void
}>()

const isHovered = ref(false)
</script>

<template>
  <div
    @mouseenter="isHovered = true"
    @mouseleave="isHovered = false"
    @click="emit('click', anime)"
    class="relative flex-none w-[165px] sm:w-[195px] md:w-[215px] cursor-pointer select-none rounded-2xl overflow-hidden bg-md-surface-container border border-md-outline-variant/30 transition-all duration-300 hover:scale-[1.04] hover:shadow-elevation-4 hover:border-md-primary/50 group"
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
        :src="anime.cover || anime.thumbnail || ''"
        :alt="anime.title"
        loading="lazy"
        class="w-full h-full object-cover transition-transform duration-500 ease-out group-hover:scale-108"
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
          v-if="anime.rating"
          class="inline-flex items-center gap-1 px-2 py-0.5 rounded-md text-[10px] font-mono font-bold bg-md-tertiary-container/90 text-md-on-tertiary-container border border-md-tertiary/30 backdrop-blur-md"
        >
          <Star class="w-3 h-3 fill-current" />
          <span>{{ (anime.rating / 10).toFixed(1) }}</span>
        </span>
      </div>

      <!-- Quick Play Circle on Hover (Stremio / Emby style) -->
      <div
        class="absolute inset-0 bg-md-surface-container-lowest/60 backdrop-blur-sm opacity-0 group-hover:opacity-100 transition-opacity duration-200 flex flex-col items-center justify-center gap-3 z-30"
      >
        <button
          @click.stop="emit('play', anime)"
          class="w-13 h-13 rounded-full bg-md-primary text-md-on-primary flex items-center justify-center shadow-elevation-4 transition-transform duration-200 hover:scale-110 active:scale-95"
          title="Phát ngay"
        >
          <Play class="w-6 h-6 fill-current ml-0.5" />
        </button>

        <button
          @click.stop="emit('click', anime)"
          class="inline-flex items-center gap-1.5 px-3.5 py-1.5 rounded-full bg-md-surface-container-high/90 text-md-on-surface text-xs font-semibold hover:bg-md-surface-container-highest transition-colors"
        >
          <Info class="w-3.5 h-3.5" />
          <span>Chi tiết</span>
        </button>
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
</template>
