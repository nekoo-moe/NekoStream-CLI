<script setup lang="ts">
import { ref, computed, onMounted, onUnmounted, nextTick, watch } from 'vue'
import {
  CalendarDays,
  Clock,
  Play,
  Info,
  Tv,
  Radio,
  Star,
  Film,
  Building2
} from 'lucide-vue-next'
import type { DailySchedule, AnimeSearchResult } from '../types/anime'
import AnimeCard from './AnimeCard.vue'
import { fetchEnrichment, fetchAnimeDetail } from '../lib/api'

const props = defineProps<{
  schedules: DailySchedule[]
  isLoading: boolean
  currentProvider: string
}>()

const emit = defineEmits<{
  (e: 'click', anime: AnimeSearchResult): void
  (e: 'play', anime: AnimeSearchResult): void
}>()

// View Mode: 'epg' (TV Guide Grid) or 'cards' (Day Filter Cards)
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

// Enriched Metadata State for Focused Anime
interface EnrichedMeta {
  banner?: string
  cover?: string
  synopsis?: string
  genres?: string[]
  score?: number
  episodes?: number
  studios?: string[]
  status?: string
  year?: number
  titleAlt?: string
}

const enrichmentCache = new Map<string, EnrichedMeta>()
const currentEnriched = ref<EnrichedMeta | null>(null)
const isLoadingEnrichment = ref(false)
let enrichTimer: ReturnType<typeof setTimeout> | null = null

// Timeline Configuration:
// 27 hours from 00:00 (12:00 AM) to 02:00 AM (+1 Next Day) + 1 buffer column to prevent 23:30 overflow
const TOTAL_HOURS = 27
const HOUR_SLOT_WIDTH = 140
const TOTAL_TIMELINE_WIDTH = TOTAL_HOURS * HOUR_SLOT_WIDTH // 3780px
const CHANNEL_COLUMN_WIDTH = 208 // w-52

const timelineHours = Array.from({ length: TOTAL_HOURS }, (_, i) => {
  const h = i % 24
  const isNextDay = i >= 24
  const period = h >= 12 ? 'PM' : 'AM'
  const displayHour = h === 0 ? 12 : h > 12 ? h - 12 : h
  const label12 = isNextDay ? `${displayHour}:00 ${period} (+1)` : `${displayHour}:00 ${period}`
  const label24 = isNextDay ? `${String(h).padStart(2, '0')}:00 (+1)` : `${String(h).padStart(2, '0')}:00`
  return {
    hour: i,
    label12,
    label24
  }
})

// Live Time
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

// Position of the current time line in pixels along timeline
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
    const width = 175 // standard EPG show pill width

    // Prevent direct overlapping if 2 shows start at exact same time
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

// Count animes per day
function getDayAnimeCount(dayKey: string): number {
  const found = getScheduleForDay(dayKey)
  return found ? found.animes.length : 0
}

// Timeline DOM Ref & Pan/Drag-to-Scroll implementation
const timelineScrollRef = ref<HTMLElement | null>(null)
const isDragging = ref(false)
let dragStartX = 0
let scrollLeftStart = 0
let hasDragged = false

function onMouseDown(e: MouseEvent) {
  if (e.button !== 0 || !timelineScrollRef.value) return
  isDragging.value = true
  hasDragged = false
  dragStartX = e.pageX
  scrollLeftStart = timelineScrollRef.value.scrollLeft
}

function onMouseMove(e: MouseEvent) {
  if (!isDragging.value || !timelineScrollRef.value) return
  const delta = e.pageX - dragStartX
  if (Math.abs(delta) > 5) {
    hasDragged = true
  }
  timelineScrollRef.value.scrollLeft = scrollLeftStart - delta
}

function onMouseUp() {
  isDragging.value = false
}

function onMouseLeave() {
  isDragging.value = false
}

