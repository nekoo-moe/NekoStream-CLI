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
    <!-- Header -->
    <div class="flex items-center gap-2.5 mb-4">
      <div class="p-1.5 rounded-lg bg-md-primary/15 text-md-primary">
        <Clock class="w-5 h-5" />
      </div>
      <h2 class="text-xl sm:text-2xl font-bold text-md-on-surface tracking-tight font-sans">
        Tiếp tục xem
      </h2>
    </div>

    <!-- 16:9 Landscape Cards Track (Emby / Stremio style) -->
    <div class="flex gap-4 sm:gap-6 overflow-x-auto py-2 no-scrollbar" style="scrollbar-width: none;">
      <div
        v-for="item in items"
        :key="item.animeId + item.episodeId"
        @click="emit('play', item)"
        class="flex-none w-[260px] sm:w-[300px] cursor-pointer rounded-2xl bg-md-surface-container border border-md-outline-variant/30 overflow-hidden hover:border-md-primary/60 transition-all duration-300 hover:scale-[1.02] hover:shadow-elevation-3 group"
      >
        <!-- Card Body -->
        <div class="p-4 space-y-3">
          <div class="flex items-start justify-between gap-3">
            <div class="space-y-1">
              <h3 class="text-sm font-bold text-md-on-surface line-clamp-1 group-hover:text-md-primary transition-colors font-sans">
                {{ item.animeTitle }}
              </h3>
              <p class="text-xs font-mono text-md-on-surface-variant flex items-center gap-2">
                <span class="px-2 py-0.5 rounded-md bg-md-surface-container-high text-md-primary font-semibold">
                  {{ item.episodeTitle || 'Đang xem' }}
                </span>
                <span class="capitalize text-[11px]">{{ item.provider }}</span>
              </p>
            </div>

            <button
              class="w-10 h-10 rounded-full bg-md-primary-container text-md-on-primary-container group-hover:bg-md-primary group-hover:text-md-on-primary flex items-center justify-center shrink-0 transition-colors shadow-sm"
              title="Xem tiếp"
            >
              <Play class="w-4 h-4 fill-current ml-0.5" />
            </button>
          </div>

          <!-- Progress Bar at bottom of card -->
          <div class="w-full h-1.5 rounded-full bg-md-surface-container-highest overflow-hidden">
            <div class="h-full bg-md-primary rounded-full w-3/5" />
          </div>
        </div>
      </div>
    </div>
  </div>
</template>
