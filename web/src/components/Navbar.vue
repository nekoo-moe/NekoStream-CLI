<script setup lang="ts">
import { ref, watch } from 'vue'
import { Search, Film, Server, X } from 'lucide-vue-next'
import type { ProviderItem } from '../types/anime'

const props = defineProps<{
  providers: ProviderItem[]
  currentProvider: string
  activeTab: string
}>()

const emit = defineEmits<{
  (e: 'selectProvider', id: string): void
  (e: 'search', query: string): void
  (e: 'selectTab', tab: string): void
}>()

const searchQuery = ref('')
const isSearchOpen = ref(false)
const showProviderMenu = ref(false)

let searchDebounceTimer: ReturnType<typeof setTimeout> | null = null

watch(searchQuery, (newVal) => {
  if (searchDebounceTimer) clearTimeout(searchDebounceTimer)
  searchDebounceTimer = setTimeout(() => {
    emit('search', newVal)
  }, 350)
})

function clearSearch() {
  searchQuery.value = ''
  emit('search', '')
  isSearchOpen.value = false
}

function selectProvider(id: string) {
  emit('selectProvider', id)
  showProviderMenu.value = false
}
</script>

<template>
  <header
    class="fixed top-0 left-0 right-0 z-40 h-[76px] px-4 sm:px-8 flex items-center justify-between glass-panel border-b border-cream/10 transition-colors duration-300"
  >
    <!-- Logo & Nav Links -->
    <div class="flex items-center gap-6 sm:gap-10">
      <div
        @click="emit('selectTab', 'home')"
        class="flex items-center gap-2.5 cursor-pointer group transition-transform duration-200 hover:scale-105"
      >
        <div class="w-10 h-10 rounded-full bg-gradient-to-tr from-accent via-violet to-orange flex items-center justify-center shadow-lg shadow-accent/20">
          <Film class="w-5 h-5 text-bg" />
        </div>
        <span class="text-xl sm:text-2xl font-bold tracking-tight font-sans bg-clip-text text-transparent bg-gradient-to-r from-cream via-pink to-accent">
          NekoStream
        </span>
      </div>

      <!-- Desktop Nav Tabs -->
      <nav class="hidden md:flex items-center gap-2">
        <button
          @click="emit('selectTab', 'home')"
          :class="[
            'px-4 py-2 rounded-full text-sm font-medium transition-all duration-200',
            activeTab === 'home' ? 'bg-cream/15 text-cream font-semibold' : 'text-cream-75 hover:text-cream hover:bg-cream/5'
          ]"
        >
          Trang chủ
        </button>
        <button
          @click="emit('selectTab', 'trending')"
          :class="[
            'px-4 py-2 rounded-full text-sm font-medium transition-all duration-200',
            activeTab === 'trending' ? 'bg-cream/15 text-cream font-semibold' : 'text-cream-75 hover:text-cream hover:bg-cream/5'
          ]"
        >
          Thịnh hành
        </button>
        <button
          @click="emit('selectTab', 'latest')"
          :class="[
            'px-4 py-2 rounded-full text-sm font-medium transition-all duration-200',
            activeTab === 'latest' ? 'bg-cream/15 text-cream font-semibold' : 'text-cream-75 hover:text-cream hover:bg-cream/5'
          ]"
        >
          Mới cập nhật
        </button>
      </nav>
    </div>

    <!-- Right Controls: Search & Provider Switcher -->
    <div class="flex items-center gap-3 sm:gap-4">
      <!-- Search Input Pill -->
      <div class="relative flex items-center">
        <div
          :class="[
            'flex items-center gap-2 px-3.5 py-2 rounded-full bg-bg-2 border border-cream/15 transition-all duration-300',
            isSearchOpen || searchQuery ? 'w-48 sm:w-64 border-accent shadow-md shadow-accent/10' : 'w-10 sm:w-40 sm:focus-within:w-64'
          ]"
        >
          <Search class="w-4 h-4 text-cream-50 shrink-0 cursor-pointer" @click="isSearchOpen = !isSearchOpen" />
          <input
            v-model="searchQuery"
            type="text"
            placeholder="Tìm kiếm anime..."
            :class="[
              'bg-transparent text-sm text-cream placeholder-cream-50 focus:outline-none w-full font-sans',
              isSearchOpen || searchQuery ? 'block' : 'hidden sm:block'
            ]"
          />
          <button v-if="searchQuery" @click="clearSearch" class="text-cream-50 hover:text-cream">
            <X class="w-3.5 h-3.5" />
          </button>
        </div>
      </div>

      <!-- Provider Dropdown Pill -->
      <div class="relative">
        <button
          @click="showProviderMenu = !showProviderMenu"
          class="flex items-center gap-2 px-4 py-2 rounded-full bg-bg-2 border border-cream/15 hover:border-cream/30 text-xs sm:text-sm font-medium text-cream transition-all duration-200 hover:scale-105 active:scale-95"
        >
          <Server class="w-3.5 h-3.5 text-accent" />
          <span class="capitalize font-mono">{{ currentProvider }}</span>
          <span
            v-if="currentProvider === 'anime47' || currentProvider === 'animehay'"
            class="w-2 h-2 rounded-full bg-rose animate-pulse"
          />
          <span v-else class="w-2 h-2 rounded-full bg-mint" />
        </button>

        <!-- Dropdown Menu -->
        <div
          v-if="showProviderMenu"
          class="absolute right-0 mt-2 w-56 rounded-2xl glass-panel p-2 shadow-2xl border border-cream/15 flex flex-col gap-1 z-50 backdrop-blur-2xl"
        >
          <button
            v-for="p in providers"
            :key="p.id"
            @click="selectProvider(p.id)"
            :class="[
              'w-full flex items-center justify-between px-3.5 py-2.5 rounded-xl text-left text-sm font-medium transition-colors',
              currentProvider === p.id ? 'bg-accent/20 text-accent font-semibold' : 'text-cream hover:bg-cream/5'
            ]"
          >
            <span>{{ p.name }}</span>
            <span
              v-if="p.isDeprecated"
              class="px-2 py-0.5 rounded-full text-[10px] bg-rose/20 text-rose font-mono"
            >
              Cảnh báo
            </span>
            <span
              v-else
              class="px-2 py-0.5 rounded-full text-[10px] bg-mint/20 text-mint font-mono"
            >
              Khuyên dùng
            </span>
          </button>
        </div>
      </div>
    </div>
  </header>
</template>

