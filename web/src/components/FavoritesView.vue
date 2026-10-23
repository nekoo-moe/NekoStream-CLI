<script setup lang="ts">
import { ref, computed, onMounted, watch } from 'vue'
import {
  Bookmark,
  Clock,
  Plus,
  Search,
  X,
  Play,
  RotateCcw,
  LogIn,
  ChevronLeft,
  ChevronRight,
} from 'lucide-vue-next'
import { fetchUserFavorites } from '../lib/api'
import type { UserFavoriteItem, AuthStatus } from '../types/anime'

const props = defineProps<{
  authStatus: AuthStatus | null
}>()

const emit = defineEmits<{
  (e: 'selectAnime', anime: { id: string; title: string }): void
  (e: 'openLogin'): void
}>()

const activeSort = ref<'default' | 'added'>('default')
const currentPage = ref(1)
const totalPages = ref(1)
const totalCount = ref(0)
const items = ref<UserFavoriteItem[]>([])
const isLoading = ref(false)
const searchQuery = ref('')

async function loadFavorites() {
  if (!props.authStatus?.loggedIn) return
  isLoading.value = true
  try {
    const res = await fetchUserFavorites(currentPage.value, activeSort.value)
    if (res.success) {
      items.value = res.items
      totalPages.value = res.totalPages || 1
      totalCount.value = res.totalCount || items.value.length
    }
  } catch (err) {
    console.error('Lỗi tải tủ phim:', err)
  } finally {
    isLoading.value = false
  }
}

watch(activeSort, () => {
  currentPage.value = 1
  loadFavorites()
})

watch(() => props.authStatus?.loggedIn, (isLogged) => {
  if (isLogged) loadFavorites()
})

onMounted(() => {
  loadFavorites()
})

// Client-side real-time filter by title
const filteredItems = computed(() => {
  if (!searchQuery.value.trim()) return items.value
  const q = searchQuery.value.toLowerCase().trim()
  return items.value.filter((i) => i.title.toLowerCase().includes(q))
})

function onCardClick(item: UserFavoriteItem) {
  emit('selectAnime', {
    id: item.animeId,
    title: item.title,
  })
}
</script>

