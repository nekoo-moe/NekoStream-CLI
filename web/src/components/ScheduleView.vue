<script setup lang="ts">
import { ref, computed, onMounted, onUnmounted, nextTick } from 'vue'
import {
  CalendarDays,
  Clock,
  Play,
  Info,
  Tv,
  Radio,
  Star
} from 'lucide-vue-next'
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

// View Mode: 'epg' (TV Guide Grid like Google TV) or 'cards' (Day Filter Cards)
const viewMode = ref<'epg' | 'cards'>('epg')

// Standard Days definition
const standardDays = [
  { key: 'Thứ 2', channel: 'CH.02', label: 'Thứ Hai', aliases: ['Thứ 2', 'Thứ Hai', 'Mon', 'Monday'] },
  { key: 'Thứ 3', channel: 'CH.03', label: 'Thứ Ba', aliases: ['Thứ 3', 'Thứ Ba', 'Tue', 'Tuesday'] },
  { key: 'Thứ 4', channel: 'CH.04', label: 'Thứ Tư', aliases: ['Thứ 4', 'Thứ Tư', 'Wed', 'Wednesday'] },
  { key: 'Thứ 5', channel: 'CH.05', label: 'Thứ Năm', aliases: ['Thứ 5', 'Thứ Năm', 'Thu', 'Thursday'] },
  { key: 'Thứ 6', channel: 'CH.06', label: 'Thứ Sáu', aliases: ['Thứ 6', 'Thứ Sáu', 'Fri', 'Friday'] },
  { key: 'Thứ 7', channel: 'CH.07', label: 'Thứ Bảy', aliases: ['Thứ 7', 'Thứ Bảy', 'Sat', 'Saturday'] },
  { key: 'Chủ Nhật', channel: 'CH.08', label: 'Chủ Nhật', aliases: ['Chủ Nhật', 'CN', 'Sun', 'Sunday'] }
]

// Identify today
const todayDayIndex = new Date().getDay() // 0 = Sunday, 1 = Monday...
const todayKey = todayDayIndex === 0 ? 'Chủ Nhật' : `Thứ ${todayDayIndex + 1}`

const selectedDay = ref<string>(todayKey)
const focusedAnime = ref<AnimeSearchResult | null>(null)
const focusedDayLabel = ref<string>('')

// Timeline hours: 00:00 to 24:00 (24 hours)
const timelineHours = Array.from({ length: 25 }, (_, i) => {
  const h = i % 24
  const period = h >= 12 ? 'PM' : 'AM'
  const displayHour = h === 0 ? 12 : h > 12 ? h - 12 : h
  return {
    hour: i,
    label24: `${String(h).padStart(2, '0')}:00`,
    label12: `${displayHour}:00 ${period}`
  }
})

// Width per hour slot in pixels
const HOUR_SLOT_WIDTH = 130
const TOTAL_TIMELINE_WIDTH = 24 * HOUR_SLOT_WIDTH // 3120px

// Live time indicator
const currentHour = ref(new Date().getHours())
const currentMinute = ref(new Date().getMinutes())
const currentSecond = ref(new Date().getSeconds())
const currentTimeFormatted = ref('')

let timeInterval: ReturnType<typeof setInterval> | null = null

function updateCurrentTime() {
  const now = new Date()
  currentHour.value = now.getHours()
  currentMinute.value = now.getMinutes()
  currentSecond.value = now.getSeconds()

  const h = now.getHours()
  const m = String(now.getMinutes()).padStart(2, '0')
  const period = h >= 12 ? 'CH' : 'SÁNG'
  const h12 = h === 0 ? 12 : h > 12 ? h - 12 : h
  currentTimeFormatted.value = `${h12}:${m} ${period}`
}

// Position of the current time line in pixels
const currentTimePositionX = computed(() => {
  const totalMinutes = currentHour.value * 60 + currentMinute.value + currentSecond.value / 60
  return (totalMinutes / 60) * HOUR_SLOT_WIDTH
})

// Parse anime airing time string
function parseAiringTime(timeStr?: string): { hour: number; minute: number } {
  if (!timeStr) return { hour: 19, minute: 0 }
  const m = timeStr.match(/(\d{1,2})\s*(?:giờ|h|:)\s*(\d{1,2})?/i)
  if (!m) return { hour: 19, minute: 0 }
  const hour = Math.min(23, Math.max(0, parseInt(m[1], 10)))
  const minute = m[2] ? Math.min(59, Math.max(0, parseInt(m[2], 10))) : 0
  return { hour, minute }
}