function onWheelScroll(e: WheelEvent) {
  if (!timelineScrollRef.value) return
  // If vertical wheel scroll is dominant, convert it to horizontal timeline scrolling
  if (Math.abs(e.deltaY) > Math.abs(e.deltaX)) {
    e.preventDefault()
    timelineScrollRef.value.scrollLeft += e.deltaY * 1.2
  }
}

function scrollToCurrentTime() {
  if (!timelineScrollRef.value) return
  const targetX = Math.max(0, currentTimePositionX.value - 240)
  timelineScrollRef.value.scrollTo({ left: targetX, behavior: 'smooth' })
}

// Auto-focus immediately on the earliest hour with anime (not 00:00 AM empty hours)
function focusInitialShowTime() {
  if (!timelineScrollRef.value || props.schedules.length === 0) return

  let earliestHour = 24
  for (const s of props.schedules) {
    for (const a of s.animes) {
      const { hour } = parseAiringTime(a.airingTime)
      if (hour < earliestHour) {
        earliestHour = hour
      }
    }
  }

  // If earliest hour found is e.g. 15 (15:30), scroll to 1.2 hours before it (13:30 - 14:00)
  const targetHour = earliestHour < 24 ? Math.max(0, earliestHour - 1.2) : 14
  const targetX = targetHour * HOUR_SLOT_WIDTH

  timelineScrollRef.value.scrollTo({
    left: targetX,
    behavior: 'smooth'
  })
}

// Set Focused Anime and Enrich with Real Synopsis & Metadata
async function setFocusAnime(anime: AnimeSearchResult, dayLabel = '') {
  focusedAnime.value = anime
  focusedDayLabel.value = dayLabel || anime.airingTime || ''

  const cacheKey = anime.title.trim().toLowerCase()
  if (enrichmentCache.has(cacheKey)) {
    currentEnriched.value = enrichmentCache.get(cacheKey)!
    isLoadingEnrichment.value = false
    return
  }

  if (enrichTimer) clearTimeout(enrichTimer)
  isLoadingEnrichment.value = true

  enrichTimer = setTimeout(async () => {
    try {
      const [metaRes, detailRes] = await Promise.allSettled([
        fetchEnrichment(anime.title, anime.titleAlt || anime.originalTitle),
        fetchAnimeDetail(anime.id, props.currentProvider).catch(() => null)
      ])

      const meta = metaRes.status === 'fulfilled' ? metaRes.value : null
      const detail = detailRes.status === 'fulfilled' && detailRes.value ? detailRes.value.detail : null

      // Choose most informative synopsis (prefer Vietnamese if valid, else AniList)
      let bestSynopsis = ''
      if (detail?.description && detail.description.length > 30 && !detail.description.includes('kanefusa')) {
        bestSynopsis = cleanText(detail.description)
      } else if (meta?.synopsis) {
        bestSynopsis = cleanText(meta.synopsis)
      } else if (anime.description && anime.description.length > 20) {
        bestSynopsis = cleanText(anime.description)
      }

      // Merge genres
      const genresSet = new Set<string>()
      if (detail?.genres) detail.genres.forEach((g) => genresSet.add(g))
      if (meta?.genres) meta.genres.forEach((g) => genresSet.add(g))
      if (anime.tags) anime.tags.forEach((g) => genresSet.add(g))

      const enriched: EnrichedMeta = {
        banner: meta?.banner || detail?.banner,
        cover: meta?.cover || detail?.cover || anime.cover || anime.thumbnail,
        synopsis: bestSynopsis,
        genres: Array.from(genresSet).slice(0, 5),
        score: detail?.rating || (meta?.score ? meta.score / 10 : anime.rating),
        episodes: detail?.episodeCount || meta?.episodes || anime.totalEpisodes,
        studios: meta?.studios || [],
        status: detail?.status || meta?.status || anime.status,
        year: detail?.year || meta?.year || anime.year,
        titleAlt: anime.titleAlt || detail?.titleAlt
      }

      enrichmentCache.set(cacheKey, enriched)
      if (focusedAnime.value?.id === anime.id) {
        currentEnriched.value = enriched
      }
    } catch {
      /* non-fatal */
    } finally {
      if (focusedAnime.value?.id === anime.id) {
        isLoadingEnrichment.value = false
      }
    }
  }, 100)
}

