<script setup lang="ts">
import { Play, Clock } from 'lucide-vue-next'
import type { HistoryItem } from '../types/anime'

defineProps<{
  items: HistoryItem[]
}>()

const emit = defineEmits<{
  (e: 'play', item: HistoryItem): void
}>()
</script>

<template>
  <div v-if="items && items.length > 0" class="my-8 max-w-7xl mx-auto px-4 sm:px-8">
    <div class="flex items-center gap-2 mb-4">
      <Clock class="w-5 h-5 text-accent" />
      <h2 class="text-xl sm:text-2xl font-bold text-cream tracking-tight font-sans">
        Tiếp tục xem
      </h2>
    </div>

    <div class="flex gap-4 sm:gap-6 overflow-x-auto py-2 no-scrollbar" style="scrollbar-width: none;">
      <div
        v-for="item in items"
        :key="item.animeId + item.episodeId"
        @click="emit('play', item)"
        class="flex-none w-[220px] sm:w-[260px] cursor-pointer rounded-2xl bg-bg-2 border border-cream/10 p-3.5 space-y-3 hover:border-accent/40 transition-all duration-300 hover:scale-[1.02] group"
      >
        <div class="flex items-start justify-between gap-2">
          <div class="space-y-0.5">
            <h3 class="text-sm font-semibold text-cream line-clamp-1 group-hover:text-accent transition-colors font-sans">
              {{ item.animeTitle }}
            </h3>
            <p class="text-xs font-mono text-cream-75">
              {{ item.episodeTitle || 'Tập đã xem' }}
            </p>
          </div>
          <button class="p-2 rounded-full bg-accent/20 text-accent group-hover:bg-accent group-hover:text-bg transition-colors shrink-0">
            <Play class="w-4 h-4 fill-current" />
          </button>
        </div>

        <!-- Progress Bar Indicator -->
        <div class="w-full h-1.5 rounded-full bg-bg-3 overflow-hidden">
          <div class="h-full bg-accent rounded-full w-2/3" />
        </div>
      </div>
    </div>
  </div>
</template>

