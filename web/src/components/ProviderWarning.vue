<script setup lang="ts">
import { AlertTriangle, ArrowRight } from 'lucide-vue-next'

defineProps<{
  provider: string
}>()

const emit = defineEmits<{
  (e: 'switch', target: string): void
}>()
</script>

<template>
  <div
    v-if="provider === 'anime47' || provider === 'animehay'"
    class="mx-auto max-w-7xl px-4 sm:px-6 lg:px-8 mt-24 mb-6 transition-all duration-300"
  >
    <div
      class="flex flex-col sm:flex-row items-start sm:items-center justify-between gap-4 p-4 sm:p-5 rounded-2xl bg-rose/15 border border-rose/30 backdrop-blur-md shadow-lg shadow-rose/5"
    >
      <div class="flex items-center gap-3.5">
        <div class="p-2.5 rounded-full bg-rose/20 text-rose shrink-0">
          <AlertTriangle class="w-5 h-5" />
        </div>
        <p class="text-sm sm:text-base text-cream font-medium leading-relaxed">
          Provider này có thể không còn hoạt động đúng chức năng, khuyên bạn chuyển sang sử dụng
          <span class="text-accent font-semibold">AnimeVietsub Provider</span> để có trải nghiệm tốt nhất.
        </p>
      </div>

      <button
        @click="emit('switch', 'animevietsub')"
        class="shrink-0 inline-flex items-center gap-2 px-5 py-2.5 rounded-full bg-rose hover:bg-rose/80 text-cream text-sm font-semibold transition-transform duration-200 hover:scale-105 active:scale-95 shadow-md shadow-rose/20"
      >
        <span>Chuyển sang AnimeVietsub</span>
        <ArrowRight class="w-4 h-4" />
      </button>
    </div>
  </div>
</template>

