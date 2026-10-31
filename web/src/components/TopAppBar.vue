<script setup lang="ts">
import { ref, watch, computed } from 'vue'
import {
  Search,
  X,
  Server,
  Check,
  SlidersHorizontal,
  ChevronDown,
  LayoutGrid,
  LogIn,
  LogOut,
  Bookmark,
  Clock,
  User
} from 'lucide-vue-next'
import type { ProviderItem, AuthStatus } from '../types/anime'
import { FEATURED_GENRES, ALL_GENRES } from '../lib/genres'
import { partyState } from '../lib/party-client'
import GenrePickerModal from './GenrePickerModal.vue'

const props = defineProps<{
  currentProvider: string
  providers: ProviderItem[]
  selectedGenre: string
  authStatus?: AuthStatus | null
  isDesktop?: boolean
}>()

const emit = defineEmits<{
  (e: 'search', q: string): void
  (e: 'selectProvider', id: string): void
  (e: 'selectGenre', genre: string): void
  (e: 'openLogin'): void
  (e: 'logout'): void
  (e: 'selectTab', tab: string): void
  (e: 'openParty'): void
}>()

const searchQuery = ref('')
const isSearchFocused = ref(false)
const showProviderMenu = ref(false)
const showUserMenu = ref(false)
const showGenreModal = ref(false)
const isPartyActive = computed(() => partyState.isConnected && !!partyState.room)
const partyMemberCount = computed(() => partyState.members.length)
const isGuest = computed(() => partyState.isGuestSession)

// Check if currently selected genre is in featured list
const isSelectedInFeatured = computed(() => {
  return FEATURED_GENRES.some((g) => g.name === props.selectedGenre)
})