// Helper to remove raw HTML tags
function cleanText(text?: string): string {
  if (!text) return ''
  return text
    .replace(/<br\s*\/?>/gi, ' ')
    .replace(/<\/p>/gi, ' ')
    .replace(/<[^>]+>/g, '')
    .replace(/&quot;/g, '"')
    .replace(/&#039;/g, "'")
    .replace(/&apos;/g, "'")
    .replace(/&amp;/g, '&')
    .replace(/&lt;/g, '<')
    .replace(/&gt;/g, '>')
    .replace(/&nbsp;/g, ' ')
    .replace(/\s+/g, ' ')
    .trim()
}

// Find schedule for a given standard day key
function getScheduleForDay(dayKey: string): DailySchedule | undefined {
  const dayDef = standardDays.find((d) => d.key === dayKey)
  if (!dayDef) return undefined
  return props.schedules.find((s) => {
    const sName = s.day.trim()
    return dayDef.aliases.some((a) => sName.toLowerCase().includes(a.toLowerCase()))
  })
}

// Position and width for each anime card in a day row
interface TimelineAnimeBlock {
  anime: AnimeSearchResult
  left: number
  width: number
  timeDisplay: string
  dayLabel: string
}

function getAnimeBlocksForDay(dayKey: string): TimelineAnimeBlock[] {
  const sched = getScheduleForDay(dayKey)
  if (!sched || sched.animes.length === 0) return []

  const blocks: TimelineAnimeBlock[] = []
  const assignedPositions: { start: number; end: number }[] = []

  for (const anime of sched.animes) {
    const { hour, minute } = parseAiringTime(anime.airingTime)
    let left = (hour + minute / 60) * HOUR_SLOT_WIDTH
    const width = 165 // standard EPG show pill width

    // Prevent direct overlapping if 2 shows start at exact same minute
    let end = left + width
    for (const pos of assignedPositions) {
      if (Math.abs(pos.start - left) < width) {
        left = pos.end + 8
        end = left + width
      }
    }
    assignedPositions.push({ start: left, end })

    const mStr = String(minute).padStart(2, '0')
    const timeDisplay = anime.airingTime || `${hour}:${mStr}`

    blocks.push({
      anime,
      left,
      width,
      timeDisplay,
      dayLabel: dayKey
    })
  }

  return blocks.sort((a, b) => a.left - b.left)
}

// Current list of animes for selected day (Cards view)
const currentDayAnimes = computed<AnimeSearchResult[]>(() => {
  const found = getScheduleForDay(selectedDay.value)
  return found ? found.animes : []
})

// Count animes per day
function getDayAnimeCount(dayKey: string): number {
  const found = getScheduleForDay(dayKey)
  return found ? found.animes.length : 0
}

// Timeline scroll container ref
const timelineScrollRef = ref<HTMLElement | null>(null)

function scrollToCurrentTime() {
  if (!timelineScrollRef.value) return
  const targetX = Math.max(0, currentTimePositionX.value - 280)
  timelineScrollRef.value.scrollTo({ left: targetX, behavior: 'smooth' })
}

function setFocusAnime(anime: AnimeSearchResult, dayLabel = '') {
  focusedAnime.value = anime
  focusedDayLabel.value = dayLabel || anime.airingTime || ''
}

// Select initial focused anime
function initFocusedAnime() {
  if (props.schedules.length === 0) return

  // Try today first
  const todaySched = getScheduleForDay(todayKey)
  if (todaySched && todaySched.animes.length > 0) {
    setFocusAnime(todaySched.animes[0], todayKey)
    return
  }

  // Fallback to first available day with anime
  for (const d of standardDays) {
    const s = getScheduleForDay(d.key)
    if (s && s.animes.length > 0) {
      setFocusAnime(s.animes[0], d.key)
      selectedDay.value = d.key
      return
    }
  }
}

onMounted(() => {
  updateCurrentTime()
  timeInterval = setInterval(updateCurrentTime, 1000)
  initFocusedAnime()

  // Scroll to current time on mount after render
  nextTick(() => {
    setTimeout(scrollToCurrentTime, 400)
  })
})

onUnmounted(() => {
  if (timeInterval) clearInterval(timeInterval)
})
</script>

<template>
  <section class="max-w-7xl mx-auto px-3 sm:px-8 pt-6 pb-20 select-none">
    <!-- Top Header Bar with Live Badge & View Modes -->
    <div class="flex flex-col md:flex-row md:items-center justify-between gap-4 mb-6">
      <div>
        <div class="flex items-center gap-2 mb-1">
          <CalendarDays class="w-6 h-6 text-md-primary" />
          <h2 class="text-2xl sm:text-3xl font-extrabold text-md-on-surface font-sans tracking-tight">
            Lịch Chiếu Phim Anime
          </h2>
          <!-- Live indicator -->
          <span class="inline-flex items-center gap-1.5 px-2.5 py-0.5 rounded-full bg-emerald-500/10 border border-emerald-500/30 text-[11px] font-mono font-bold text-emerald-400 ml-2">
            <span class="w-2 h-2 rounded-full bg-emerald-400 animate-pulse" />
            <span>LIVE</span>
          </span>
        </div>
        <p class="text-xs sm:text-sm text-md-on-surface-variant font-sans">
          Hướng dẫn truyền hình & lịch phát sóng các tập phim mới nhất trên <span class="capitalize font-bold text-md-on-surface">{{ currentProvider }}</span>
        </p>
      </div>

      <!-- Right Controls: View switcher & Live Clock -->
      <div class="flex items-center gap-3">
        <!-- Live Clock Pill -->
        <div class="hidden sm:inline-flex items-center gap-2 px-3.5 py-1.5 rounded-full bg-md-surface-container border border-md-outline-variant/30 text-xs font-mono text-md-on-surface">
          <Clock class="w-3.5 h-3.5 text-md-primary" />
          <span class="font-bold">{{ currentTimeFormatted }}</span>
        </div>

        <!-- Jump to Now Button -->
        <button
          v-if="viewMode === 'epg'"
          @click="scrollToCurrentTime"
          class="px-3.5 py-1.5 rounded-full text-xs font-mono font-bold bg-md-surface-container-high hover:bg-md-primary hover:text-md-on-primary text-md-on-surface border border-md-outline-variant/30 transition-all cursor-pointer flex items-center gap-1.5"
          title="Cuộn đến thời gian hiện tại"
        >
          <Radio class="w-3.5 h-3.5 text-emerald-400" />
          <span>Hiện tại</span>
        </button>

        <!-- Material 3 Segmented Button for View Mode -->
        <div class="inline-flex p-1 rounded-full bg-md-surface-container border border-md-outline-variant/30 shadow-elevation-1">
          <button
            @click="viewMode = 'epg'"
            :class="[
              'px-3.5 py-1.5 rounded-full text-xs font-sans font-bold transition-all duration-200 cursor-pointer flex items-center gap-1.5',
              viewMode === 'epg'
                ? 'bg-md-primary-container text-md-on-primary-container shadow-elevation-1'
                : 'text-md-on-surface-variant hover:text-md-on-surface'
            ]"
          >
            <Tv class="w-3.5 h-3.5" />
            <span>Lưới TV Guide</span>
          </button>
          <button
            @click="viewMode = 'cards'"
            :class="[
              'px-3.5 py-1.5 rounded-full text-xs font-sans font-bold transition-all duration-200 cursor-pointer flex items-center gap-1.5',
              viewMode === 'cards'
                ? 'bg-md-primary-container text-md-on-primary-container shadow-elevation-1'
                : 'text-md-on-surface-variant hover:text-md-on-surface'
            ]"
          >
            <CalendarDays class="w-3.5 h-3.5" />
            <span>Theo ngày</span>
          </button>
        </div>
      </div>
    </div>

    <!-- Spotlight Preview Header Pane (Google TV / EPG Guide Header) -->
    <div
      v-if="focusedAnime"
      class="mb-6 p-4 sm:p-6 rounded-3xl bg-md-surface-container border border-md-outline-variant/30 shadow-elevation-2 flex flex-col sm:flex-row gap-5 items-start transition-all duration-300"
    >
      <!-- Anime Poster -->
      <div class="relative w-28 sm:w-36 md:w-44 aspect-[2/3] rounded-2xl overflow-hidden bg-md-surface-container-low shrink-0 border border-md-outline-variant/30 shadow-elevation-3 group">
        <img
          :src="focusedAnime.cover || focusedAnime.thumbnail || ''"
          :alt="focusedAnime.title"
          class="w-full h-full object-cover transition-transform duration-500 group-hover:scale-105"
        />
        <div class="absolute inset-0 bg-gradient-to-t from-black/80 via-transparent to-transparent pointer-events-none" />
        <!-- Quick Play button on hover -->
        <button
          @click="emit('play', focusedAnime)"
          class="absolute inset-0 m-auto w-12 h-12 rounded-full bg-md-primary text-md-on-primary flex items-center justify-center opacity-0 group-hover:opacity-100 transition-opacity duration-200 shadow-elevation-3 cursor-pointer"
          title="Xem ngay"
        >
          <Play class="w-6 h-6 fill-current ml-0.5" />
        </button>
      </div>

      <!-- Anime Metadata & Synopsis -->
      <div class="flex-1 flex flex-col justify-between h-full space-y-3">
        <div>
          <!-- Title & Subtitle -->
          <h3 class="text-xl sm:text-2xl font-extrabold text-md-on-surface font-sans line-clamp-1 tracking-tight">
            {{ focusedAnime.title }}
          </h3>
          <p v-if="focusedAnime.titleAlt || focusedAnime.originalTitle" class="text-xs sm:text-sm text-md-on-surface-variant font-sans line-clamp-1">
            {{ focusedAnime.titleAlt || focusedAnime.originalTitle }}
          </p>

          <!-- Badges line (Google TV style) -->
          <div class="flex flex-wrap items-center gap-2 pt-2 text-xs font-mono">
            <!-- Airing Tag -->
            <span class="px-2.5 py-0.5 rounded-full bg-md-tertiary-container text-md-on-tertiary-container font-bold text-[11px] uppercase tracking-wider">
              {{ focusedDayLabel || focusedAnime.airingTime || 'Lịch chiếu' }}
            </span>

            <!-- Airing Time Pill -->
            <span v-if="focusedAnime.airingTime" class="inline-flex items-center gap-1 px-2.5 py-0.5 rounded-full bg-md-surface-container-high border border-md-outline-variant/40 text-md-on-surface font-semibold text-[11px]">
              <Clock class="w-3 h-3 text-md-primary" />
              <span>{{ focusedAnime.airingTime }}</span>
            </span>

            <!-- Countdown Pill -->
            <span v-if="focusedAnime.airingDelay" class="px-2.5 py-0.5 rounded-full bg-md-primary/10 border border-md-primary/30 text-md-primary font-bold text-[11px]">
              {{ focusedAnime.airingDelay }}
            </span>

            <!-- Rating -->
            <span v-if="focusedAnime.rating" class="inline-flex items-center gap-1 px-2 py-0.5 rounded-full bg-amber-500/10 text-amber-300 font-bold text-[11px]">
              <Star class="w-3 h-3 fill-current text-amber-400" />
              <span>{{ focusedAnime.rating }}</span>
            </span>

            <!-- Quality badge -->
            <span class="px-2 py-0.5 rounded text-[10px] font-bold bg-md-surface-container-highest text-md-on-surface-variant border border-md-outline-variant/30">
              HD VIETSUB
            </span>
          </div>

          <!-- Synopsis Text -->
          <p class="text-xs sm:text-sm text-md-on-surface-variant font-sans line-clamp-2 sm:line-clamp-3 pt-2.5 leading-relaxed">
            {{ cleanText(focusedAnime.description || focusedAnime.synopsis) || 'Theo dõi tập phim mới phát sóng theo lịch trình.' }}
          </p>
        </div>

        <!-- Action Buttons -->
        <div class="flex items-center gap-3 pt-1">
          <button
            @click="emit('play', focusedAnime)"
            class="px-5 py-2.5 rounded-full bg-md-primary hover:bg-md-primary/90 text-md-on-primary font-sans font-bold text-xs sm:text-sm flex items-center gap-2 transition-all cursor-pointer shadow-elevation-2 active:scale-95"
          >
            <Play class="w-4 h-4 fill-current ml-0.5" />
            <span>Xem ngay</span>
          </button>

          <button
            @click="emit('click', focusedAnime)"
            class="px-4 py-2.5 rounded-full bg-md-surface-container-high hover:bg-md-surface-container-highest text-md-on-surface font-sans font-semibold text-xs sm:text-sm flex items-center gap-1.5 transition-all border border-md-outline-variant/30 cursor-pointer"
          >
            <Info class="w-4 h-4" />
            <span>Chi tiết</span>
          </button>
        </div>
      </div>
    </div>

    <!-- SKELETON LOADING STATE -->
    <div v-if="isLoading" class="space-y-4">
      <div class="h-44 rounded-3xl bg-md-surface-container-high/60 animate-pulse border border-md-outline-variant/20" />
      <div class="h-96 rounded-3xl bg-md-surface-container-high/60 animate-pulse border border-md-outline-variant/20" />
    </div>

    <!-- VIEW 1: EPG TV GUIDE TIMELINE (Like Google TV / Live Channels image) -->
    <div
      v-else-if="viewMode === 'epg'"
      class="rounded-3xl bg-md-surface-container border border-md-outline-variant/30 overflow-hidden shadow-elevation-2"
    >
      <!-- Timeline Horizontal Scroll Viewport -->
      <div
        ref="timelineScrollRef"
        class="overflow-x-auto custom-scrollbar relative"
        style="max-width: 100%;"
      >
        <!-- TIMELINE RULER HEADER (Sticky along top) -->
        <div
          class="sticky top-0 z-30 flex bg-md-surface-container-high border-b border-md-outline-variant/30"
          :style="{ minWidth: `${TOTAL_TIMELINE_WIDTH + 180}px` }"
        >
          <!-- Left Corner: Channel / Date dropdown -->
          <div class="sticky left-0 z-40 w-44 sm:w-52 shrink-0 bg-md-surface-container-highest border-r border-md-outline-variant/30 px-4 py-3 flex items-center justify-between shadow-elevation-1">
            <div class="flex items-center gap-2">
              <CalendarDays class="w-4 h-4 text-md-primary" />
              <span class="text-xs font-bold text-md-on-surface font-sans uppercase tracking-wider">
                Kênh / Ngày
              </span>
            </div>
            <span class="text-[10px] font-mono font-bold text-emerald-400 bg-emerald-500/10 px-1.5 py-0.5 rounded">
              24H
            </span>
          </div>

          <!-- Time slots along horizontal ruler -->
          <div class="flex relative flex-1">
            <!-- Current Time Pin / Triangle Marker -->
            <div
              class="absolute top-0 flex flex-col items-center pointer-events-none z-30 transition-all duration-300"
              :style="{ left: `${currentTimePositionX}px`, transform: 'translateX(-50%)' }"
            >
              <div class="w-0 h-0 border-l-[6px] border-l-transparent border-r-[6px] border-r-transparent border-t-[8px] border-t-emerald-400" />
            </div>

            <!-- Hour slots -->
            <div
              v-for="slot in timelineHours.slice(0, 24)"
              :key="slot.hour"
              class="shrink-0 border-r border-md-outline-variant/20 px-3 py-2.5 flex flex-col justify-center"
              :style="{ width: `${HOUR_SLOT_WIDTH}px` }"
            >
              <span class="text-xs font-mono font-bold text-md-on-surface">
                {{ slot.label12 }}
              </span>
              <span class="text-[10px] font-mono text-md-on-surface-variant/70">
                {{ slot.label24 }}
              </span>
            </div>
          </div>
        </div>

        <!-- EPG GUIDE ROWS (One row per Day of the Week) -->
        <div
          class="relative divide-y divide-md-outline-variant/20"
          :style="{ minWidth: `${TOTAL_TIMELINE_WIDTH + 180}px` }"
        >
          <!-- Current Time Vertical Green Guide Line -->
          <div
            class="absolute top-0 bottom-0 pointer-events-none z-20 transition-all duration-300"
            :style="{ left: `${currentTimePositionX + 180}px` }"
          >
            <div class="w-0.5 h-full bg-emerald-400/70 shadow-[0_0_8px_rgba(52,211,153,0.8)]" />
          </div>

          <!-- Day Row -->
          <div
            v-for="d in standardDays"
            :key="d.key"
            class="flex items-center min-h-[76px] hover:bg-md-surface-container-high/30 transition-colors group/row"
          >
            <!-- Left Sticky Channel / Day Card (Like 46.4 GRIT in screenshot) -->
            <div
              class="sticky left-0 z-20 w-44 sm:w-52 shrink-0 bg-md-surface-container border-r border-md-outline-variant/30 p-3 flex items-center justify-between shadow-elevation-1 group-hover/row:bg-md-surface-container-high transition-colors"
            >
              <div class="flex items-center gap-3">
                <span class="text-xs font-mono font-extrabold text-md-on-surface-variant/80">
                  {{ d.channel }}
                </span>
                <div>
                  <h4 class="text-sm font-bold text-md-on-surface font-sans">
                    {{ d.label }}
                  </h4>
                  <span class="text-[10px] font-mono text-md-on-surface-variant">
                    {{ getDayAnimeCount(d.key) }} anime
                  </span>
                </div>
              </div>

              <!-- Today Indicator Badge -->
              <span
                v-if="d.key === todayKey"
                class="px-1.5 py-0.5 rounded text-[9px] font-mono font-extrabold uppercase bg-emerald-500/20 text-emerald-400 border border-emerald-500/30"
              >
                Hôm nay
              </span>
            </div>

            <!-- Horizontal Track for Scheduled Anime Blocks -->
            <div class="relative flex-1 h-16 flex items-center">
              <!-- Empty state placeholder if no anime in this day -->
              <div
                v-if="getAnimeBlocksForDay(d.key).length === 0"
                class="absolute left-6 text-xs font-mono text-md-on-surface-variant/50 italic flex items-center gap-2"
              >
                <span>Chưa có lịch phát sóng vào {{ d.label }}</span>
              </div>

              <!-- Anime Blocks positioned along timeline -->
              <div
                v-for="block in getAnimeBlocksForDay(d.key)"
                :key="block.anime.id"
                @mouseenter="setFocusAnime(block.anime, d.label)"
                @click="setFocusAnime(block.anime, d.label)"
                @dblclick="emit('play', block.anime)"
                :style="{
                  position: 'absolute',
                  left: `${block.left}px`,
                  width: `${block.width}px`
                }"
                :class="[
                  'h-12 rounded-xl px-3 flex flex-col justify-center transition-all duration-200 cursor-pointer select-none border',
                  focusedAnime?.id === block.anime.id
                    ? 'bg-white text-zinc-950 font-black shadow-elevation-3 scale-[1.03] z-10 border-transparent ring-2 ring-emerald-400'
                    : 'bg-md-surface-container-high hover:bg-md-surface-container-highest text-md-on-surface border-md-outline-variant/30 hover:border-md-primary/50 shadow-elevation-1'
                ]"
                :title="block.anime.title"
              >
                <div class="flex items-center justify-between gap-1 mb-0.5">
                  <span
                    :class="[
                      'text-[10px] font-mono font-bold truncate',
                      focusedAnime?.id === block.anime.id ? 'text-emerald-700' : 'text-md-tertiary'
                    ]"
                  >
                    {{ block.timeDisplay }}
                  </span>
                  <span
                    v-if="block.anime.airingDelay"
                    :class="[
                      'text-[9px] font-mono px-1 rounded',
                      focusedAnime?.id === block.anime.id ? 'bg-zinc-200 text-zinc-700' : 'bg-md-surface-container text-md-on-surface-variant'
                    ]"
                  >
                    {{ block.anime.airingDelay.split(' ')[0] }}
                  </span>
                </div>
                <h5 class="text-xs font-bold truncate font-sans leading-tight">
                  {{ block.anime.title }}
                </h5>
              </div>
            </div>
          </div>
        </div>
      </div>
    </div>

    <!-- VIEW 2: CARDS GRID (By Day of Week) -->
    <div v-else class="space-y-6">
      <!-- Material 3 Filter Chips for Days of Week -->
      <div class="flex items-center gap-2 sm:gap-3 overflow-x-auto pb-2 no-scrollbar -mx-3 px-3 sm:mx-0 sm:px-0">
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
          <span
            v-if="d.key === todayKey"
            :class="[
              'px-1.5 py-0.5 rounded text-[10px] font-mono font-bold uppercase tracking-wider',
              selectedDay === d.key ? 'bg-white/20 text-white' : 'bg-md-tertiary-container text-md-on-tertiary-container'
            ]"
          >
            Hôm nay
          </span>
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

      <!-- Empty state if selected day has no animes -->
      <div
        v-if="currentDayAnimes.length === 0"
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
          @mouseenter="setFocusAnime(anime, selectedDay)"
        >
          <AnimeCard
            :anime="anime"
            @click="emit('click', anime)"
            @play="emit('play', anime)"
          />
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
    </div>
  </section>
</template>
