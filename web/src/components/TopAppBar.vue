<script setup lang="ts">
import { ref, watch } from 'vue'
import { Search, X, Server, Sparkles } from 'lucide-vue-next'
import type { ProviderItem } from '../types/anime'

const props = defineProps<{
  currentProvider: string
  providers: ProviderItem[]
  selectedGenre: string
}>()

const emit = defineEmits<{
  (e: 'search', q: string): void
  (e: 'selectProvider', id: string): void
  (e: 'selectGenre', genre: string): void
}>()

const searchQuery = ref('')
const isSearchFocused = ref(false)
const showProviderMenu = ref(false)

const GENRES = [
  'Tất cả',
  'Hành Động',
  'Phiêu Lưu',
  'Hài Hước',
  'Huyền Ảo',
  'Học Đường',
  'Tình Cảm',
  'Isekai',
  'Đời Thường',
  'Sci-Fi',
]

let timer: ReturnType<typeof setTimeout> | null = null
watch(searchQuery, (val) => {
  if (timer) clearTimeout(timer)
  timer = setTimeout(() => {
    emit('search', val)
  }, 300)
})

function clearSearch() {
  searchQuery.value = ''
  emit('search', '')
}
</script>

<template>
  <header
    class="sticky top-0 z-30 w-full h-18 px-4 sm:px-8 flex items-center justify-between cinema-glass border-b border-md-outline-variant/20 transition-all duration-300"
  >
    <!-- Left: MD3 Search Bar -->
    <div class="flex-1 max-w-xl">
      <div
        :class="[
          'flex items-center gap-3 px-4 py-2.5 rounded-full transition-all duration-200',
          isSearchFocused
            ? 'bg-md-surface-container-highest border border-md-primary shadow-elevation-2'
            : 'bg-md-surface-container-high border border-md-outline-variant/30 hover:bg-md-surface-container-highest'
        ]"
      >
        <Search class="w-4 h-4 text-md-on-surface-variant shrink-0" />
        <input
          v-model="searchQuery"
          @focus="isSearchFocused = true"
          @blur="isSearchFocused = false"
          type="text"
          placeholder="Tìm kiếm anime, diễn viên, thể loại..."
          class="bg-transparent text-sm text-md-on-surface placeholder-md-on-surface-variant/60 focus:outline-none w-full font-sans"
        />
        <button v-if="searchQuery" @click="clearSearch" class="text-md-on-surface-variant hover:text-md-on-surface">
          <X class="w-4 h-4" />
        </button>
      </div>
    </div>

    <!-- Right: Provider Quick Chip & Brand status -->
    <div class="flex items-center gap-3 ml-4">
      <!-- Provider Selector Chip -->
      <div class="relative">
        <button
          @click="showProviderMenu = !showProviderMenu"
          class="flex items-center gap-2 px-3.5 py-1.5 rounded-full bg-md-surface-container-high border border-md-outline-variant/40 hover:border-md-primary text-xs font-mono font-medium text-md-on-surface transition-all duration-200 hover:scale-105 active:scale-95"
        >
          <Server class="w-3.5 h-3.5 text-md-primary" />
          <span class="capitalize">{{ currentProvider }}</span>
          <span
            v-if="currentProvider === 'anime47' || currentProvider === 'animehay'"
            class="w-2 h-2 rounded-full bg-rose animate-ping"
          />
          <span v-else class="w-2 h-2 rounded-full bg-mint" />
        </button>

        <!-- Dropdown Menu -->
        <div
          v-if="showProviderMenu"
          class="absolute right-0 mt-2 w-64 rounded-2xl bg-md-surface-container-high border border-md-outline-variant/40 p-2 shadow-elevation-4 flex flex-col gap-1 z-50 backdrop-blur-2xl"
        >
          <button
            v-for="p in providers"
            :key="p.id"
            @click="emit('selectProvider', p.id); showProviderMenu = false"
            :class="[
              'w-full flex items-center justify-between px-3 py-2 rounded-xl text-left text-xs font-semibold transition-colors',
              currentProvider === p.id
                ? 'bg-md-primary-container text-md-on-primary-container'
                : 'text-md-on-surface hover:bg-md-surface-container-highest'
            ]"
          >
            <span>{{ p.name }}</span>
            <span
              v-if="p.isDeprecated"
              class="px-2 py-0.5 rounded-full text-[9px] bg-rose/20 text-rose font-mono"
            >
              Cảnh báo
            </span>
            <span
              v-else
              class="px-2 py-0.5 rounded-full text-[9px] bg-mint/20 text-mint font-mono"
            >
              VIP 1080p
            </span>
          </button>
        </div>
      </div>
    </div>
  </header>

  <!-- MD3 Filter Chips Bar (Under top bar, like Stremio / Emby genre filter) -->
  <div class="w-full px-4 sm:px-8 py-3 overflow-x-auto no-scrollbar flex items-center gap-2 border-b border-md-outline-variant/15 select-none bg-md-surface/80 backdrop-blur-md">
    <button
      v-for="genre in GENRES"
      :key="genre"
      @click="emit('selectGenre', genre)"
      :class="[
        'px-3.5 py-1.5 rounded-full text-xs font-medium shrink-0 transition-all duration-200 border',
        selectedGenre === genre
          ? 'bg-md-secondary-container text-md-on-secondary-container border-md-secondary font-semibold shadow-sm'
          : 'bg-md-surface-container border-md-outline-variant/30 text-md-on-surface-variant hover:text-md-on-surface hover:bg-md-surface-container-high'
      ]"
    >
      {{ genre }}
    </button>
  </div>
</template>