// Current custom selected genre object if selected outside featured
const customSelectedGenreItem = computed(() => {
  if (isSelectedInFeatured.value) return null
  return ALL_GENRES.find((g) => g.name === props.selectedGenre) || null
})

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
    class="sticky top-0 z-30 w-full px-3 sm:px-8 pt-[env(safe-area-inset-top,0px)] cinema-glass border-b border-md-outline-variant/20 transition-all duration-300"
  >
    <!-- Inner content aligns with the max-w-7xl main column at any width -->
    <div class="w-full max-w-7xl mx-auto h-16 sm:h-18 flex items-center justify-between gap-2 sm:gap-4">
    <!-- Left: MD3 Search Bar -->
    <div class="flex-1 max-w-xl">
      <div
        :class="[
          'flex items-center gap-3 px-4 py-2.5 rounded-full transition-[background-color,border-color,box-shadow] duration-200 ease-md-standard',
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
          placeholder="Tìm kiếm anime..."
          class="bg-transparent text-sm text-md-on-surface placeholder-md-on-surface-variant/60 focus:outline-none w-full font-sans"
        />
        <button v-if="searchQuery" @click="clearSearch" class="text-md-on-surface-variant hover:text-md-on-surface cursor-pointer">
          <X class="w-4 h-4" />
        </button>
      </div>
    </div>

    <!-- Right: Provider Quick Chip & Brand status -->
    <div class="flex items-center gap-1.5 sm:gap-3 shrink-0 ml-1 sm:ml-4">
        <!-- Watch Party Quick Button (Desktop Only) -->
        <button
          v-if="isDesktop"
          type="button"
          @click="emit('openParty')"
          :class="[
            'flex items-center gap-1.5 sm:gap-2 px-2.5 sm:px-3.5 py-1.5 rounded-full border text-[11px] sm:text-xs font-semibold transition-all duration-200 ease-md-standard hover:scale-105 active:scale-95 cursor-pointer',
            isPartyActive
              ? 'bg-md-primary text-md-on-primary border-transparent shadow-md shadow-md-primary/20'
              : 'bg-md-surface-container-high border-md-outline-variant/40 hover:border-md-primary text-md-on-surface'
          ]"
          :title="isPartyActive ? 'Xem thông tin phòng xem chung' : 'Tạo sảnh xem chung cùng bạn bè'"
        >
          <Users class="w-3.5 h-3.5" :class="isPartyActive ? 'text-md-on-primary' : 'text-md-primary'" />
          <span class="hidden sm:inline">{{ isPartyActive ? 'Phòng xem' : 'Sảnh xem chung' }}</span>
          <span
            v-if="isPartyActive && partyMemberCount"
            class="px-1.5 py-0.2 rounded-full bg-white/20 text-[10px] font-bold"
          >
            {{ partyMemberCount }}
          </span>
        </button>
      <!-- Provider Selector Chip -->
      <div class="relative">
        <button
          @click="showProviderMenu = !showProviderMenu"
          class="flex items-center gap-1.5 sm:gap-2 px-2.5 sm:px-3.5 py-1.5 rounded-full bg-md-surface-container-high border border-md-outline-variant/40 hover:border-md-primary text-[11px] sm:text-xs font-mono font-medium text-md-on-surface transition-[border-color,transform] duration-200 ease-md-standard hover:scale-105 active:scale-95 cursor-pointer"
        >
          <Server class="w-3.5 h-3.5 text-md-primary" />
          <span class="capitalize">{{ currentProvider }}</span>
          <span
            v-if="currentProvider === 'anime47' || currentProvider === 'animehay'"
            class="w-2 h-2 rounded-full bg-md-error animate-ping"
          />
          <span v-else class="w-2 h-2 rounded-full bg-mint" />
        </button>

        <!-- Dropdown Menu -->
        <Transition name="md3-menu">
          <div
            v-if="showProviderMenu"
            class="absolute right-0 mt-2 w-64 max-w-[calc(100vw-1.5rem)] origin-top-right rounded-2xl bg-md-surface-container-high border border-md-outline-variant/40 p-2 shadow-elevation-4 flex flex-col gap-1 z-50 backdrop-blur-2xl"
          >
            <button
              v-for="p in providers"
              :key="p.id"
              @click="emit('selectProvider', p.id); showProviderMenu = false"
              :class="[
                'w-full flex items-center justify-between px-3 py-2 rounded-xl text-left text-xs font-semibold transition-colors cursor-pointer',
                currentProvider === p.id
                  ? 'bg-md-primary-container text-md-on-primary-container'
                  : 'text-md-on-surface hover:bg-md-surface-container-highest'
              ]"
            >
              <span>{{ p.name }}</span>
              <span
                v-if="p.isDeprecated"
                class="px-2 py-0.5 rounded-full text-[9px] bg-md-error/15 text-md-error font-mono"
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
        </Transition>
      </div>

      <!-- Guest Mode Pill -->
      <div
        v-if="isGuest"
        class="flex items-center gap-1.5 px-3 py-1.5 rounded-full bg-md-secondary-container/80 text-md-on-secondary-container text-xs font-semibold"
      >
        <span class="w-2 h-2 rounded-full bg-md-tertiary animate-pulse" />
        <span>Khách xem chung</span>
      </div>

      <!-- User Account Chip (AnimeVietsub) -->
      <div v-else class="relative">
        <!-- Logged In State -->
        <button
          v-if="authStatus?.loggedIn"
          @click="showUserMenu = !showUserMenu"
          class="flex items-center gap-1.5 sm:gap-2 px-2.5 sm:px-3 py-1.5 rounded-full bg-md-surface-container-high border border-md-outline-variant/40 hover:border-md-primary text-[11px] sm:text-xs font-mono font-medium text-md-on-surface transition-[border-color,transform] duration-200 ease-md-standard hover:scale-105 active:scale-95 cursor-pointer"
        >
          <img
            v-if="authStatus.userAvatarUrl"
            :src="authStatus.userAvatarUrl"
            alt="Avatar"
            class="w-5 h-5 rounded-full object-cover"
          />
          <div
            v-else
            class="w-5 h-5 rounded-full bg-md-secondary-container text-md-on-secondary-container flex items-center justify-center text-[10px] font-bold"
          >
            {{ (authStatus.userDisplayName || 'U')[0].toUpperCase() }}
          </div>
          <span class="max-w-[110px] truncate hidden sm:inline">{{ authStatus.userDisplayName || 'Tài khoản' }}</span>
          <span class="w-2 h-2 rounded-full bg-mint" />
        </button>

        <!-- Not Logged In State -->
        <button
          v-else
          @click="emit('openLogin')"
          class="flex items-center gap-2 px-3.5 py-1.5 rounded-full bg-md-secondary-container text-md-on-secondary-container border border-transparent hover:bg-md-primary hover:text-md-on-primary text-xs font-semibold transition-[background-color,color,transform] duration-200 ease-md-standard hover:scale-105 active:scale-95 cursor-pointer"
        >
          <LogIn class="w-3.5 h-3.5" />
          <span class="hidden sm:inline">Đăng nhập AVS</span>
          <span class="sm:hidden">Login</span>
        </button>

        <!-- User Dropdown Menu -->
        <Transition name="md3-menu">
          <div
            v-if="showUserMenu && authStatus?.loggedIn"
            class="absolute right-0 mt-2 w-64 max-w-[calc(100vw-1.5rem)] origin-top-right rounded-2xl bg-md-surface-container-high border border-md-outline-variant/40 p-2 shadow-elevation-4 flex flex-col gap-1 z-50 backdrop-blur-2xl"
          >
            <div class="px-3 py-2 border-b border-md-outline-variant/20 mb-1">
              <p class="text-xs font-bold text-md-on-surface line-clamp-1">
                {{ authStatus.userDisplayName }}
              </p>
              <p v-if="authStatus.username" class="text-[11px] font-mono text-md-primary font-medium line-clamp-1">
                {{ authStatus.username.startsWith('@') ? authStatus.username : '@' + authStatus.username }}
              </p>
              <p class="text-[10px] font-mono text-md-on-surface-variant/70">AnimeVietsub Connected</p>
            </div>

            <button
              @click="emit('selectTab', 'favorites'); showUserMenu = false"
              class="w-full flex items-center gap-2.5 px-3 py-2 rounded-xl text-left text-xs font-semibold text-md-on-surface hover:bg-md-surface-container-highest transition-colors cursor-pointer"
            >
              <Bookmark class="w-4 h-4 text-md-on-surface-variant" />
              <span>Tủ phim của tôi</span>
            </button>

            <button
              @click="emit('selectTab', 'history'); showUserMenu = false"
              class="w-full flex items-center gap-2.5 px-3 py-2 rounded-xl text-left text-xs font-semibold text-md-on-surface hover:bg-md-surface-container-highest transition-colors cursor-pointer"
            >
              <Clock class="w-4 h-4 text-md-on-surface-variant" />
              <span>Lịch sử xem AVS</span>
            </button>

            <div class="border-t border-md-outline-variant/20 mt-1 pt-1">
              <button
                @click="emit('logout'); showUserMenu = false"
                class="w-full flex items-center gap-2.5 px-3 py-2 rounded-xl text-left text-xs font-semibold text-md-error hover:bg-md-error/10 transition-colors cursor-pointer"
              >
                <LogOut class="w-4 h-4" />
                <span>Đăng xuất</span>
              </button>
            </div>
          </div>
        </Transition>
      </div>
    </div>
    </div>
  </header>

  <!-- MD3 Expressive Filter Chips Bar -->
  <div class="relative w-full border-b border-md-outline-variant/20 bg-md-surface/85 backdrop-blur-xl select-none">
    <div class="w-full max-w-7xl mx-auto px-4 sm:px-8 py-2.5 overflow-x-auto no-scrollbar touch-scroll-x flex items-center gap-2">
      <!-- Filter icon & Category label -->
      <div class="inline-flex items-center gap-1.5 text-[11px] font-mono text-md-on-surface-variant/80 mr-1 shrink-0">
        <SlidersHorizontal class="w-3.5 h-3.5 text-md-primary" />
        <span class="hidden sm:inline font-bold">Thể loại</span>
      </div>

      <!-- If a custom non-featured genre is selected, render it here as active -->
      <button
        v-if="customSelectedGenreItem"
        @click="emit('selectGenre', customSelectedGenreItem.name)"
        class="group inline-flex items-center gap-2 h-8 px-3.5 rounded-full text-xs font-sans transition-[color,background-color,border-color,transform] duration-200 ease-md-standard cursor-pointer shrink-0 border select-none active:scale-95 bg-md-secondary-container text-md-on-secondary-container border-transparent font-bold"
      >
        <Check class="w-3.5 h-3.5 stroke-[2.5] shrink-0" />
        <span>{{ customSelectedGenreItem.name }}</span>
      </button>

      <!-- Featured Material 3 Filter Chips -->
      <button
        v-for="genre in FEATURED_GENRES"
        :key="genre.name"
        @click="emit('selectGenre', genre.name)"
        :class="[
          'group inline-flex items-center gap-2 h-8 px-3.5 rounded-full text-xs font-sans transition-[color,background-color,border-color,transform] duration-200 ease-md-standard cursor-pointer shrink-0 border select-none active:scale-95',
          selectedGenre === genre.name
            ? 'bg-md-secondary-container text-md-on-secondary-container border-transparent font-bold'
            : 'bg-md-surface-container/70 hover:bg-md-surface-container-high text-md-on-surface-variant hover:text-md-on-surface border-md-outline-variant/30 hover:border-md-outline/60 font-medium'
        ]"
      >
        <!-- Leading Icon: MD3 Checkmark when selected, Category Icon when unselected -->
        <Check
          v-if="selectedGenre === genre.name"
          class="w-3.5 h-3.5 stroke-[2.5] shrink-0"
        />
        <component
          :is="genre.icon"
          v-else
          class="w-3.5 h-3.5 opacity-70 group-hover:opacity-100 group-hover:text-md-primary transition-colors shrink-0"
        />

        <!-- Label -->
        <span class="tracking-tight whitespace-nowrap">{{ genre.name }}</span>
      </button>

      <!-- Expand Button: Opens Material 3 Genre Picker Dialog (All 35+ Genres) -->
      <button
        @click="showGenreModal = true"
        class="inline-flex items-center gap-1.5 h-8 px-3.5 rounded-full text-xs font-sans font-semibold bg-md-surface-container hover:bg-md-primary hover:text-md-on-primary text-md-on-surface border border-md-outline-variant/40 hover:border-md-primary transition-[color,background-color,border-color,transform] duration-200 ease-md-standard shrink-0 cursor-pointer shadow-elevation-1 active:scale-95"
        title="Mở bảng chọn tất cả thể loại anime"
      >
        <LayoutGrid class="w-3.5 h-3.5 text-md-primary group-hover:text-current" />
        <span>Tất cả thể loại ({{ ALL_GENRES.length }}+)</span>
        <ChevronDown class="w-3 h-3 opacity-70 ml-0.5" />
      </button>

      <!-- Clear Filter Action Chip (Shown when a filter is active) -->
      <button
        v-if="selectedGenre !== 'Tất cả'"
        @click="emit('selectGenre', 'Tất cả')"
        class="inline-flex items-center gap-1 h-8 px-3 rounded-full text-[11px] font-bold bg-md-secondary-container text-md-on-secondary-container border border-transparent hover:bg-md-primary hover:text-md-on-primary transition-[color,background-color,border-color,transform] duration-200 ease-md-standard shrink-0 cursor-pointer active:scale-95 ml-1"
        title="Bỏ lọc thể loại, trở về tất cả"
      >
        <X class="w-3.5 h-3.5" />
        <span>Bỏ lọc</span>
      </button>
    </div>

    <!-- Subtle edge fade gradients for smooth horizontal scrolling cues -->
    <div class="pointer-events-none absolute left-0 top-0 bottom-0 w-4 bg-gradient-to-r from-md-surface to-transparent" />
    <div class="pointer-events-none absolute right-0 top-0 bottom-0 w-6 bg-gradient-to-l from-md-surface to-transparent" />
  </div>

  <!-- Material 3 Genre Picker Dialog -->
  <GenrePickerModal
    :is-open="showGenreModal"
    :selected-genre="selectedGenre"
    @select="emit('selectGenre', $event)"
    @close="showGenreModal = false"
  />
