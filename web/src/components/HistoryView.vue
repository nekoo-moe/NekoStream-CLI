<script setup lang="ts">
import { ref, onMounted, watch } from 'vue'
import {
  Clock,
  Play,
  RotateCcw,
  LogIn,
  ChevronLeft,
  ChevronRight,
  History,
  Info,
} from 'lucide-vue-next'
import { fetchHistory } from '../lib/api'
import type { UserFavoriteItem, HistoryItem, AuthStatus } from '../types/anime'

const props = defineProps<{
  authStatus: AuthStatus | null
}>()

const emit = defineEmits<{
  (e: 'selectAnime', anime: { id: string; title: string }): void
  (e: 'resumeWatch', anime: { id: string; title: string; episodeNumber?: number; episodeTitle?: string; resumeUrl?: string }): void
  (e: 'openLogin'): void
}>()

const currentPage = ref(1)
const totalPages = ref(1)
const totalCount = ref(0)
const isAvs = ref(false)
const historyItems = ref<(UserFavoriteItem | HistoryItem)[]>([])
const isLoading = ref(false)

async function loadHistory() {
  isLoading.value = true
  try {
    const res = await fetchHistory(currentPage.value)
    isAvs.value = res.isAvs
    historyItems.value = res.history || []
    totalPages.value = res.totalPages || 1
    totalCount.value = res.totalCount || historyItems.value.length
  } catch (err) {
    console.error('Lỗi tải lịch sử xem:', err)
  } finally {
    isLoading.value = false
  }
}

watch(() => props.authStatus?.loggedIn, () => {
  currentPage.value = 1
  loadHistory()
})

onMounted(() => {
  loadHistory()
})

function onCardClick(item: any) {
  emit('selectAnime', {
    id: item.animeId,
    title: item.title || item.animeTitle,
  })
}

function onResumeClick(item: any) {
  emit('resumeWatch', {
    id: item.animeId,
    title: item.title || item.animeTitle,
    episodeNumber: item.episodeNumber,
    episodeTitle: item.episodeTitle,
    resumeUrl: item.resumeUrl,
  })
}
</script>

