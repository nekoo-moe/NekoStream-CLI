<script setup lang="ts">
import { ref, computed, onMounted, watch } from 'vue'
import {
  Clock,
  Play,
  RotateCcw,
  Loader2,
  LogIn,
  Info,
  ChevronLeft,
  ChevronRight,
  History,
  Trash2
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
  <div class="w-full max-w-7xl mx-auto px-4 sm:px-8 py-8 flex flex-col gap-8 animate-fade-in">
    <!-- Header Banner (matching Image 2) -->
    <div class="flex flex-col gap-4">
      <div class="flex flex-wrap items-center justify-between gap-4">
        <div class="space-y-1">
          <h1 class="text-xl sm:text-2xl font-black uppercase tracking-tight text-md-on-surface font-sans flex flex-wrap items-center gap-2">
            <span>LỊCH SỬ XEM CỦA</span>
            <span class="text-rose font-bold">{{ authStatus?.userDisplayName || 'BẠN' }}</span>
            <span class="text-md-on-surface-variant font-normal">- BẠN ĐÃ XEM</span>
            <span class="px-2.5 py-0.5 rounded-full bg-rose/20 text-rose font-mono font-black text-lg">
              {{ totalCount || historyItems.length }}
            </span>
            <span>ANIME GẦN ĐÂY</span>
          </h1>
          <p class="text-xs text-md-on-surface-variant font-mono flex items-center gap-2">
            <span v-if="authStatus?.username" class="text-md-primary font-bold">{{ authStatus.username.startsWith('@') ? authStatus.username : '@' + authStatus.username }} •</span>
            <span>{{ isAvs ? 'Lịch sử xem đồng bộ trực tiếp từ tài khoản AnimeVietsub' : 'Lịch sử xem trên thiết bị của bạn' }}</span>
          </p>
        </div>

        <!-- Refresh Button -->
        <button
          @click="loadHistory"
          :disabled="isLoading"
          class="px-3.5 py-2 rounded-xl bg-md-surface-container border border-md-outline-variant/30 text-xs font-mono font-semibold text-md-on-surface-variant hover:text-md-on-surface flex items-center gap-2 transition-colors cursor-pointer disabled:opacity-50"
          title="Làm mới"
        >
          <RotateCcw :class="['w-3.5 h-3.5', isLoading ? 'animate-spin' : '']" />
          <span class="hidden sm:inline">Làm mới</span>
        </button>
      </div>

      <!-- Info Notice (matching Image 2: "LƯU Ý: Lịch sử xem lưu trên tài khoản của bạn") -->
      <div
        :class="[
          'p-3.5 sm:p-4 rounded-2xl border flex items-center justify-between gap-3 text-xs',
          isAvs
            ? 'bg-rose/10 border-rose/30 text-rose-200'
            : 'bg-amber-500/10 border-amber-500/30 text-amber-200'
        ]"
      >
        <div class="flex items-center gap-2.5">
          <Info class="w-4 h-4 shrink-0 text-rose" v-if="isAvs" />
          <Info class="w-4 h-4 shrink-0 text-amber-400" v-else />
          <span>
            <strong class="font-bold">LƯU Ý:</strong>
            {{ isAvs ? 'Lịch sử xem lưu trực tiếp trên tài khoản AnimeVietsub của bạn.' : 'Đăng nhập tài khoản AnimeVietsub để lưu lịch sử xem vĩnh viễn trên server.' }}
          </span>
        </div>

        <button
          v-if="!authStatus?.loggedIn"
          @click="emit('openLogin')"
          class="px-3 py-1 rounded-xl bg-amber-500 text-black font-bold font-mono text-[11px] hover:scale-105 active:scale-95 transition-transform shrink-0 cursor-pointer"
        >
          Đăng nhập ngay
        </button>
      </div>

      <!-- Section Title (matching Image 2: "Hôm nay / Gần đây") -->
      <div class="flex items-center gap-2 pt-2 border-b border-md-outline-variant/20 pb-2">
        <Clock class="w-4 h-4 text-rose" />
        <h2 class="text-sm font-bold font-sans text-md-on-surface">
          {{ isAvs ? 'Hôm nay & Gần đây' : 'Danh sách đã xem' }}
        </h2>
      </div>
    </div>

    <!-- Loading State -->
    <div v-if="isLoading" class="w-full py-20 flex flex-col items-center justify-center gap-3">
      <Loader2 class="w-8 h-8 animate-spin text-rose" />
      <span class="text-xs font-mono text-md-on-surface-variant">Đang tải lịch sử xem...</span>
    </div>

    <!-- Empty State -->
    <div
      v-else-if="historyItems.length === 0"
      class="w-full py-16 text-center text-sm text-md-on-surface-variant font-mono bg-md-surface-container/50 rounded-2xl"
    >
      Chưa có anime nào trong lịch sử xem
    </div>

    <!-- Anime Grid (matching Image 2) -->
    <div v-else class="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 gap-4 sm:gap-6">
      <div
        v-for="item in (historyItems as any[])"
        :key="item.animeId"
        class="group relative flex flex-col rounded-2xl bg-md-surface-container overflow-hidden border border-md-outline-variant/30 hover:border-md-primary/50 transition-all duration-300 hover:-translate-y-1 hover:shadow-elevation-3"
      >
        <!-- Poster Image Container -->
        <div
          @click="onCardClick(item)"
          class="relative aspect-[2/3] w-full overflow-hidden bg-md-surface-container-high cursor-pointer"
        >
          <img
            :src="item.thumbnail || 'https://images.unsplash.com/photo-1578632767115-351597cf2477?w=500&auto=format&fit=crop&q=60'"
            :alt="item.title || item.animeTitle"
            loading="lazy"
            class="w-full h-full object-cover transition-transform duration-500 group-hover:scale-105"
          />

          <!-- Episode Badge (e.g. TẬP 03, HOÀN TẤT) -->
          <div
            v-if="item.status || item.episodeTitle"
            class="absolute top-2 right-2 px-2 py-0.5 rounded-md bg-rose text-white text-[10px] font-mono font-extrabold uppercase shadow-elevation-2 tracking-wider"
          >
            {{ item.status || item.episodeTitle }}
          </div>

          <!-- Play Overlay Icon -->
          <div class="absolute inset-0 bg-gradient-to-t from-black/80 via-transparent to-transparent opacity-0 group-hover:opacity-100 transition-opacity flex items-center justify-center">
            <div class="w-12 h-12 rounded-full bg-rose text-white flex items-center justify-center shadow-elevation-2 transform scale-75 group-hover:scale-100 transition-transform">
              <Play class="w-5 h-5 fill-current ml-0.5" />
            </div>
          </div>
        </div>

        <!-- Content & Action (matching Image 2) -->
        <div class="p-3 flex flex-col gap-2 flex-1 justify-between">
          <div @click="onCardClick(item)" class="cursor-pointer">
            <h3
              class="text-xs sm:text-sm font-bold text-md-on-surface line-clamp-1 group-hover:text-md-primary transition-colors font-sans"
              :title="item.title || item.animeTitle"
            >
              {{ item.title || item.animeTitle }}
            </h3>

            <!-- Watched Time Info (matching Image 2: "đã xem 7 phút trước") -->
            <div class="flex items-center gap-1.5 text-[11px] font-mono text-md-on-surface-variant/80 pt-1">
              <Clock class="w-3 h-3 text-md-on-surface-variant/60 shrink-0" />
              <span class="line-clamp-1">{{ item.watchedTime || (item.timestamp ? new Date(item.timestamp).toLocaleDateString('vi-VN') : 'Gần đây') }}</span>
            </div>
          </div>

          <!-- Resume Action Button (matching Image 2: "▶ Xem tiếp Tập XX") -->
          <button
            @click="onResumeClick(item)"
            class="w-full py-2 px-3 rounded-xl bg-gradient-to-r from-rose to-orange hover:from-rose/90 hover:to-orange/90 text-white font-bold font-mono text-xs shadow-elevation-1 flex items-center justify-center gap-1.5 transition-transform hover:scale-[1.02] active:scale-[0.98] cursor-pointer"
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
        class="px-3 py-2 rounded-xl bg-md-surface-container border border-md-outline-variant/30 text-xs font-mono text-md-on-surface disabled:opacity-40 cursor-pointer"
      >
        <ChevronLeft class="w-4 h-4" />
      </button>

      <span class="text-xs font-mono text-md-on-surface-variant px-3">
        Trang {{ currentPage }} / {{ totalPages }}
      </span>

      <button
        @click="currentPage++; loadHistory()"
        :disabled="currentPage >= totalPages || isLoading"
        class="px-3 py-2 rounded-xl bg-md-surface-container border border-md-outline-variant/30 text-xs font-mono text-md-on-surface disabled:opacity-40 cursor-pointer"
      >
        <ChevronRight class="w-4 h-4" />
      </button>
    </div>
  </div>
</template>