function handleBlockClick(anime: AnimeSearchResult, dayLabel: string) {
  // If user was dragging/panning the table, ignore click
  if (hasDragged) return
  setFocusAnime(anime, dayLabel)
}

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

// Watch schedules change to auto-focus and initialize
watch(
  () => props.schedules,
  (newSched) => {
    if (newSched && newSched.length > 0) {
      initFocusedAnime()
      nextTick(() => {
        setTimeout(focusInitialShowTime, 350)
      })
    }
  },
  { immediate: true }
)

onMounted(() => {
  updateCurrentTime()
  timeInterval = setInterval(updateCurrentTime, 1000)

  // Attach non-passive wheel listener to allow horizontal scroll conversion
  if (timelineScrollRef.value) {
    timelineScrollRef.value.addEventListener('wheel', onWheelScroll, { passive: false })
  }

  nextTick(() => {
    setTimeout(focusInitialShowTime, 400)
  })
})

onUnmounted(() => {
  if (timeInterval) clearInterval(timeInterval)
  if (enrichTimer) clearTimeout(enrichTimer)
  if (timelineScrollRef.value) {
    timelineScrollRef.value.removeEventListener('wheel', onWheelScroll)
  }
})

// Current day animes for cards view
const currentDayAnimes = computed<AnimeSearchResult[]>(() => {
  const found = getScheduleForDay(selectedDay.value)
  return found ? found.animes : []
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
          class="px-3.5 py-1.5 rounded-full text-xs font-mono font-bold bg-md-surface-container-high hover:bg-md-primary hover:text-md-on-primary text-md-on-surface border border-md-outline-variant/30 transition-all cursor-pointer flex items-center gap-1.5 active:scale-95"
          title="Cuộn timeline đến mốc thời gian hiện tại"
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

    <!-- Spotlight Preview Header Pane (Google TV / EPG Guide Header with Rich AniList Data) -->
    <div
      v-if="focusedAnime"
      class="relative mb-6 p-5 sm:p-6 rounded-3xl bg-md-surface-container border border-md-outline-variant/30 shadow-elevation-2 overflow-hidden transition-all duration-300"
    >
      <!-- Ambient Backdrop Banner (if available) -->
      <div
        v-if="currentEnriched?.banner"
        class="absolute inset-0 bg-cover bg-center opacity-25 filter blur-[2px] transition-all duration-700 pointer-events-none scale-105"
        :style="{ backgroundImage: `url(${currentEnriched.banner})` }"
      />
      <div class="absolute inset-0 bg-gradient-to-r from-md-surface-container via-md-surface-container/90 to-md-surface-container/70 pointer-events-none" />

      <!-- Content Container -->
      <div class="relative z-10 flex flex-col sm:flex-row gap-5 items-start">
        <!-- Anime Poster -->
        <div class="relative w-28 sm:w-36 md:w-44 aspect-[2/3] rounded-2xl overflow-hidden bg-md-surface-container-low shrink-0 border border-md-outline-variant/40 shadow-elevation-3 group">
          <img
            :src="currentEnriched?.cover || focusedAnime.cover || focusedAnime.thumbnail || ''"
            :alt="focusedAnime.title"
            class="w-full h-full object-cover transition-transform duration-500 group-hover:scale-105"
          />
          <div class="absolute inset-0 bg-gradient-to-t from-black/80 via-transparent to-transparent pointer-events-none" />
          <!-- Quick Play button on poster hover -->
          <button
            @click="emit('play', focusedAnime)"
            class="absolute inset-0 m-auto w-12 h-12 rounded-full bg-md-primary text-md-on-primary flex items-center justify-center opacity-0 group-hover:opacity-100 transition-opacity duration-200 shadow-elevation-3 cursor-pointer"
            title="Xem ngay"
          >
            <Play class="w-6 h-6 fill-current ml-0.5" />
          </button>
        </div>

        <!-- Anime Metadata & Full Rich Synopsis -->
        <div class="flex-1 flex flex-col justify-between h-full space-y-3">
          <div>
            <!-- Title & Subtitle -->
            <h3 class="text-xl sm:text-2xl font-extrabold text-md-on-surface font-sans line-clamp-1 tracking-tight">
              {{ focusedAnime.title }}
            </h3>
            <p
              v-if="currentEnriched?.titleAlt || focusedAnime.titleAlt || focusedAnime.originalTitle"
              class="text-xs sm:text-sm text-md-on-surface-variant font-sans line-clamp-1 italic pt-0.5"
            >
              {{ currentEnriched?.titleAlt || focusedAnime.titleAlt || focusedAnime.originalTitle }}
            </p>

            <!-- Badges line (Google TV / EPG Guide style) -->
            <div class="flex flex-wrap items-center gap-2 pt-2 text-xs font-mono">
              <!-- Airing Day Tag -->
              <span class="px-2.5 py-0.5 rounded-full bg-md-tertiary-container text-md-on-tertiary-container font-bold text-[11px] uppercase tracking-wider">
                {{ focusedDayLabel || focusedAnime.airingTime || 'Lịch chiếu' }}
              </span>

              <!-- Airing Time Pill -->
              <span v-if="focusedAnime.airingTime" class="inline-flex items-center gap-1 px-2.5 py-0.5 rounded-full bg-md-surface-container-high border border-md-outline-variant/40 text-md-on-surface font-semibold text-[11px]">
                <Clock class="w-3 h-3 text-md-primary" />
                <span>{{ focusedAnime.airingTime }}</span>
              </span>

              <!-- Countdown Delay Pill -->
              <span v-if="focusedAnime.airingDelay" class="px-2.5 py-0.5 rounded-full bg-md-primary/10 border border-md-primary/30 text-md-primary font-bold text-[11px]">
                {{ focusedAnime.airingDelay }}
              </span>

              <!-- Rating Score -->
              <span v-if="currentEnriched?.score || focusedAnime.rating" class="inline-flex items-center gap-1 px-2 py-0.5 rounded-full bg-amber-500/10 text-amber-300 font-bold text-[11px]">
                <Star class="w-3 h-3 fill-current text-amber-400" />
                <span>{{ (currentEnriched?.score || focusedAnime.rating)?.toFixed(1) }}</span>
              </span>

              <!-- Studio Tag -->
              <span v-if="currentEnriched?.studios && currentEnriched.studios.length > 0" class="inline-flex items-center gap-1 px-2 py-0.5 rounded-full bg-md-surface-container-highest text-md-on-surface text-[10px] font-sans font-medium border border-md-outline-variant/30">
                <Building2 class="w-3 h-3 text-md-primary" />
                <span>{{ currentEnriched.studios[0] }}</span>
              </span>

              <!-- Total Episodes -->
              <span v-if="currentEnriched?.episodes" class="inline-flex items-center gap-1 px-2 py-0.5 rounded-full bg-md-surface-container-highest text-md-on-surface text-[10px] font-sans font-medium border border-md-outline-variant/30">
                <Film class="w-3 h-3 text-md-tertiary" />
                <span>{{ currentEnriched.episodes }} Tập</span>
              </span>

              <!-- Quality -->
              <span class="px-2 py-0.5 rounded text-[10px] font-bold bg-md-surface-container-highest text-md-on-surface-variant border border-md-outline-variant/30">
                HD VIETSUB
              </span>
            </div>

            <!-- Genres Pills -->
            <div v-if="currentEnriched?.genres && currentEnriched.genres.length > 0" class="flex flex-wrap items-center gap-1.5 pt-2">
              <span
                v-for="genre in currentEnriched.genres"
                :key="genre"
                class="px-2.5 py-0.5 rounded-full bg-md-surface-container-high text-md-on-surface-variant text-[11px] font-sans font-medium border border-md-outline-variant/20"
              >
                {{ genre }}
              </span>
            </div>

            <!-- Real Synopsis / Plot Content -->
            <div class="pt-2.5">
              <!-- Loading shimmer for synopsis -->
              <div v-if="isLoadingEnrichment" class="space-y-1.5 py-1">
                <div class="h-3.5 w-4/5 rounded bg-md-outline-variant/30 animate-pulse" />
                <div class="h-3.5 w-3/5 rounded bg-md-outline-variant/20 animate-pulse" />
              </div>
              <!-- Real synopsis text -->
              <p
                v-else-if="currentEnriched?.synopsis"
                class="text-xs sm:text-sm text-md-on-surface font-sans line-clamp-3 sm:line-clamp-4 leading-relaxed"
              >
                {{ currentEnriched.synopsis }}
              </p>
              <!-- Clean fallback -->
              <p
                v-else
                class="text-xs sm:text-sm text-md-on-surface-variant font-sans line-clamp-2 leading-relaxed"
              >
                {{ cleanText(focusedAnime.description) || 'Theo dõi tập phim mới phát sóng theo lịch trình phát sóng chính thức.' }}
              </p>
            </div>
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
    </div>

    <!-- SKELETON LOADING STATE -->
    <div v-if="isLoading" class="space-y-4">
      <div class="h-44 rounded-3xl bg-md-surface-container-high/60 animate-pulse border border-md-outline-variant/20" />
      <div class="h-96 rounded-3xl bg-md-surface-container-high/60 animate-pulse border border-md-outline-variant/20" />
    </div>

    <!-- VIEW 1: EPG TV GUIDE TIMELINE (With Drag-to-Scroll Pan & Complete 24h+ Hours) -->
    <div
      v-else-if="viewMode === 'epg'"
      class="rounded-3xl bg-md-surface-container border border-md-outline-variant/30 overflow-hidden shadow-elevation-2"
    >
      <!-- Timeline Horizontal Scroll Viewport (Mouse Drag-to-Scroll Pan) -->
      <div
        ref="timelineScrollRef"
        @mousedown="onMouseDown"
        @mousemove="onMouseMove"
        @mouseup="onMouseUp"
        @mouseleave="onMouseLeave"
        :class="[
          'overflow-x-auto custom-scrollbar relative select-none',
          isDragging ? 'cursor-grabbing' : 'cursor-grab'
        ]"
        style="max-width: 100%;"
      >
        <!-- TIMELINE RULER HEADER (Sticky along top) -->
        <div
          class="sticky top-0 z-30 flex bg-md-surface-container-high border-b border-md-outline-variant/30"
          :style="{ width: `${TOTAL_TIMELINE_WIDTH + CHANNEL_COLUMN_WIDTH}px` }"
        >
          <!-- Left Corner: Channel / Date dropdown -->
          <div class="sticky left-0 z-40 w-48 sm:w-52 shrink-0 bg-md-surface-container-highest border-r border-md-outline-variant/30 px-4 py-3 flex items-center justify-between shadow-elevation-1">
            <div class="flex items-center gap-2">
              <CalendarDays class="w-4 h-4 text-md-primary" />
              <span class="text-xs font-bold text-md-on-surface font-sans uppercase tracking-wider">
                Kênh / Ngày
              </span>
            </div>
            <span class="text-[10px] font-mono font-bold text-emerald-400 bg-emerald-500/10 px-1.5 py-0.5 rounded">
              24H+
            </span>
          </div>

          <!-- Time slots along horizontal ruler (00:00 to 02:00 AM next day) -->
          <div class="flex relative" :style="{ width: `${TOTAL_TIMELINE_WIDTH}px` }">
            <!-- Current Time Pin / Triangle Marker -->
            <div
              class="absolute top-0 flex flex-col items-center pointer-events-none z-30 transition-all duration-300"
              :style="{ left: `${currentTimePositionX}px`, transform: 'translateX(-50%)' }"
            >
              <div class="w-0 h-0 border-l-[6px] border-l-transparent border-r-[6px] border-r-transparent border-t-[8px] border-t-emerald-400" />
            </div>

            <!-- Hour slots across ruler -->
            <div
              v-for="slot in timelineHours"
              :key="slot.hour"
              class="shrink-0 border-r border-md-outline-variant/20 px-3 py-2.5 flex flex-col justify-center"
              :style="{ width: `${HOUR_SLOT_WIDTH}px` }"
            >
              <span class="text-xs font-mono font-bold text-md-on-surface truncate">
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
          :style="{ width: `${TOTAL_TIMELINE_WIDTH + CHANNEL_COLUMN_WIDTH}px` }"
        >
          <!-- Current Time Vertical Green Guide Line -->
          <div
            class="absolute top-0 bottom-0 pointer-events-none z-20 transition-all duration-300"
            :style="{ left: `${currentTimePositionX + CHANNEL_COLUMN_WIDTH}px` }"
          >
            <div class="w-0.5 h-full bg-emerald-400/70 shadow-[0_0_8px_rgba(52,211,153,0.8)]" />
          </div>

          <!-- Day Row -->
          <div
            v-for="d in standardDays"
            :key="d.key"
            class="flex items-center min-h-[82px] hover:bg-md-surface-container-high/30 transition-colors group/row"
          >
            <!-- Left Sticky Channel / Day Card -->
            <div
              class="sticky left-0 z-20 w-48 sm:w-52 shrink-0 bg-md-surface-container border-r border-md-outline-variant/30 p-3 flex items-center justify-between shadow-elevation-1 group-hover/row:bg-md-surface-container-high transition-colors"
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

            <!-- Horizontal Track for Scheduled Anime Blocks (Full width with hour gridlines) -->
            <div
              class="relative h-18 flex items-center"
              :style="{ width: `${TOTAL_TIMELINE_WIDTH}px` }"
            >
              <!-- Background vertical grid lines for each hour -->
              <div class="absolute inset-0 flex pointer-events-none">
                <div
                  v-for="slot in timelineHours"
                  :key="slot.hour"
                  class="shrink-0 h-full border-r border-md-outline-variant/10"
                  :style="{ width: `${HOUR_SLOT_WIDTH}px` }"
                />
              </div>

              <!-- Empty state placeholder if no anime in this day -->
              <div
                v-if="getAnimeBlocksForDay(d.key).length === 0"
                class="absolute left-6 text-xs font-mono text-md-on-surface-variant/50 italic flex items-center gap-2 pointer-events-none"
              >
                <span>Chưa có lịch phát sóng vào {{ d.label }}</span>
              </div>

              <!-- Anime Blocks positioned along timeline -->
              <div
                v-for="block in getAnimeBlocksForDay(d.key)"
                :key="block.anime.id"
                @mouseenter="setFocusAnime(block.anime, d.label)"
                @click="handleBlockClick(block.anime, d.label)"
                @dblclick="emit('play', block.anime)"
                :style="{
                  position: 'absolute',
                  left: `${block.left}px`,
                  width: `${block.width}px`
                }"
                :class="[
                  'h-13 rounded-xl px-3 flex flex-col justify-center transition-all duration-200 cursor-pointer select-none border',
                  focusedAnime?.id === block.anime.id
                    ? 'bg-white text-zinc-950 font-black shadow-elevation-3 scale-[1.03] z-10 border-transparent ring-2 ring-emerald-400 dark:bg-white dark:text-zinc-950'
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
                      'text-[9px] font-mono px-1 rounded truncate',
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