<template>
  <div class="w-full max-w-7xl mx-auto px-4 sm:px-8 py-8 flex flex-col gap-6">
    <!-- Unauthenticated State -->
    <div
      v-if="!authStatus?.loggedIn"
      class="w-full py-16 px-6 rounded-3xl bg-md-surface-container border border-md-outline-variant/30 flex flex-col items-center justify-center text-center gap-4 view-enter"
    >
      <div class="w-16 h-16 rounded-full bg-md-secondary-container text-md-on-secondary-container flex items-center justify-center">
        <Bookmark class="w-7 h-7" />
      </div>
      <div class="space-y-1">
        <h3 class="text-lg font-bold text-md-on-surface font-sans">Tủ phim</h3>
        <p class="text-sm text-md-on-surface-variant max-w-md">
          Đăng nhập vào tài khoản AnimeVietsub để đồng bộ toàn bộ anime đã lưu của bạn.
        </p>
      </div>
      <button
        @click="emit('openLogin')"
        class="mt-2 px-6 py-3 rounded-full bg-md-primary hover:bg-md-primary/90 text-md-on-primary font-semibold text-sm shadow-elevation-1 flex items-center gap-2 transition-transform hover:scale-105 active:scale-95 cursor-pointer"
      >
        <LogIn class="w-4 h-4" />
        <span>Đăng nhập</span>
      </button>
    </div>

    <!-- Authenticated Favorites View -->
    <template v-else>
      <!-- Header: quiet, one accent, no shouting. -->
      <div class="flex flex-col gap-5">
        <div class="flex flex-wrap items-end justify-between gap-4">
          <div class="space-y-1">
            <div class="flex items-center gap-3">
              <h1 class="text-2xl font-bold text-md-on-surface tracking-tight font-sans">Tủ phim</h1>
              <span class="px-2.5 py-0.5 rounded-full text-xs font-mono font-bold bg-md-secondary-container text-md-on-secondary-container">
                {{ totalCount || items.length }}
              </span>
            </div>
            <p class="text-sm text-md-on-surface-variant">
              Danh sách yêu thích đồng bộ từ AnimeVietsub
              <span v-if="authStatus?.username" class="font-mono text-md-on-surface-variant/70">
                · {{ authStatus.username.startsWith('@') ? authStatus.username : '@' + authStatus.username }}
              </span>
            </p>
          </div>

          <!-- Refresh Button -->
          <button
            @click="loadFavorites"
            :disabled="isLoading"
            class="px-3.5 py-2 rounded-full bg-md-surface-container border border-md-outline-variant/30 text-xs font-semibold text-md-on-surface-variant hover:text-md-on-surface hover:bg-md-surface-container-high flex items-center gap-2 transition-colors cursor-pointer disabled:opacity-50"
            title="Làm mới"
          >
            <RotateCcw :class="['w-3.5 h-3.5', isLoading ? 'animate-spin' : '']" />
            <span class="hidden sm:inline">Làm mới</span>
          </button>
        </div>

        <!-- Search Field (M3 outlined) -->
        <div class="relative w-full max-w-xl">
          <div class="flex items-center gap-3 px-4 py-3 rounded-2xl bg-md-surface-container border border-md-outline-variant/30 focus-within:border-md-primary transition-colors">
            <Search class="w-4 h-4 text-md-on-surface-variant shrink-0" />
            <input
              v-model="searchQuery"
              type="text"
              placeholder="Tìm phim trong tủ..."
              class="w-full bg-transparent text-sm text-md-on-surface placeholder-md-on-surface-variant/60 focus:outline-none font-sans"
            />
            <button
              v-if="searchQuery"
              @click="searchQuery = ''"
              class="text-md-on-surface-variant hover:text-md-on-surface cursor-pointer"
            >
              <X class="w-4 h-4" />
            </button>
          </div>
        </div>

        <!-- Sort: M3 filter chips, tonal when selected -->
        <div class="flex items-center gap-2">
          <button
            @click="activeSort = 'default'"
            :class="[
              'inline-flex items-center gap-2 h-9 px-4 rounded-full text-xs font-semibold transition-all cursor-pointer select-none border',
              activeSort === 'default'
                ? 'bg-md-secondary-container text-md-on-secondary-container border-transparent font-bold'
                : 'bg-md-surface-container text-md-on-surface-variant hover:text-md-on-surface hover:bg-md-surface-container-high border-md-outline-variant/30'
            ]"
          >
            <Clock class="w-3.5 h-3.5" />
            <span>Mới cập nhật</span>
          </button>

          <button
            @click="activeSort = 'added'"
            :class="[
              'inline-flex items-center gap-2 h-9 px-4 rounded-full text-xs font-semibold transition-all cursor-pointer select-none border',
              activeSort === 'added'
                ? 'bg-md-secondary-container text-md-on-secondary-container border-transparent font-bold'
                : 'bg-md-surface-container text-md-on-surface-variant hover:text-md-on-surface hover:bg-md-surface-container-high border-md-outline-variant/30'
            ]"
          >
            <Plus class="w-3.5 h-3.5" />
            <span>Mới thêm</span>
          </button>
        </div>
      </div>

      <!-- Loading: skeleton grid, same shape as the content it replaces -->
      <div v-if="isLoading" class="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 gap-4 sm:gap-6">
        <div
          v-for="i in 10"
          :key="i"
          class="w-full aspect-[2/3] rounded-2xl skeleton-shimmer border border-md-outline-variant/20"
        />
      </div>

      <!-- Empty State -->
      <div
        v-else-if="filteredItems.length === 0"
        class="w-full py-16 flex flex-col items-center gap-3 text-center"
      >
        <div class="w-14 h-14 rounded-full bg-md-surface-container flex items-center justify-center text-md-on-surface-variant">
          <Bookmark class="w-6 h-6" />
        </div>
        <p class="text-sm text-md-on-surface-variant">
          {{ searchQuery ? 'Không tìm thấy anime phù hợp trong tủ phim.' : 'Tủ phim hiện đang trống.' }}
        </p>
      </div>

      <!-- Anime Grid -->
      <div v-else class="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 gap-4 sm:gap-6 stagger-reveal">
        <div
          v-for="(item, i) in filteredItems"
          :key="item.animeId"
          :style="{ '--stagger-i': i }"
          @click="onCardClick(item)"
          class="group relative flex flex-col rounded-2xl bg-md-surface-container overflow-hidden border border-md-outline-variant/30 hover:border-md-primary/50 transition-all duration-300 hover:-translate-y-1 hover:shadow-elevation-3 cursor-pointer"
        >
          <!-- Poster -->
          <div class="relative aspect-[2/3] w-full overflow-hidden bg-md-surface-container-high">
            <img
              :src="item.thumbnail"
              :alt="item.title"
              loading="lazy"
              class="w-full h-full object-cover transition-transform duration-500 group-hover:scale-105"
            />

            <!-- Status badge: neutral tonal, sits on the poster -->
            <div
              v-if="item.status"
              class="absolute top-2 right-2 px-2 py-0.5 rounded-md bg-md-surface-container-highest/95 text-md-on-surface text-[10px] font-mono font-bold uppercase shadow-elevation-1 tracking-wider"
            >
              {{ item.status }}
            </div>

            <!-- Hover play affordance -->
            <div class="absolute inset-0 bg-gradient-to-t from-black/70 via-transparent to-transparent opacity-0 group-hover:opacity-100 transition-opacity flex items-center justify-center">
              <div class="w-12 h-12 rounded-full bg-md-primary text-md-on-primary flex items-center justify-center shadow-elevation-2 transform scale-75 group-hover:scale-100 transition-transform">
                <Play class="w-5 h-5 fill-current ml-0.5" />
              </div>
            </div>
          </div>

          <!-- Card content -->
          <div class="p-3 flex flex-col gap-1.5 flex-1 justify-between">
            <div>
              <h3
                class="text-xs sm:text-sm font-bold text-md-on-surface line-clamp-1 group-hover:text-md-primary transition-colors font-sans"
                :title="item.title"
              >
                {{ item.title }}
              </h3>
              <p v-if="item.year" class="text-[11px] font-mono text-md-on-surface-variant/80">
                {{ item.year }}
              </p>
            </div>

            <!-- Quiet meta lines -->
            <div class="space-y-1 pt-1 border-t border-md-outline-variant/15 text-[10px] font-mono text-md-on-surface-variant">
              <div v-if="item.savedTime" class="flex items-center gap-1.5">
                <Bookmark class="w-3 h-3 shrink-0 opacity-70" />
                <span class="line-clamp-1">{{ item.savedTime }}</span>
              </div>
              <div v-if="item.updatedTime" class="flex items-center gap-1.5">
                <Clock class="w-3 h-3 shrink-0 opacity-70" />
                <span class="line-clamp-1">{{ item.updatedTime }}</span>
              </div>
            </div>
          </div>
        </div>
      </div>

      <!-- Pagination -->
      <div v-if="totalPages > 1" class="flex items-center justify-center gap-2 pt-6">
        <button
          @click="currentPage--; loadFavorites()"
          :disabled="currentPage <= 1 || isLoading"
          class="px-3 py-2 rounded-full bg-md-surface-container border border-md-outline-variant/30 text-xs text-md-on-surface hover:bg-md-surface-container-high disabled:opacity-40 cursor-pointer transition-colors"
        >
          <ChevronLeft class="w-4 h-4" />
        </button>

        <span class="text-xs font-mono text-md-on-surface-variant px-3">
          Trang {{ currentPage }} / {{ totalPages }}
        </span>

        <button
          @click="currentPage++; loadFavorites()"
          :disabled="currentPage >= totalPages || isLoading"
          class="px-3 py-2 rounded-full bg-md-surface-container border border-md-outline-variant/30 text-xs text-md-on-surface hover:bg-md-surface-container-high disabled:opacity-40 cursor-pointer transition-colors"
        >
          <ChevronRight class="w-4 h-4" />
        </button>
      </div>
    </template>
  </div>
</template>
