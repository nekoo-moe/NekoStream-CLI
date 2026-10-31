<script setup lang="ts">
import { Compass, TrendingUp, Sparkles, Clock, Server, Film, CalendarDays, Bookmark, Users } from 'lucide-vue-next'
import type { ProviderItem } from '../types/anime'

defineProps<{
  currentTab: string
  currentProvider: string
  providers: ProviderItem[]
  isDesktop?: boolean
  isPartyActive?: boolean
  partyMemberCount?: number
}>()

const emit = defineEmits<{
  (e: 'selectTab', tab: string): void
  (e: 'selectProvider', id: string): void
}>()
</script>

<template>
  <!-- Desktop / Tablet MD3 Navigation Rail (Fixed Left, 80px) -->
  <aside
    class="hidden md:flex fixed top-0 left-0 bottom-0 w-20 z-40 flex-col items-center justify-between py-6 bg-md-surface-container-low border-r border-md-outline-variant/30 select-none"
  >
    <!-- Top Brand Logo -->
    <div class="flex flex-col items-center gap-6">
      <div
        @click="emit('selectTab', 'home')"
        class="w-12 h-12 rounded-2xl bg-md-primary text-md-on-primary flex items-center justify-center cursor-pointer shadow-elevation-1 transition-transform duration-200 hover:scale-105 active:scale-95"
      >
        <Film class="w-6 h-6" />
      </div>

      <!-- Navigation Destinations -->
      <nav class="flex flex-col items-center gap-3">
        <!-- Khám phá -->
        <button
          @click="emit('selectTab', 'home')"
          class="group flex flex-col items-center gap-1 w-16 py-1.5 rounded-2xl transition-all duration-200"
        >
          <div
            :class="[
              'w-14 h-8 rounded-full flex items-center justify-center transition-all duration-200',
              currentTab === 'home'
                ? 'bg-md-primary-container text-md-on-primary-container font-bold'
                : 'text-md-on-surface-variant group-hover:bg-md-surface-container-high group-hover:text-md-on-surface'
            ]"
          >
            <Compass class="w-5 h-5" />
          </div>
          <span
            :class="[
              'text-[11px] font-medium tracking-tight',
              currentTab === 'home' ? 'text-md-on-surface font-semibold' : 'text-md-on-surface-variant'
            ]"
          >
            Khám phá
          </span>
        </button>

        <!-- Xem chung (Desktop Exclusive) -->
        <button
          v-if="isDesktop"
          @click="emit('selectTab', 'party')"
          class="group flex flex-col items-center gap-1 w-16 py-1.5 rounded-2xl transition-all duration-200 relative cursor-pointer"
          :title="isPartyActive ? `Phòng xem chung (${partyMemberCount} người)` : 'Sảnh xem chung (Watch Party)'"
        >
          <div
            :class="[
              'w-14 h-8 rounded-full flex items-center justify-center transition-all duration-200 relative',
              currentTab === 'party'
                ? 'bg-md-primary-container text-md-on-primary-container font-bold'
                : 'text-md-on-surface-variant group-hover:bg-md-surface-container-high group-hover:text-md-on-surface'
            ]"
          >
            <Users class="w-5 h-5" />
            <span
              v-if="isPartyActive && (partyMemberCount || 0) > 0"
              class="absolute -top-1 -right-1 px-1.5 py-0.2 rounded-full text-[9px] font-bold bg-md-primary text-md-on-primary shadow-sm animate-pulse"
            >
              {{ partyMemberCount }}
            </span>
          </div>
          <span
            :class="[
              'text-[11px] font-medium tracking-tight',
              currentTab === 'party' ? 'text-md-on-surface font-semibold' : 'text-md-on-surface-variant'
            ]"
          >
            Xem chung
          </span>
        </button>

        <!-- Thịnh hành -->
        <button
          @click="emit('selectTab', 'trending')"
          class="group flex flex-col items-center gap-1 w-16 py-1.5 rounded-2xl transition-all duration-200"
        >
          <div
            :class="[
              'w-14 h-8 rounded-full flex items-center justify-center transition-all duration-200',
              currentTab === 'trending'
                ? 'bg-md-primary-container text-md-on-primary-container font-bold'
                : 'text-md-on-surface-variant group-hover:bg-md-surface-container-high group-hover:text-md-on-surface'
            ]"
          >
            <TrendingUp class="w-5 h-5" />
          </div>
          <span
            :class="[
              'text-[11px] font-medium tracking-tight',
              currentTab === 'trending' ? 'text-md-on-surface font-semibold' : 'text-md-on-surface-variant'
            ]"
          >
            Xu hướng
          </span>
        </button>

        <!-- Mới cập nhật -->
        <button
          @click="emit('selectTab', 'latest')"
          class="group flex flex-col items-center gap-1 w-16 py-1.5 rounded-2xl transition-all duration-200"
        >
          <div
            :class="[
              'w-14 h-8 rounded-full flex items-center justify-center transition-all duration-200',
              currentTab === 'latest'
                ? 'bg-md-primary-container text-md-on-primary-container font-bold'
                : 'text-md-on-surface-variant group-hover:bg-md-surface-container-high group-hover:text-md-on-surface'
            ]"
          >
            <Sparkles class="w-5 h-5" />
          </div>
          <span
            :class="[
              'text-[11px] font-medium tracking-tight',
              currentTab === 'latest' ? 'text-md-on-surface font-semibold' : 'text-md-on-surface-variant'
            ]"
          >
            Mới nhất
          </span>
        </button>

        <!-- Lịch chiếu -->
        <button
          @click="emit('selectTab', 'schedule')"
          class="group flex flex-col items-center gap-1 w-16 py-1.5 rounded-2xl transition-all duration-200"
        >
          <div
            :class="[
              'w-14 h-8 rounded-full flex items-center justify-center transition-all duration-200',
              currentTab === 'schedule'
                ? 'bg-md-primary-container text-md-on-primary-container font-bold'
                : 'text-md-on-surface-variant group-hover:bg-md-surface-container-high group-hover:text-md-on-surface'
            ]"
          >
            <CalendarDays class="w-5 h-5" />
          </div>
          <span
            :class="[
              'text-[11px] font-medium tracking-tight',
              currentTab === 'schedule' ? 'text-md-on-surface font-semibold' : 'text-md-on-surface-variant'
            ]"
          >
            Lịch chiếu
          </span>
        </button>

        <!-- Tủ phim -->
        <button
          @click="emit('selectTab', 'favorites')"
          class="group flex flex-col items-center gap-1 w-16 py-1.5 rounded-2xl transition-all duration-200"
        >
          <div
            :class="[
              'w-14 h-8 rounded-full flex items-center justify-center transition-all duration-200',
              currentTab === 'favorites'
                ? 'bg-md-primary-container text-md-on-primary-container font-bold'
                : 'text-md-on-surface-variant group-hover:bg-md-surface-container-high group-hover:text-md-on-surface'
            ]"
          >
            <Bookmark class="w-5 h-5" />
          </div>
          <span
            :class="[
              'text-[11px] font-medium tracking-tight',
              currentTab === 'favorites' ? 'text-md-on-surface font-semibold' : 'text-md-on-surface-variant'
            ]"
          >
            Tủ phim
          </span>
        </button>

        <!-- Lịch sử -->
        <button
          @click="emit('selectTab', 'history')"
          class="group flex flex-col items-center gap-1 w-16 py-1.5 rounded-2xl transition-all duration-200"
        >
          <div
            :class="[
              'w-14 h-8 rounded-full flex items-center justify-center transition-all duration-200',
              currentTab === 'history'
                ? 'bg-md-primary-container text-md-on-primary-container font-bold'
                : 'text-md-on-surface-variant group-hover:bg-md-surface-container-high group-hover:text-md-on-surface'
            ]"
          >
            <Clock class="w-5 h-5" />
          </div>
          <span
            :class="[
              'text-[11px] font-medium tracking-tight',
              currentTab === 'history' ? 'text-md-on-surface font-semibold' : 'text-md-on-surface-variant'
            ]"
          >
            Lịch sử
          </span>
        </button>
      </nav>
    </div>

    <!-- Bottom: Provider Switcher Mini Pill -->
    <div class="relative group/prov flex flex-col items-center">
      <button
        class="w-12 h-12 rounded-full bg-md-surface-container-high border border-md-outline-variant/40 flex items-center justify-center text-md-on-surface hover:text-md-primary hover:border-md-primary transition-all duration-200 hover:scale-105"
        :title="'Provider: ' + currentProvider"
      >
        <Server class="w-5 h-5" />
      </button>

      <!-- Hover Popover Menu -->
      <div
        class="absolute left-full bottom-0 ml-3 w-56 p-2 rounded-2xl bg-md-surface-container-high border border-md-outline-variant/40 shadow-elevation-3 hidden group-hover/prov:flex flex-col gap-1 backdrop-blur-2xl z-50"
      >
        <div class="px-3 py-1.5 text-[11px] font-bold text-md-on-surface-variant tracking-wider uppercase font-mono">
          Nguồn phim
        </div>
        <button
          v-for="p in providers"
          :key="p.id"
          @click="emit('selectProvider', p.id)"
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
            class="px-1.5 py-0.5 rounded-full text-[9px] bg-md-error/15 text-md-error font-mono"
          >
            Cảnh báo
          </span>
          <span
            v-else
            class="px-1.5 py-0.5 rounded-full text-[9px] bg-mint/20 text-mint font-mono"
          >
            VIP 1080p
          </span>
        </button>
      </div>
    </div>
  </aside>

  <!-- Mobile Bottom Navigation Bar (< 768px, MD3 standard with Safe Area Insets) -->
  <nav
    class="md:hidden fixed bottom-0 left-0 right-0 h-[calc(4rem+env(safe-area-inset-bottom,0px))] pb-[env(safe-area-inset-bottom,0px)] z-40 bg-md-surface-container/95 backdrop-blur-xl border-t border-md-outline-variant/30 flex items-center justify-around px-1 select-none"
  >
    <button
      @click="emit('selectTab', 'home')"
      class="flex flex-col items-center justify-center gap-0.5 min-w-[48px] py-1 px-1 touch-manipulation active:scale-95 transition-transform cursor-pointer"
    >
      <div
        :class="[
          'px-3.5 py-1 rounded-full transition-all duration-200',
          currentTab === 'home' ? 'bg-md-primary-container text-md-on-primary-container' : 'text-md-on-surface-variant'
        ]"
      >
        <Compass class="w-5 h-5" />
      </div>
      <span
        :class="[
          'text-[9px] sm:text-[10px] font-medium leading-none tracking-tight',
          currentTab === 'home' ? 'text-md-on-surface font-semibold' : 'text-md-on-surface-variant'
        ]"
      >
        Khám phá
      </span>
    </button>

    <button
      @click="emit('selectTab', 'trending')"
      class="flex flex-col items-center justify-center gap-0.5 min-w-[48px] py-1 px-1 touch-manipulation active:scale-95 transition-transform cursor-pointer"
    >
      <div
        :class="[
          'px-3.5 py-1 rounded-full transition-all duration-200',
          currentTab === 'trending' ? 'bg-md-primary-container text-md-on-primary-container' : 'text-md-on-surface-variant'
        ]"
      >
        <TrendingUp class="w-5 h-5" />
      </div>
      <span
        :class="[
          'text-[9px] sm:text-[10px] font-medium leading-none tracking-tight',
          currentTab === 'trending' ? 'text-md-on-surface font-semibold' : 'text-md-on-surface-variant'
        ]"
      >
        Xu hướng
      </span>
    </button>

    <button
      @click="emit('selectTab', 'latest')"
      class="flex flex-col items-center justify-center gap-0.5 min-w-[48px] py-1 px-1 touch-manipulation active:scale-95 transition-transform cursor-pointer"
    >
      <div
        :class="[
          'px-3.5 py-1 rounded-full transition-all duration-200',
          currentTab === 'latest' ? 'bg-md-primary-container text-md-on-primary-container' : 'text-md-on-surface-variant'
        ]"
      >
        <Sparkles class="w-5 h-5" />
      </div>
      <span
        :class="[
          'text-[9px] sm:text-[10px] font-medium leading-none tracking-tight',
          currentTab === 'latest' ? 'text-md-on-surface font-semibold' : 'text-md-on-surface-variant'
        ]"
      >
        Mới nhất
      </span>
    </button>

    <button
      @click="emit('selectTab', 'schedule')"
      class="flex flex-col items-center justify-center gap-0.5 min-w-[48px] py-1 px-1 touch-manipulation active:scale-95 transition-transform cursor-pointer"
    >
      <div
        :class="[
          'px-3.5 py-1 rounded-full transition-all duration-200',
          currentTab === 'schedule' ? 'bg-md-primary-container text-md-on-primary-container' : 'text-md-on-surface-variant'
        ]"
      >
        <CalendarDays class="w-5 h-5" />
      </div>
      <span
        :class="[
          'text-[9px] sm:text-[10px] font-medium leading-none tracking-tight',
          currentTab === 'schedule' ? 'text-md-on-surface font-semibold' : 'text-md-on-surface-variant'
        ]"
      >
        Lịch chiếu
      </span>
    </button>

    <button
      @click="emit('selectTab', 'favorites')"
      class="flex flex-col items-center justify-center gap-0.5 min-w-[48px] py-1 px-1 touch-manipulation active:scale-95 transition-transform cursor-pointer"
    >
      <div
        :class="[
          'px-3.5 py-1 rounded-full transition-all duration-200',
          currentTab === 'favorites' ? 'bg-md-primary-container text-md-on-primary-container' : 'text-md-on-surface-variant'
        ]"
      >
        <Bookmark class="w-5 h-5" />
      </div>
      <span
        :class="[
          'text-[9px] sm:text-[10px] font-medium leading-none tracking-tight',
          currentTab === 'favorites' ? 'text-md-on-surface font-semibold' : 'text-md-on-surface-variant'
        ]"
      >
        Tủ phim
      </span>
    </button>

    <button
      @click="emit('selectTab', 'history')"
      class="flex flex-col items-center justify-center gap-0.5 min-w-[48px] py-1 px-1 touch-manipulation active:scale-95 transition-transform cursor-pointer"
    >
      <div
        :class="[
          'px-3.5 py-1 rounded-full transition-all duration-200',
          currentTab === 'history' ? 'bg-md-primary-container text-md-on-primary-container' : 'text-md-on-surface-variant'
        ]"
      >
        <Clock class="w-5 h-5" />
      </div>
      <span
        :class="[
          'text-[9px] sm:text-[10px] font-medium leading-none tracking-tight',
          currentTab === 'history' ? 'text-md-on-surface font-semibold' : 'text-md-on-surface-variant'
        ]"
      >
        Lịch sử
      </span>
    </button>
  </nav>
</template>

