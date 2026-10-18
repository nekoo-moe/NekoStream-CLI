<script setup lang="ts">
import { ref, computed, onMounted } from 'vue'
import { CalendarDays, Clock } from 'lucide-vue-next'
import type { DailySchedule, AnimeSearchResult } from '../types/anime'
import AnimeCard from './AnimeCard.vue'

const props = defineProps<{
  schedules: DailySchedule[]
  isLoading: boolean
  currentProvider: string
}>()

const emit = defineEmits<{
  (e: 'click', anime: AnimeSearchResult): void
  (e: 'play', anime: AnimeSearchResult): void
}>()

// Standard Day list in Vietnam
const standardDays = [
  { key: 'Thứ 2', aliases: ['Thứ 2', 'Thứ Hai', 'Mon', 'Monday'] },
  { key: 'Thứ 3', aliases: ['Thứ 3', 'Thứ Ba', 'Tue', 'Tuesday'] },
  { key: 'Thứ 4', aliases: ['Thứ 4', 'Thứ Tư', 'Wed', 'Wednesday'] },
  { key: 'Thứ 5', aliases: ['Thứ 5', 'Thứ Năm', 'Thu', 'Thursday'] },
  { key: 'Thứ 6', aliases: ['Thứ 6', 'Thứ Sáu', 'Fri', 'Friday'] },
  { key: 'Thứ 7', aliases: ['Thứ 7', 'Thứ Bảy', 'Sat', 'Saturday'] },
  { key: 'Chủ Nhật', aliases: ['Chủ Nhật', 'CN', 'Sun', 'Sunday'] }
]

// Identify today
const todayDayIndex = new Date().getDay() // 0 = Sunday, 1 = Monday...
const todayKey = todayDayIndex === 0 ? 'Chủ Nhật' : `Thứ ${todayDayIndex + 1}`

const selectedDay = ref<string>(todayKey)

// Find schedule for a given standard day key
function getScheduleForDay(dayKey: string): DailySchedule | undefined {
  const dayDef = standardDays.find((d) => d.key === dayKey)
  if (!dayDef) return undefined
  return props.schedules.find((s) => {
    const sName = s.day.trim()
    return dayDef.aliases.some((a) => sName.toLowerCase().includes(a.toLowerCase()))
  })
}

// Current list of animes for selected day
const currentDayAnimes = computed<AnimeSearchResult[]>(() => {
  const found = getScheduleForDay(selectedDay.value)
  return found ? found.animes : []
})

// Count animes per day
function getDayAnimeCount(dayKey: string): number {
  const found = getScheduleForDay(dayKey)
  return found ? found.animes.length : 0
}

onMounted(() => {
  // If today has no animes yet but other days have, pick the first available day
  if (props.schedules.length > 0) {
    const todaySched = getScheduleForDay(todayKey)
    if (!todaySched || todaySched.animes.length === 0) {
      for (const d of standardDays) {
        const s = getScheduleForDay(d.key)
        if (s && s.animes.length > 0) {
          selectedDay.value = d.key
          break
        }
      }
    }
  }
})
</script>