</template>

<style scoped>
/* MD3 Popover / Menu Enter & Exit Transitions */
.md3-menu-enter-active {
  transition:
    opacity 250ms var(--md-sys-motion-easing-emphasized-decelerate, cubic-bezier(0.05, 0.7, 0.1, 1)),
    transform 250ms var(--md-sys-motion-easing-emphasized-decelerate, cubic-bezier(0.05, 0.7, 0.1, 1));
  transform-origin: top right;
}

.md3-menu-leave-active {
  transition:
    opacity 150ms var(--md-sys-motion-easing-emphasized-accelerate, cubic-bezier(0.3, 0, 0.8, 0.15)),
    transform 150ms var(--md-sys-motion-easing-emphasized-accelerate, cubic-bezier(0.3, 0, 0.8, 0.15));
  transform-origin: top right;
}

.md3-menu-enter-from {
  opacity: 0;
  transform: scale(0.85);
}

.md3-menu-leave-to {
  opacity: 0;
  transform: scale(0.9);
}

@media (prefers-reduced-motion: reduce) {
  .md3-menu-enter-active,
  .md3-menu-leave-active {
    transition: opacity 150ms linear !important;
    transform: none !important;
  }
  .md3-menu-enter-from,
  .md3-menu-leave-to {
    opacity: 0 !important;
    transform: none !important;
  }
}
</style>