<template>
  <div class="w-full max-w-7xl mx-auto px-4 sm:px-8 py-8 flex flex-col gap-6">
    <!-- Header -->
    <div class="flex flex-col gap-5">
      <div class="flex flex-wrap items-end justify-between gap-4">
        <div class="space-y-1">
          <div class="flex items-center gap-3">
            <h1 class="text-2xl font-bold text-md-on-surface tracking-tight font-sans">Lịch sử xem</h1>
            <span class="px-2.5 py-0.5 rounded-full text-xs font-mono font-bold bg-md-secondary-container text-md-on-secondary-container">
              {{ totalCount || historyItems.length }}
            </span>
          </div>
          <p class="text-sm text-md-on-surface-variant">
            {{ isAvs ? 'Đồng bộ từ tài khoản AnimeVietsub' : 'Lịch sử xem trên thiết bị này' }}
          </p>
        </div>

        <!-- Refresh Button -->
        <button
          @click="loadHistory"
          :disabled="isLoading"
          class="px-3.5 py-2 rounded-full bg-md-surface-container border border-md-outline-variant/30 text-xs font-semibold text-md-on-surface-variant hover:text-md-on-surface hover:bg-md-surface-container-high flex items-center gap-2 transition-colors cursor-pointer disabled:opacity-50"
          title="Làm mới"
        >
          <RotateCcw :class="['w-3.5 h-3.5', isLoading ? 'animate-spin' : '']" />
          <span class="hidden sm:inline">Làm mới</span>
        </button>
      </div>

      <!-- Storage notice: one quiet tonal banner for both modes -->
      <div class="p-3.5 sm:p-4 rounded-2xl bg-md-secondary-container/60 text-md-on-secondary-container flex items-center justify-between gap-3 text-xs">
        <div class="flex items-center gap-2.5 min-w-0">
          <component :is="isAvs ? Clock : Info" class="w-4 h-4 shrink-0" />
          <span class="truncate">
            {{ isAvs ? 'Lịch sử xem lưu trực tiếp trên tài khoản AnimeVietsub.' : 'Đăng nhập để đồng bộ lịch sử xem lên tài khoản AnimeVietsub.' }}
          </span>
        </div>

        <button
          v-if="!authStatus?.loggedIn"
          @click="emit('openLogin')"
          class="px-3 py-1.5 rounded-full bg-md-secondary-container hover:bg-md-primary hover:text-md-on-primary font-semibold text-[11px] transition-colors shrink-0 cursor-pointer"
        >
          Đăng nhập
        </button>
      </div>

      <!-- Section Title -->
      <div class="flex items-center gap-2 border-b border-md-outline-variant/20 pb-3">
        <History class="w-4 h-4 text-md-on-surface-variant" />
        <h2 class="text-sm font-semibold text-md-on-surface font-sans">
          {{ isAvs ? 'Hôm nay & Gần đây' : 'Danh sách đã xem' }}
        </h2>
      </div>
    </div>

    <!-- Loading: skeleton grid -->
    <div v-if="isLoading" class="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 gap-4 sm:gap-6">
      <div
        v-for="i in 10"
        :key="i"
        class="w-full aspect-[2/3] rounded-2xl skeleton-shimmer border border-md-outline-variant/20"
      />
    </div>

    <!-- Empty State -->
    <div
      v-else-if="historyItems.length === 0"
      class="w-full py-16 flex flex-col items-center gap-3 text-center"
    >
      <div class="w-14 h-14 rounded-full bg-md-surface-container flex items-center justify-center text-md-on-surface-variant">
        <History class="w-6 h-6" />
      </div>
      <p class="text-sm text-md-on-surface-variant">Chưa có anime nào trong lịch sử xem.</p>
    </div>

    <!-- Anime Grid -->
    <div v-else class="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 gap-4 sm:gap-6 stagger-reveal">
      <div
        v-for="(item, i) in (historyItems as any[])"
        :key="item.animeId"
        :style="{ '--stagger-i': i }"
        class="group relative flex flex-col rounded-2xl bg-md-surface-container overflow-hidden border border-md-outline-variant/30 hover:border-md-primary/50 transition-all duration-300 hover:-translate-y-1 hover:shadow-elevation-3"
      >
        <!-- Poster -->
        <div
          @click="onCardClick(item)"
          class="relative aspect-[2/3] w-full overflow-hidden bg-md-surface-container-high cursor-pointer"
        >
          <img
            v-if="item.thumbnail"
            :src="item.thumbnail"
            :alt="item.title || item.animeTitle"
            loading="lazy"
            class="w-full h-full object-cover transition-transform duration-500 group-hover:scale-105"
          />

          <!-- Episode / status badge: neutral tonal -->
          <div
            v-if="item.status || item.episodeTitle"
            class="absolute top-2 right-2 px-2 py-0.5 rounded-md bg-md-surface-container-highest/95 text-md-on-surface text-[10px] font-mono font-bold uppercase shadow-elevation-1 tracking-wider"
          >
            {{ item.status || item.episodeTitle }}
          </div>

          <!-- Hover play affordance -->
          <div class="absolute inset-0 bg-gradient-to-t from-black/70 via-transparent to-transparent opacity-0 group-hover:opacity-100 transition-opacity flex items-center justify-center">
            <div class="w-12 h-12 rounded-full bg-md-primary text-md-on-primary flex items-center justify-center shadow-elevation-2 transform scale-75 group-hover:scale-100 transition-transform">
              <Play class="w-5 h-5 fill-current ml-0.5" />
            </div>
          </div>
        </div>

        <!-- Content & action -->
        <div class="p-3 flex flex-col gap-2 flex-1 justify-between">
          <div @click="onCardClick(item)" class="cursor-pointer">
            <h3
              class="text-xs sm:text-sm font-bold text-md-on-surface line-clamp-1 group-hover:text-md-primary transition-colors font-sans"
              :title="item.title || item.animeTitle"
            >
              {{ item.title || item.animeTitle }}
            </h3>

            <div class="flex items-center gap-1.5 text-[11px] font-mono text-md-on-surface-variant/80 pt-1">
              <Clock class="w-3 h-3 shrink-0 opacity-70" />
              <span class="line-clamp-1">{{ item.watchedTime || (item.timestamp ? new Date(item.timestamp).toLocaleDateString('vi-VN') : 'Gần đây') }}</span>
            </div>
          </div>

          <!-- Resume: tonal button, fills with primary on hover -->
          <button
            @click="onResumeClick(item)"
            class="w-full py-2 px-3 rounded-xl bg-md-secondary-container text-md-on-secondary-container hover:bg-md-primary hover:text-md-on-primary font-semibold text-xs flex items-center justify-center gap-1.5 transition-all hover:scale-[1.02] active:scale-[0.98] cursor-pointer"
          >
            <Play class="w-3 h-3 fill-current shrink-0" />
            <span class="line-clamp-1">Xem tiếp {{ item.episodeTitle || 'Tập 01' }}</span>
          </button>
        </div>
      </div>
    </div>

    <!-- Pagination for AVS History -->
    <div v-if="totalPages > 1" class="flex items-center justify-center gap-2 pt-6">
      <button
        @click="currentPage--; loadHistory()"
        :disabled="currentPage <= 1 || isLoading"
        class="px-3 py-2 rounded-full bg-md-surface-container border border-md-outline-variant/30 text-xs text-md-on-surface hover:bg-md-surface-container-high disabled:opacity-40 cursor-pointer transition-colors"
      >
        <ChevronLeft class="w-4 h-4" />
      </button>

      <span class="text-xs font-mono text-md-on-surface-variant px-3">
        Trang {{ currentPage }} / {{ totalPages }}
      </span>

      <button
        @click="currentPage++; loadHistory()"
        :disabled="currentPage >= totalPages || isLoading"
        class="px-3 py-2 rounded-full bg-md-surface-container border border-md-outline-variant/30 text-xs text-md-on-surface hover:bg-md-surface-container-high disabled:opacity-40 cursor-pointer transition-colors"
      >
        <ChevronRight class="w-4 h-4" />
      </button>
    </div>
  </div>
</template>