<template>
  <section class="max-w-7xl mx-auto px-4 sm:px-8 pt-8 pb-16">
    <!-- Header -->
    <div class="flex flex-col sm:flex-row sm:items-end justify-between gap-4 mb-8">
      <div>
        <div class="flex items-center gap-2 mb-1.5">
          <CalendarDays class="w-6 h-6 text-md-primary" />
          <h2 class="text-2xl sm:text-3xl font-extrabold text-md-on-surface font-sans tracking-tight">
            Lịch Chiếu Phim Anime
          </h2>
        </div>
        <p class="text-xs sm:text-sm text-md-on-surface-variant font-sans">
          Theo dõi lịch phát sóng các tập phim mới nhất trong tuần từ <span class="capitalize font-semibold text-md-on-surface">{{ currentProvider }}</span>
        </p>
      </div>

      <!-- Live badge -->
      <div class="inline-flex items-center gap-2 px-3 py-1.5 rounded-full bg-md-surface-container-high border border-md-outline-variant/30 text-xs font-mono text-md-on-surface-variant shrink-0">
        <span class="w-2 h-2 rounded-full bg-emerald-400 animate-ping" />
        <span>Cập nhật theo thời gian thực</span>
      </div>
    </div>

    <!-- Material 3 Filter Chips for Days of Week -->
    <div class="flex items-center gap-2 sm:gap-3 overflow-x-auto pb-4 no-scrollbar mb-8 -mx-4 px-4 sm:mx-0 sm:px-0">
      <button
        v-for="d in standardDays"
        :key="d.key"
        @click="selectedDay = d.key"
        :class="[
          'px-4 sm:px-5 py-2.5 rounded-full text-xs sm:text-sm font-sans font-bold transition-all duration-200 cursor-pointer flex items-center gap-2 shrink-0 border select-none',
          selectedDay === d.key
            ? 'bg-gradient-to-r from-md-primary to-rose text-md-on-primary border-transparent shadow-elevation-2 scale-105'
            : 'bg-md-surface-container hover:bg-md-surface-container-high text-md-on-surface border-md-outline-variant/30 hover:border-md-outline'
        ]"
      >
        <span>{{ d.key }}</span>
        <!-- Today Indicator Tag -->
        <span
          v-if="d.key === todayKey"
          :class="[
            'px-1.5 py-0.5 rounded text-[10px] font-mono font-bold uppercase tracking-wider',
            selectedDay === d.key
              ? 'bg-white/20 text-white'
              : 'bg-md-tertiary-container text-md-on-tertiary-container'
          ]"
        >
          Hôm nay
        </span>
        <!-- Count badge if available -->
        <span
          v-if="getDayAnimeCount(d.key) > 0"
          :class="[
            'text-[11px] font-mono opacity-80',
            selectedDay === d.key ? 'text-white' : 'text-md-on-surface-variant'
          ]"
        >
          ({{ getDayAnimeCount(d.key) }})
        </span>
      </button>
    </div>

    <!-- Loading Skeleton Grid -->
    <div
      v-if="isLoading"
      class="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 xl:grid-cols-6 gap-4 sm:gap-6"
    >
      <div
        v-for="i in 12"
        :key="i"
        class="w-full aspect-[2/3] rounded-2xl bg-md-surface-container-high/60 animate-pulse border border-md-outline-variant/20 flex flex-col justify-end p-4 gap-2"
      >
        <div class="h-4 w-3/4 rounded bg-md-outline-variant/40" />
        <div class="h-3 w-1/2 rounded bg-md-outline-variant/30" />
      </div>
    </div>

    <!-- Empty State for Selected Day -->
    <div
      v-else-if="currentDayAnimes.length === 0"
      class="py-16 px-6 rounded-3xl bg-md-surface-container-low border border-md-outline-variant/20 text-center space-y-3"
    >
      <div class="w-12 h-12 rounded-full bg-md-surface-container-highest text-md-on-surface-variant mx-auto flex items-center justify-center">
        <Clock class="w-6 h-6" />
      </div>
      <h3 class="text-base font-bold text-md-on-surface font-sans">
        Chưa có lịch phát sóng vào {{ selectedDay }}
      </h3>
      <p class="text-xs sm:text-sm text-md-on-surface-variant max-w-md mx-auto font-sans leading-relaxed">
        Hiện chưa có anime nào được xếp lịch phát sóng vào {{ selectedDay }}. Bạn có thể xem lịch của các ngày khác trong tuần ở thanh điều hướng phía trên.
      </p>
    </div>

    <!-- Anime Grid for Selected Day -->
    <div
      v-else
      class="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 xl:grid-cols-6 gap-4 sm:gap-6"
    >
      <div
        v-for="anime in currentDayAnimes"
        :key="anime.id"
        class="flex flex-col"
      >
        <!-- Card -->
        <AnimeCard
          :anime="anime"
          @click="emit('click', anime)"
          @play="emit('play', anime)"
        />

        <!-- Airing schedule notice pill if present -->
        <div
          v-if="anime.airingTime || anime.airingDelay"
          class="mt-1.5 px-2.5 py-1 rounded-xl bg-md-surface-container-high border border-md-outline-variant/30 flex items-center justify-between text-[11px] font-mono"
        >
          <span class="inline-flex items-center gap-1 text-md-tertiary font-bold">
            <Clock class="w-3 h-3" />
            <span>{{ anime.airingTime || 'Hôm nay' }}</span>
          </span>
          <span v-if="anime.airingDelay" class="text-md-on-surface-variant truncate ml-1 text-[10px]">
            {{ anime.airingDelay }}
          </span>
        </div>
      </div>
    </div>
  </section>
</template>

