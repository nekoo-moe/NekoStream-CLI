<script setup lang="ts">
import { ref, computed, onMounted, watch } from 'vue'
import {
  Bookmark,
  Clock,
  Sparkles,
  Zap,
  Plus,
  Search,
  X,
  Play,
  RotateCcw,
  Loader2,
  LogIn,
  ChevronLeft,
  ChevronRight,
  Heart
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
const headerTitle = ref('')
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
      if (res.headerTitle) headerTitle.value = res.headerTitle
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
  <div class="w-full max-w-7xl mx-auto px-4 sm:px-8 py-8 flex flex-col gap-8 animate-fade-in">
    <!-- Unauthenticated State -->
    <div
      v-if="!authStatus?.loggedIn"
      class="w-full py-16 px-6 rounded-3xl bg-md-surface-container border border-md-outline-variant/30 flex flex-col items-center justify-center text-center gap-4"
    >
      <div class="w-16 h-16 rounded-3xl bg-rose/15 text-rose flex items-center justify-center shadow-elevation-1">
        <Heart class="w-8 h-8" />
      </div>
      <div class="space-y-1">
        <h3 class="text-xl font-bold text-md-on-surface font-sans">
          Tủ phim AnimeVietsub
        </h3>
        <p class="text-sm text-md-on-surface-variant max-w-md">
          Đăng nhập vào tài khoản AnimeVietsub của bạn để xem và đồng bộ toàn bộ anime đã lưu trong tủ phim.
        </p>
      </div>
      <button
        @click="emit('openLogin')"
        class="mt-2 px-6 py-3 rounded-2xl bg-gradient-to-r from-rose to-orange hover:from-rose/90 hover:to-orange/90 text-white font-bold text-sm shadow-elevation-2 flex items-center gap-2 transition-transform hover:scale-105 active:scale-95 cursor-pointer"
      >
        <LogIn class="w-4 h-4" />
        <span>Đăng nhập tài khoản ngay</span>
      </button>
    </div>

    <!-- Authenticated Favorites View -->
    <template v-else>
      <!-- Header Banner (matching Image 3) -->
      <div class="flex flex-col gap-4">
        <div class="flex flex-wrap items-center justify-between gap-4">
          <div class="space-y-1">
            <h1 class="text-xl sm:text-2xl font-black uppercase tracking-tight text-md-on-surface font-sans flex flex-wrap items-center gap-2">
              <span>TỦ PHIM CỦA</span>
              <span class="text-rose font-bold">{{ authStatus?.userDisplayName || 'BẠN' }}</span>
              <span>TẠI ANIMEV オー</span>
              <span class="text-md-on-surface-variant font-normal">- ĐÃ LƯU</span>
              <span class="px-2.5 py-0.5 rounded-full bg-rose/20 text-rose font-mono font-black text-lg">
                {{ totalCount || items.length }}
              </span>
              <span>ANIME</span>
            </h1>
            <p class="text-xs text-md-on-surface-variant font-mono flex items-center gap-2">
              <span v-if="authStatus?.username" class="text-md-primary font-bold">{{ authStatus.username.startsWith('@') ? authStatus.username : '@' + authStatus.username }} •</span>
              <span>Danh sách anime yêu thích được đồng bộ trực tiếp từ AnimeVietsub</span>
            </p>
          </div>

          <!-- Refresh Button -->
          <button
            @click="loadFavorites"
            :disabled="isLoading"
            class="px-3.5 py-2 rounded-xl bg-md-surface-container border border-md-outline-variant/30 text-xs font-mono font-semibold text-md-on-surface-variant hover:text-md-on-surface flex items-center gap-2 transition-colors cursor-pointer disabled:opacity-50"
            title="Làm mới"
          >
            <RotateCcw :class="['w-3.5 h-3.5', isLoading ? 'animate-spin' : '']" />
            <span class="hidden sm:inline">Làm mới</span>
          </button>
        </div>

        <!-- Search Box (matching Image 3: "Tìm phim trong tủ...") -->
        <div class="relative w-full">
          <div class="flex items-center gap-3 px-4 py-3 rounded-2xl bg-md-surface-container border border-md-outline-variant/30 focus-within:border-md-primary shadow-elevation-1 transition-all">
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

        <!-- Sort Filter Tabs (matching Image 3: MỚI UPDATE vs MỚI THÊM) -->
        <div class="flex items-center gap-2 border-b border-md-outline-variant/20 pb-3">
          <button
            @click="activeSort = 'default'"
            :class="[
              'inline-flex items-center gap-2 px-4 py-2 rounded-xl text-xs font-bold font-mono tracking-wide transition-all cursor-pointer select-none',
              activeSort === 'default'
                ? 'bg-gradient-to-r from-rose to-orange text-white shadow-elevation-1'
                : 'bg-md-surface-container text-md-on-surface-variant hover:text-md-on-surface hover:bg-md-surface-container-high'
            ]"
          >
            <Zap class="w-3.5 h-3.5" />
            <span>MỚI UPDATE</span>
          </button>

          <button
            @click="activeSort = 'added'"
            :class="[
              'inline-flex items-center gap-2 px-4 py-2 rounded-xl text-xs font-bold font-mono tracking-wide transition-all cursor-pointer select-none',
              activeSort === 'added'
                ? 'bg-gradient-to-r from-rose to-orange text-white shadow-elevation-1'
                : 'bg-md-surface-container text-md-on-surface-variant hover:text-md-on-surface hover:bg-md-surface-container-high'
            ]"
          >
            <Plus class="w-3.5 h-3.5" />
            <span>MỚI THÊM</span>
          </button>
        </div>
      </div>

      <!-- Loading State -->
      <div v-if="isLoading" class="w-full py-20 flex flex-col items-center justify-center gap-3">
        <Loader2 class="w-8 h-8 animate-spin text-rose" />
        <span class="text-xs font-mono text-md-on-surface-variant">Đang tải tủ phim AnimeVietsub...</span>
      </div>

      <!-- Empty State -->
      <div
        v-else-if="filteredItems.length === 0"
        class="w-full py-16 text-center text-sm text-md-on-surface-variant font-mono bg-md-surface-container/50 rounded-2xl"
      >
        {{ searchQuery ? 'Không tìm thấy anime nào phù hợp trong tủ phim' : 'Tủ phim hiện đang trống' }}
      </div>

      <!-- Anime Grid (matching Image 3) -->
      <div v-else class="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 gap-4 sm:gap-6">
        <div
          v-for="item in filteredItems"
          :key="item.animeId"
          @click="onCardClick(item)"
          class="group relative flex flex-col rounded-2xl bg-md-surface-container overflow-hidden border border-md-outline-variant/30 hover:border-md-primary/50 transition-all duration-300 hover:-translate-y-1 hover:shadow-elevation-3 cursor-pointer"
        >
          <!-- Poster Thumbnail Image Container -->
          <div class="relative aspect-[2/3] w-full overflow-hidden bg-md-surface-container-high">
            <img
              :src="item.thumbnail"
              :alt="item.title"
              loading="lazy"
              class="w-full h-full object-cover transition-transform duration-500 group-hover:scale-105"
            />

            <!-- Top Right Episode Badge (e.g. TẬP 03, HOÀN TẤT) -->
            <div
              v-if="item.status"
              class="absolute top-2 right-2 px-2 py-0.5 rounded-md bg-rose text-white text-[10px] font-mono font-extrabold uppercase shadow-elevation-2 tracking-wider"
            >
              {{ item.status }}
            </div>

            <!-- Gradient Shadow Overlay on Hover -->
            <div class="absolute inset-0 bg-gradient-to-t from-black/80 via-transparent to-transparent opacity-0 group-hover:opacity-100 transition-opacity flex items-center justify-center">
              <div class="w-12 h-12 rounded-full bg-rose text-white flex items-center justify-center shadow-elevation-2 transform scale-75 group-hover:scale-100 transition-transform">
                <Play class="w-5 h-5 fill-current ml-0.5" />
              </div>
            </div>
          </div>

          <!-- Card Content Info (matching Image 3) -->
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

            <!-- Image 3 Info Lines -->
            <div class="space-y-1 pt-1 border-t border-md-outline-variant/15 text-[10px] font-mono">
              <!-- Info 1: Saved time (e.g. Lưu 2 tuần trước) -->
              <div v-if="item.savedTime" class="flex items-center gap-1.5 text-md-on-surface-variant">
                <Bookmark class="w-3 h-3 text-amber-400 shrink-0" />
                <span class="line-clamp-1">{{ item.savedTime }}</span>
              </div>

              <!-- Info 2: Update time (e.g. Mới update 1 giờ trước) -->
              <div v-if="item.updatedTime" class="flex items-center gap-1.5 text-rose font-semibold">
                <Clock class="w-3 h-3 text-rose shrink-0" />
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
          class="px-3 py-2 rounded-xl bg-md-surface-container border border-md-outline-variant/30 text-xs font-mono text-md-on-surface disabled:opacity-40 cursor-pointer"
        >
          <ChevronLeft class="w-4 h-4" />
        </button>

        <span class="text-xs font-mono text-md-on-surface-variant px-3">
          Trang {{ currentPage }} / {{ totalPages }}
        </span>

        <button
          @click="currentPage++; loadFavorites()"
          :disabled="currentPage >= totalPages || isLoading"
          class="px-3 py-2 rounded-xl bg-md-surface-container border border-md-outline-variant/30 text-xs font-mono text-md-on-surface disabled:opacity-40 cursor-pointer"
        >
          <ChevronRight class="w-4 h-4" />
        </button>
      </div>
    </template>
  </div>
</template>

