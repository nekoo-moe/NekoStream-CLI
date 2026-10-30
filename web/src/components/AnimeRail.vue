<script setup lang="ts">
import { ref } from 'vue'
import { ChevronLeft, ChevronRight, Flame } from 'lucide-vue-next'
import type { AnimeSearchResult } from '../types/anime'
import AnimeCard from './AnimeCard.vue'
import { animateRailSlide } from '../lib/gsap'

defineProps<{
  title: string
  items: AnimeSearchResult[]
  showRank?: boolean
  subtitle?: string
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
  <section v-if="items && items.length > 0" v-reveal class="my-8 sm:my-12 relative group/rail">
    <!-- Rail Title Header -->
    <div class="max-w-7xl mx-auto px-4 sm:px-8 mb-4 flex items-end justify-between">
      <div>
        <h2 class="text-xl sm:text-2xl font-bold text-md-on-surface tracking-tight font-sans">
          {{ title }}
        </h2>
        <p v-if="subtitle" class="text-xs text-md-on-surface-variant font-medium mt-0.5">
          {{ subtitle }}
        </p>
      </div>
    </div>

    <!-- Scroll Container with Edge Fades -->
    <div class="relative max-w-7xl mx-auto px-4 sm:px-8">
      <!-- Left Chevron Button (MD3 Tonal Circle) -->
      <button
        @click="scrollLeft"
        class="hidden sm:flex absolute left-2 top-1/2 -translate-y-1/2 z-30 w-11 h-11 rounded-full bg-md-surface-container-high/90 border border-md-outline-variant/30 text-md-on-surface hover:bg-md-primary hover:text-md-on-primary opacity-0 group-hover/rail:opacity-100 transition-all duration-200 shadow-elevation-3 flex items-center justify-center backdrop-blur-md"
      >
        <ChevronLeft class="w-6 h-6" />
      </button>

      <!-- Scrollable Track -->
      <div
        ref="railRef"
        class="flex gap-3 sm:gap-6 overflow-x-auto scroll-smooth py-4 no-scrollbar touch-scroll-x -mx-4 px-4 sm:-mx-8 sm:px-8"
        style="scrollbar-width: none;"
      >
        <AnimeCard
          v-for="(item, idx) in items"
          :key="item.id || idx"
          :anime="item"
          :is-rail="true"
          :rank="showRank ? idx + 1 : undefined"
          :style="{ '--stagger-i': idx }"
          @click="emit('click', item)"
          @play="emit('play', item)"
        />
      </div>

      <!-- Right Chevron Button -->
      <button
        @click="scrollRight"
        class="hidden sm:flex absolute right-2 top-1/2 -translate-y-1/2 z-30 w-11 h-11 rounded-full bg-md-surface-container-high/90 border border-md-outline-variant/30 text-md-on-surface hover:bg-md-primary hover:text-md-on-primary opacity-0 group-hover/rail:opacity-100 transition-all duration-200 shadow-elevation-3 flex items-center justify-center backdrop-blur-md"
      >
        <ChevronRight class="w-6 h-6" />
      </button>
    </div>
  </section>
</template>
