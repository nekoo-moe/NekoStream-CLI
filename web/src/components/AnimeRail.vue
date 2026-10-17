<script setup lang="ts">
import { ref } from 'vue'
import { ChevronLeft, ChevronRight } from 'lucide-vue-next'
import type { AnimeSearchResult } from '../types/anime'
import AnimeCard from './AnimeCard.vue'
import { animateRailSlide } from '../lib/gsap'

defineProps<{
  title: string
  items: AnimeSearchResult[]
  showRank?: boolean
}>()

const emit = defineEmits<{
  (e: 'click', anime: AnimeSearchResult): void
  (e: 'play', anime: AnimeSearchResult): void
}>()

const railRef = ref<HTMLElement | null>(null)

function scrollLeft() {
  if (railRef.value) animateRailSlide(railRef.value, 'left')
}

function scrollRight() {
  if (railRef.value) animateRailSlide(railRef.value, 'right')
}
</script>

<template>
  <div v-if="items && items.length > 0" class="my-8 sm:my-12 relative group/rail">
    <!-- Rail Title Header -->
    <div class="max-w-7xl mx-auto px-4 sm:px-8 mb-4 flex items-center justify-between">
      <h2 class="text-xl sm:text-2xl font-bold text-cream tracking-tight font-sans">
        {{ title }}
      </h2>
    </div>

    <!-- Scroll Container -->
    <div class="relative max-w-7xl mx-auto px-4 sm:px-8">
      <!-- Left Chevron Button -->
      <button
        @click="scrollLeft"
        class="absolute left-2 top-1/2 -translate-y-1/2 z-30 p-2.5 rounded-full glass-panel text-cream hover:bg-accent hover:text-bg opacity-0 group-hover/rail:opacity-100 transition-all duration-300 shadow-xl"
      >
        <ChevronLeft class="w-6 h-6" />
      </button>

      <!-- Scrollable Track -->
      <div
        ref="railRef"
        class="flex gap-4 sm:gap-6 overflow-x-auto scroll-smooth py-4 no-scrollbar -mx-4 px-4 sm:-mx-8 sm:px-8"
        style="scrollbar-width: none;"
      >
        <AnimeCard
          v-for="(item, idx) in items"
          :key="item.id || idx"
          :anime="item"
          :rank="showRank ? idx + 1 : undefined"
          @click="emit('click', item)"
          @play="emit('play', item)"
        />
      </div>

      <!-- Right Chevron Button -->
      <button
        @click="scrollRight"
        class="absolute right-2 top-1/2 -translate-y-1/2 z-30 p-2.5 rounded-full glass-panel text-cream hover:bg-accent hover:text-bg opacity-0 group-hover/rail:opacity-100 transition-all duration-300 shadow-xl"
      >
        <ChevronRight class="w-6 h-6" />
      </button>
    </div>
  </div>
</template>

