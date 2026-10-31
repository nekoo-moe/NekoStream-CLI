<script setup lang="ts">
import { ref, onMounted, computed } from 'vue'
import { partyClient, partyState } from './lib/party-client'
import { API_BASE } from './lib/api'
import CreatePartyDialog from './components/party/CreatePartyDialog.vue'
import PartySideSheet from './components/party/PartySideSheet.vue'
import VoiceControlBar from './components/party/VoiceControlBar.vue'
import WatchPartyStudio from './components/party/WatchPartyStudio.vue'
import WebPartyNoticeModal from './components/party/WebPartyNoticeModal.vue'
import DesktopOnlyPortal from './components/DesktopOnlyPortal.vue'
import { isDesktopApp } from './lib/platform'
import { voiceEngine } from './lib/webrtc-voice'
import type { PartyMember, ChatMessage, RoomSettings, PartyNavigateData } from './types/party'
import AmbientBackground from './components/AmbientBackground.vue'
import NavigationRail from './components/NavigationRail.vue'
import TopAppBar from './components/TopAppBar.vue'
import ProviderWarning from './components/ProviderWarning.vue'
import HeroBillboard from './components/HeroBillboard.vue'
import AnimeRail from './components/AnimeRail.vue'
import ContinueWatchingRail from './components/ContinueWatchingRail.vue'
import AnimeCard from './components/AnimeCard.vue'
import DetailModal from './components/DetailModal.vue'
import VideoPlayerModal from './components/VideoPlayerModal.vue'
import Footer from './components/Footer.vue'
import ScheduleView from './components/ScheduleView.vue'
import FavoritesView from './components/FavoritesView.vue'
import HistoryView from './components/HistoryView.vue'
import LoginModal from './components/LoginModal.vue'
import { ChevronLeft, ChevronRight, Tag, X } from 'lucide-vue-next'
import { getGenreByLabel } from './lib/genres'
import {
  fetchProviders,
  fetchHome,
  fetchCards,
  searchAnime,
  fetchAnimeDetail,
  fetchEpisodeServers,
  fetchStream,
  fetchSchedule,
  fetchGenreAnime,
  saveWatchProgress,
  fetchAuthStatus,
  logoutUser,
  updatePresence,
} from './lib/api'
import type {
  AnimeDetail,
  AnimeSearchResult,
  DailySchedule,
  Episode,
  HistoryItem,
  ProviderItem,
  StreamInfo,
  VideoServer,
  AuthStatus,
} from './types/anime'

// State
const providers = ref<ProviderItem[]>([])
const currentProvider = ref('animevietsub')
const currentTab = ref('home')
const selectedGenre = ref('Tất cả')

// Platform Detection
const isDesktop = computed(() => isDesktopApp())
const showWebPartyNotice = ref(false)
const webPartyCode = ref('')

// Auth State (AnimeVietsub)
const authStatus = ref<AuthStatus | null>(null)

const displayAuthStatus = computed(() => {
  if (isDesktop.value) {
    return authStatus.value
  }
  if (partyState.isGuestSession) {
    return null
  }
  return authStatus.value
})
const showLoginModal = ref(false)

async function refreshAuthStatus() {
  try {
    const status = await fetchAuthStatus(currentProvider.value)
    authStatus.value = status
  } catch (e) {
    console.warn('Could not fetch auth status', e)
  }
}

async function handleLogout() {
  try {
    await logoutUser(currentProvider.value)
    authStatus.value = {
      provider: currentProvider.value,
      loggedIn: false,
      cookieCount: 0,
      hasAuthLikeCookie: false,
    }
  } catch (e) {
    console.error('Logout error', e)
  }
}

function handleLoginSuccess(status: AuthStatus) {
  authStatus.value = status
  showLoginModal.value = false
}

// Schedule state
const schedules = ref<DailySchedule[]>([])
const isLoadingSchedule = ref(false)
const isLoadingSearch = ref(false)

// Genre Showcase State
const genreAnimes = ref<AnimeSearchResult[]>([])
const isLoadingGenre = ref(false)
const genrePage = ref(1)

const activeGenreIcon = computed(() => {
  const g = getGenreByLabel(selectedGenre.value)
  return g?.icon || Tag
})

// Home Feed Data
const trendingAnimes = ref<AnimeSearchResult[]>([])
const latestAnimes = ref<AnimeSearchResult[]>([])
const upcomingAnimes = ref<AnimeSearchResult[]>([])
const continueWatching = ref<HistoryItem[]>([])
const searchResults = ref<AnimeSearchResult[]>([])
const isSearching = ref(false)
const isLoadingHome = ref(true)

// Detail Modal State
const selectedAnime = ref<AnimeSearchResult | null>(null)

// Global Persistent Watch Party State
const showCreatePartyModal = ref(false)
const showPartySideSheet = ref(false)
const partyMembers = ref<PartyMember[]>([])
const partyChatMessages = ref<ChatMessage[]>([])
const partySettings = ref<RoomSettings>({ allowPeerControl: false, locked: false })
const unreadChatCount = ref(0)
const voiceConnected = ref(false)

const isPartyActive = computed(() => partyClient.isConnected && !!partyClient.room)
const partyMemberCount = computed(() => partyMembers.value.length)

async function handlePartyJoined() {
  try {
    await voiceEngine.init(
      (targetVol) => {
        // audio ducking handled in player
      },
      () => {}
    )
    voiceConnected.value = true
  } catch (err) {
    console.warn('Voice init failed or mic denied:', err)
    voiceConnected.value = false
  }

  // If room has homeFeed, mirror it immediately (0ms instant sync)
  const publicRoom = partyClient.room as any
  if (publicRoom?.homeFeed) {
    const feed = publicRoom.homeFeed
    if (Array.isArray(feed.trending) && feed.trending.length > 0) {
      trendingAnimes.value = feed.trending
    }
    if (Array.isArray(feed.latest)) {
      latestAnimes.value = feed.latest
    }
    if (Array.isArray(feed.upcoming)) {
      upcomingAnimes.value = feed.upcoming
    }
    isLoadingHome.value = false
  }

  // If room already has active playback with mediaContext, sync immediately (0-fetch mirror)
  const playback = (partyClient.room?.playback as any)
  if (playback?.mediaContext?.stream) {
    const mc = playback.mediaContext
    if (mc.animeDetail) selectedAnime.value = mc.animeDetail
    if (Array.isArray(mc.episodes)) animeEpisodes.value = mc.episodes
    if (mc.server) {
      currentServer.value = mc.server
      episodeServers.value = [mc.server]
    }
    if (mc.episode) selectedEpisode.value = mc.episode
    currentStream.value = mc.stream
    currentPlayingAnimeTitle.value = selectedAnime.value?.title || mc.animeDetail?.title || ''
    currentPlayingEpisodeTitle.value = selectedEpisode.value?.title || mc.episode?.title || 'Tập phim'
    showCreatePartyModal.value = false
  }
}

function leavePartyRoom() {
  partyClient.disconnect()
  voiceEngine.destroy()
  voiceConnected.value = false
  showPartySideSheet.value = false
  if (typeof window !== 'undefined') {
    const url = new URL(window.location.href)
    url.searchParams.delete('party')
    window.history.replaceState(null, '', url.pathname)
    sessionStorage.removeItem('neko_guest_mode')
  }
  if (currentTab.value === 'party') {
    currentTab.value = 'home'
  }
}

function openPlayerForActiveParty() {
  const playback = (partyClient.room?.playback as any)
  if (playback?.mediaContext?.stream) {
    const mc = playback.mediaContext
    if (mc.animeDetail) selectedAnime.value = mc.animeDetail
    if (Array.isArray(mc.episodes)) animeEpisodes.value = mc.episodes
    if (mc.server) {
      currentServer.value = mc.server
      episodeServers.value = [mc.server]
    }
    if (mc.episode) selectedEpisode.value = mc.episode
    currentStream.value = mc.stream
    currentPlayingAnimeTitle.value = selectedAnime.value?.title || mc.animeDetail?.title || ''
    currentPlayingEpisodeTitle.value = selectedEpisode.value?.title || mc.episode?.title || 'Tập phim'
    showCreatePartyModal.value = false
  }
}

function handleOpenParty() {
  if (isDesktop.value) {
    if (currentTab.value === 'party') {
      showPartySideSheet.value = !showPartySideSheet.value
    } else {
      currentTab.value = 'party'
    }
  } else {
    showWebPartyNotice.value = true
  }
}
const animeDetail = ref<AnimeDetail | null>(null)
const animeEpisodes = ref<Episode[]>([])
const selectedEpisode = ref<Episode | null>(null)
const episodeServers = ref<VideoServer[]>([])
const currentServer = ref<VideoServer | null>(null)
const isLoadingServers = ref(false)
const isLoadingDetail = ref(false)

// Video Player State
const currentStream = ref<StreamInfo | null>(null)
const currentPlayingAnimeTitle = ref('')
const currentPlayingEpisodeTitle = ref('')

// Filtered anime lists by genre
const filteredTrending = computed(() => {
  if (selectedGenre.value === 'Tất cả') return trendingAnimes.value
  const g = selectedGenre.value.toLowerCase()
  return trendingAnimes.value.filter(
    (a) => a.tags && a.tags.some((t) => t.toLowerCase().includes(g))
  )
})

const filteredLatest = computed(() => {
  if (selectedGenre.value === 'Tất cả') return latestAnimes.value
  const g = selectedGenre.value.toLowerCase()
  return latestAnimes.value.filter(
    (a) => a.tags && a.tags.some((t) => t.toLowerCase().includes(g))
  )
})

const filteredUpcoming = computed(() => {
  if (selectedGenre.value === 'Tất cả') return upcomingAnimes.value
  const g = selectedGenre.value.toLowerCase()
  return upcomingAnimes.value.filter(
    (a) => a.tags && a.tags.some((t) => t.toLowerCase().includes(g))
  )
})

async function loadInitialData() {
  try {
    const provs = await fetchProviders()
    providers.value = provs
  } catch (e) {
    console.warn('Could not fetch providers', e)
  }
  refreshAuthStatus()
  await loadHomeData()
}

async function loadHomeData() {
  isLoadingHome.value = true
  try {
    const home = await fetchHome(currentProvider.value)
    trendingAnimes.value = home.trending || []
    latestAnimes.value = home.latest || []
    upcomingAnimes.value = home.upcoming || []
    continueWatching.value = home.continueWatching || []
    if (
      partyState.isConnected &&
      (partyState.selfMember?.isHost || !partyState.room || partyState.selfMember == null)
    ) {
      partyClient.sendHomeSync({
        billboard: home.billboard || trendingAnimes.value[0] || null,
        trending: trendingAnimes.value,
        latest: latestAnimes.value,
        upcoming: upcomingAnimes.value,
      })
    }
  } catch (e) {
    console.error('Lỗi tải dữ liệu trang chủ:', e)
  } finally {
    isLoadingHome.value = false
  }
}

// Tab Pagination State
const trendingPage = ref(1)
const latestPage = ref(1)
const isLoadingTabCards = ref(false)

function getVisiblePages(currentPage: number): number[] {
  const pages: number[] = []
  const isMobile = typeof window !== 'undefined' && window.innerWidth < 640
  const count = isMobile ? 3 : 5
  const half = Math.floor(count / 2)
  const start = Math.max(1, currentPage - half)
  const end = start + count - 1
  for (let i = start; i <= end; i++) {
    pages.push(i)
  }
  return pages
}

async function changeTabPage(section: 'trending' | 'latest', newPage: number) {
  if (newPage < 1 || isLoadingTabCards.value) return
  isLoadingTabCards.value = true
  try {
    if (section === 'trending') {
      trendingPage.value = newPage
      const res = await fetchCards('trending', newPage, currentProvider.value)
      if (res.results && res.results.length > 0) {
        trendingAnimes.value = res.results
      }
    } else {
      latestPage.value = newPage
      const res = await fetchCards('latest', newPage, currentProvider.value)
      if (res.results && res.results.length > 0) {
        latestAnimes.value = res.results
      }
    }
    window.scrollTo({ top: 0, behavior: 'smooth' })
  } catch (err) {
    console.error('Lỗi chuyển trang:', err)
  } finally {
    isLoadingTabCards.value = false
  }
}

async function loadGenreData(genre: string, page = 1) {
  if (!genre || genre === 'Tất cả') {
    genreAnimes.value = []
    return
  }
  isLoadingGenre.value = true
  genrePage.value = page
  try {
    const res = await fetchGenreAnime(genre, page, currentProvider.value)
    genreAnimes.value = res.results || []
  } catch (err) {
    console.error('Lỗi tải danh sách thể loại:', err)
    genreAnimes.value = []
  } finally {
    isLoadingGenre.value = false
  }
}

function handleSelectGenre(genre: string) {
  selectedGenre.value = genre
  currentTab.value = 'home'
  isSearching.value = false
  if (genre !== 'Tất cả') {
    loadGenreData(genre, 1)
  }
}

function clearGenreFilter() {
  selectedGenre.value = 'Tất cả'
}

async function changeGenrePage(newPage: number) {
  if (newPage < 1 || isLoadingGenre.value) return
  await loadGenreData(selectedGenre.value, newPage)
  window.scrollTo({ top: 0, behavior: 'smooth' })
}

function handleTabSwitch(tab: string) {
  currentTab.value = tab
  isSearching.value = false
  if (tab === 'home') {
    selectedGenre.value = 'Tất cả'
  }
  if (tab === 'schedule' && schedules.value.length === 0) {
    loadScheduleData()
  }
}

async function loadScheduleData() {
  isLoadingSchedule.value = true
  try {
    const res = await fetchSchedule(currentProvider.value)
    schedules.value = res
  } catch (e) {
    console.error('Lỗi tải lịch chiếu:', e)
  } finally {
    isLoadingSchedule.value = false
  }
}

function handleProviderSwitch(id: string) {
  currentProvider.value = id
  trendingPage.value = 1
  latestPage.value = 1
  genrePage.value = 1
  searchResults.value = []
  isSearching.value = false
  schedules.value = []
  loadHomeData()
  if (selectedGenre.value !== 'Tất cả') {
    loadGenreData(selectedGenre.value, 1)
  }
  if (currentTab.value === 'schedule') {
    loadScheduleData()
  }
}

async function handleSearch(query: string) {
  if (!query.trim()) {
    isSearching.value = false
    searchResults.value = []
    isLoadingSearch.value = false
    return
  }
  isSearching.value = true
  isLoadingSearch.value = true
  searchResults.value = []
  try {
    const res = await searchAnime(query, currentProvider.value)
    searchResults.value = res
  } catch (e) {
    console.error('Lỗi tìm kiếm anime:', e)
  } finally {
    isLoadingSearch.value = false
  }
}

async function openAnimeDetail(anime: any) {
  selectedAnime.value = anime as AnimeSearchResult
  selectedEpisode.value = null
  animeEpisodes.value = []
  episodeServers.value = []
  currentServer.value = null
  isLoadingDetail.value = true
  animeDetail.value = {
    id: anime.id,
    source: anime.source || currentProvider.value,
    title: anime.title,
    titleAlt: anime.titleAlt || anime.originalTitle,
    thumbnail: anime.thumbnail,
    cover: anime.cover || anime.thumbnail,
    banner: anime.banner || anime.cover || anime.thumbnail,
    description: anime.description || anime.synopsis || 'Đang tải thông tin chi tiết...',
    genres: anime.genres || (anime.tags ? anime.tags : []),
    status: anime.status || 'Đang cập nhật',
    year: anime.year,
    rating: anime.rating || anime.imdbScore,
    episodeCount: anime.totalEpisodes,
  }
  try {
    const res = await fetchAnimeDetail(anime.id, anime.source || currentProvider.value)
    if (res.detail) {
      animeDetail.value = res.detail
    }
    animeEpisodes.value = res.episodes || []
    if (res.episodes && res.episodes.length > 0) {
      await selectEpisode(res.episodes[0])
    }
  } catch (e) {
    console.error('Lỗi tải thông tin chi tiết:', e)
  } finally {
    isLoadingDetail.value = false
  }
}

async function selectEpisode(ep: Episode) {
  selectedEpisode.value = ep
  isLoadingServers.value = true
  try {
    const servers = await fetchEpisodeServers(ep.href || ep.id, currentProvider.value)
    episodeServers.value = servers
    if (servers.length > 0) {
      currentServer.value = servers[0]
    }
  } catch (e) {
    console.error('Lỗi tải server phát:', e)
  } finally {
    isLoadingServers.value = false
  }
}

async function playServer(server: VideoServer) {
  if (!selectedAnime.value || !selectedEpisode.value) return
  currentServer.value = server
  const episodeTitle =
    selectedEpisode.value.title || `Tập ${selectedEpisode.value.number}`
  try {
    const stream = await fetchStream(server, currentProvider.value, {
      animeTitle: selectedAnime.value.title,
      episodeTitle,
    })
    if (stream) {
      currentStream.value = stream
      currentPlayingAnimeTitle.value = selectedAnime.value.title
      currentPlayingEpisodeTitle.value = episodeTitle

      saveWatchProgress({
        provider: currentProvider.value,
        animeId: selectedAnime.value.id,
        animeTitle: selectedAnime.value.title,
        episodeId: selectedEpisode.value.id,
        episodeTitle,
      })

      // If in Watch Party and host, navigate all room members to this video
      if (
        partyState.isConnected &&
        (partyState.selfMember?.isHost || !partyState.room || partyState.selfMember == null)
      ) {
        partyClient.sendNavigate(
          {
            id: selectedAnime.value.id,
            title: selectedAnime.value.title,
            source: selectedAnime.value.source || currentProvider.value,
          },
          {
            id: selectedEpisode.value.id,
            title: episodeTitle,
          },
          server.name,
          {
            animeDetail: selectedAnime.value,
            episodes: animeEpisodes.value,
            server,
            stream,
          }
        )
      }
    }
  } catch (e) {
    console.error('Lỗi lấy luồng stream:', e)
  }
}

/** Player closed: hand Discord presence back to a browsing state. */
function handlePlayerClose() {
  currentStream.value = null
  updatePresence({
    mode: 'browsing',
    details: 'Đang duyệt NekoStream',
    provider: currentProvider.value,
  })
}

/** Episode picked from inside the player: load servers, keep the same server when possible, play. */
async function handlePlayerSelectEpisode(ep: Episode) {
  await selectEpisode(ep)
  const preferred = currentServer.value
    ? episodeServers.value.find((s) => s.name === currentServer.value?.name)
    : undefined
  const target = preferred || episodeServers.value[0]
  if (target) {
    await playServer(target)
  }
}

async function quickPlay(anime: any) {
  await openAnimeDetail(anime)
  if (episodeServers.value.length > 0) {
    await playServer(episodeServers.value[0])
  } else if (animeEpisodes.value.length > 0) {
    await selectEpisode(animeEpisodes.value[0])
    if (episodeServers.value.length > 0) {
      await playServer(episodeServers.value[0])
    }
  }
}

async function handleResumeWatch(item: {
  id: string
  title: string
  episodeNumber?: number
  episodeTitle?: string
  resumeUrl?: string
}) {
  await openAnimeDetail({ id: item.id, title: item.title, source: 'animevietsub' })
  if (animeEpisodes.value.length === 0) return

  let ep = animeEpisodes.value[0]
  if (item.episodeNumber != null) {
    const found = animeEpisodes.value.find((e) => e.number === item.episodeNumber)
    if (found) ep = found
  } else if (item.resumeUrl) {
    const found = animeEpisodes.value.find(
      (e) => e.href === item.resumeUrl || (e.href && item.resumeUrl?.includes(e.href))
    )
    if (found) ep = found
  } else if (item.episodeTitle) {
    const numMatch = item.episodeTitle.match(/(\d+)/)
    if (numMatch) {
      const num = parseInt(numMatch[1], 10)
      const found = animeEpisodes.value.find((e) => e.number === num)
      if (found) ep = found
    }
  }

  await selectEpisode(ep)
  if (episodeServers.value.length > 0) {
    await playServer(episodeServers.value[0])
  }
}

function checkPartyUrlParam() {
  if (typeof window === 'undefined') return
  const params = new URLSearchParams(window.location.search)
  const partyId = params.get('party')
  if (!partyId) return

  if (!isDesktop.value) {
    webPartyCode.value = partyId
    showWebPartyNotice.value = true
    return
  }

  currentTab.value = 'party'
}

function setupPartyListeners() {
  partyClient.on('membersUpdate', (members) => {
    partyMembers.value = [...members]
  })

  partyClient.on('settingsUpdate', (settings) => {
    partySettings.value = { ...settings }
  })

  partyClient.on('chat', (msg) => {
    partyChatMessages.value.push(msg)
    if (!showPartySideSheet.value) {
      unreadChatCount.value++
    }
  })

  partyClient.on('dissolved', (reason) => {
    alert(reason || 'Phòng xem chung đã giải tán.')
    showPartySideSheet.value = false
    voiceEngine.destroy()
    voiceConnected.value = false
  })

  partyClient.on('kicked', (reason) => {
    alert(reason || 'Bạn đã bị mời ra khỏi phòng xem chung.')
    showPartySideSheet.value = false
    voiceEngine.destroy()
    voiceConnected.value = false
  })

  partyClient.on('connected', () => {
    // If host has already loaded home data, sync it immediately to room guests
    if (
      (partyState.selfMember?.isHost || !partyState.room) &&
      trendingAnimes.value.length > 0
    ) {
      partyClient.sendHomeSync({
        billboard: trendingAnimes.value[0] || null,
        trending: trendingAnimes.value,
        latest: latestAnimes.value,
        upcoming: upcomingAnimes.value,
      })
    }
  })

  // Mirror host home feed in real-time
  partyClient.on('homeFeed', (feed: any) => {
    if (feed) {
      if (Array.isArray(feed.trending) && feed.trending.length > 0) {
        trendingAnimes.value = feed.trending
      }
      if (Array.isArray(feed.latest)) {
        latestAnimes.value = feed.latest
      }
      if (Array.isArray(feed.upcoming)) {
        upcomingAnimes.value = feed.upcoming
      }
      isLoadingHome.value = false
    }
  })

  // Automatic redirect all room members when Host selects a movie
  partyClient.on('navigate', async (nav: PartyNavigateData) => {
    try {
      showCreatePartyModal.value = false
      if (nav.anime.source && nav.anime.source !== currentProvider.value) {
        currentProvider.value = nav.anime.source
      }

      // ZERO-FETCH MIRROR PATH:
      // If host provided pre-resolved media payload (stream, server, episodes, animeDetail)
      // Mirror it directly without triggering heavy provider scraping or Playwright calls!
      if (nav.payload?.stream) {
        if (nav.payload.animeDetail) {
          selectedAnime.value = nav.payload.animeDetail
        } else {
          selectedAnime.value = nav.anime as any
        }
        if (Array.isArray(nav.payload.episodes) && nav.payload.episodes.length > 0) {
          animeEpisodes.value = nav.payload.episodes
        }
        if (nav.payload.server) {
          currentServer.value = nav.payload.server
          episodeServers.value = [nav.payload.server]
        }
        const ep =
          animeEpisodes.value.find((e: any) => e.id === nav.episode?.id) ||
          nav.episode
        selectedEpisode.value =
          (ep as any) || { id: nav.episode?.id || '', title: nav.episode?.title || 'Tập phim' }
        currentStream.value = nav.payload.stream
        currentPlayingAnimeTitle.value = selectedAnime.value?.title || nav.anime.title
        currentPlayingEpisodeTitle.value = selectedEpisode.value?.title || nav.episode?.title || 'Tập phim'
        showCreatePartyModal.value = false
        return
      }

      await openAnimeDetail(nav.anime)
      if (nav.episode) {
        const ep =
          animeEpisodes.value.find((e: any) => e.id === nav.episode?.id) ||
          nav.episode
        await selectEpisode(ep as any)
        if (nav.serverName && episodeServers.value.length > 0) {
          const targetSrv =
            episodeServers.value.find((s: any) => s.name === nav.serverName) ||
            episodeServers.value[0]
          await playServer(targetSrv)
        } else if (episodeServers.value.length > 0) {
          await playServer(episodeServers.value[0])
        }
      }
    } catch (err) {
      console.error('Lỗi tự động điều hướng xem chung cùng chủ phòng:', err)
    }
  })
}

onMounted(() => {
  try {
    setupPartyListeners()
  } catch (err) {
    console.error('Lỗi khởi tạo Watch Party listeners:', err)
  }
  loadInitialData()
  checkPartyUrlParam()
})
</script>

<template>
  <!-- Standard Web Browser Landing Portal (Notice to use Desktop App) -->
  <DesktopOnlyPortal
    v-if="!isDesktop"
    :party-code="webPartyCode"
  />

  <!-- Full NekoStream Desktop Application (Electron) -->
  <div
    v-else
    class="min-h-screen bg-md-surface text-md-on-surface font-sans relative selection:bg-md-primary selection:text-md-on-primary"
  >
    <!-- Ambient Aurora Background Layer -->
    <AmbientBackground />

    <!-- Material 3 Navigation Rail (Fixed Left on desktop, bottom bar on mobile) -->
    <NavigationRail
      :current-tab="currentTab"
      :current-provider="currentProvider"
      :providers="providers"
      :is-desktop="isDesktop"
      :is-party-active="isPartyActive"
      :party-member-count="partyMemberCount"
      @select-tab="handleTabSwitch"
      @select-provider="handleProviderSwitch"
    />

    <!-- Main Viewport (Offset by 80px left on desktop) -->
    <div class="md:pl-20 min-h-screen flex flex-col transition-all duration-300 pb-16 md:pb-0">
      <!-- Top App Bar with Search & Genre Filter Chips -->
      <TopAppBar
        :current-provider="currentProvider"
        :providers="providers"
        :is-desktop="isDesktop"
        :selected-genre="selectedGenre"
        :auth-status="displayAuthStatus"
        :is-party-active="isPartyActive"
        :party-member-count="partyMemberCount"
        @open-party="handleOpenParty"
        @search="handleSearch"
        @select-provider="handleProviderSwitch"
        @select-genre="handleSelectGenre"
        @open-login="showLoginModal = true"
        @logout="handleLogout"
        @select-tab="handleTabSwitch"
      />

      <!-- Deprecated Provider Warning (Anime47 / AnimeHay) -->
      <ProviderWarning :provider="currentProvider" @switch="handleProviderSwitch" />

      <!-- Main Content Area -->
      <!-- Views are toggled through one MD3 asymmetric <Transition> (out-in keeps
           layouts from overlapping, so switching tabs never double-thrashes). -->
      <main class="flex-1 pb-[calc(5rem+env(safe-area-inset-bottom,0px))] md:pb-20">
        <Transition name="view" mode="out-in">
        <!-- Search Mode with Material 3 Skeleton Loading -->
        <section v-if="isSearching" class="max-w-7xl mx-auto px-4 sm:px-8 pt-8 view-enter">
          <div class="flex items-center justify-between mb-6">
            <h2 class="text-2xl font-bold text-md-on-surface font-sans flex items-center gap-3">
              <span v-if="isLoadingSearch">Đang tìm kiếm anime...</span>
              <span v-else>Kết quả tìm kiếm ({{ searchResults.length }})</span>
            </h2>
            <span
              v-if="isLoadingSearch"
              class="px-3 py-1 rounded-full text-xs font-mono font-bold bg-md-primary/20 text-md-primary animate-pulse border border-md-primary/30"
            >
              Đang tải dữ liệu...
            </span>
          </div>

          <!-- Skeleton Loading Grid when searching -->
          <div
            v-if="isLoadingSearch"
            class="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 xl:grid-cols-6 gap-3 sm:gap-4 md:gap-6"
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

          <!-- Real Results Grid -->
          <div
            v-else-if="searchResults.length > 0"
            class="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 xl:grid-cols-6 gap-3 sm:gap-4 md:gap-6 stagger-reveal"
          >
            <AnimeCard
              v-for="(item, i) in searchResults"
              :key="item.id"
              :anime="item"
              :style="{ '--stagger-i': i }"
              @click="openAnimeDetail(item)"
              @play="quickPlay(item)"
            />
          </div>

          <!-- No results found -->
          <p v-else class="text-md-on-surface-variant italic py-12 text-center font-sans">
            Không tìm thấy anime phù hợp với từ khóa của bạn.
          </p>
        </section>

        <!-- Watch Party Studio Tab Mode (Desktop Only) -->
        <WatchPartyStudio
          v-else-if="currentTab === 'party'"
          class="view-enter"
          :current-playing-title="currentPlayingAnimeTitle"
          @open-player="openPlayerForActiveParty"
          @party-joined="handlePartyJoined"
        />

        <!-- Favorites Tab Mode (Tủ phim AVS) -->
        <FavoritesView
          v-else-if="currentTab === 'favorites'"
          class="view-enter"
          :auth-status="authStatus"
          @select-anime="(a) => openAnimeDetail({ id: a.id, title: a.title, source: currentProvider })"
          @open-login="showLoginModal = true"
        />

        <!-- History Tab Mode (Lịch sử xem AVS + Local) -->
        <HistoryView
          v-else-if="currentTab === 'history'"
          class="view-enter"
          :auth-status="authStatus"
          @select-anime="(a) => openAnimeDetail({ id: a.id, title: a.title, source: currentProvider })"
          @resume-watch="handleResumeWatch"
          @open-login="showLoginModal = true"
        />

        <!-- Trending Tab Mode -->
        <section v-else-if="currentTab === 'trending'" class="max-w-7xl mx-auto px-4 sm:px-8 pt-8 view-enter">
          <div class="flex items-center justify-between mb-6">
            <h2 class="text-2xl font-bold text-md-on-surface font-sans">
              Anime Đang thịnh hành (Trang {{ trendingPage }})
            </h2>
          </div>

          <!-- Loading Skeleton -->
          <div v-if="isLoadingTabCards" class="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 xl:grid-cols-6 gap-3 sm:gap-4 md:gap-6">
            <div v-for="i in 18" :key="i" class="w-full aspect-[2/3] rounded-2xl skeleton-shimmer" />
          </div>

          <!-- Card Grid -->
          <div v-else class="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 xl:grid-cols-6 gap-3 sm:gap-4 md:gap-6 stagger-reveal">
            <AnimeCard
              v-for="(item, i) in filteredTrending"
              :key="item.id"
              :anime="item"
              :style="{ '--stagger-i': i }"
              @click="openAnimeDetail(item)"
              @play="quickPlay(item)"
            />
          </div>

          <!-- Material 3 Pagination Controls -->
          <div class="flex items-center justify-center gap-2 sm:gap-3 pt-10 pb-6 select-none">
            <button
              :disabled="trendingPage === 1 || isLoadingTabCards"
              @click="changeTabPage('trending', trendingPage - 1)"
              class="inline-flex items-center gap-1.5 px-4 py-2.5 rounded-full text-xs sm:text-sm font-semibold bg-md-surface-container-high border border-md-outline-variant/40 text-md-on-surface hover:bg-md-surface-container-highest disabled:opacity-40 disabled:pointer-events-none transition-all duration-200 cursor-pointer"
            >
              <ChevronLeft class="w-4 h-4" />
              <span>Trang trước</span>
            </button>

            <div class="flex items-center gap-1 sm:gap-1.5">
              <button
                v-for="p in getVisiblePages(trendingPage)"
                :key="p"
                @click="changeTabPage('trending', p)"
                :class="[
                  'w-9 h-9 sm:w-10 sm:h-10 rounded-full text-xs sm:text-sm font-bold flex items-center justify-center transition-all duration-200 cursor-pointer',
                  trendingPage === p
                    ? 'bg-md-primary text-md-on-primary shadow-elevation-2 scale-105'
                    : 'bg-md-surface-container-high/70 hover:bg-md-surface-container-highest text-md-on-surface-variant hover:text-md-on-surface border border-md-outline-variant/30'
                ]"
              >
                {{ p }}
              </button>
            </div>

            <button
              :disabled="isLoadingTabCards"
              @click="changeTabPage('trending', trendingPage + 1)"
              class="inline-flex items-center gap-1.5 px-4 py-2.5 rounded-full text-xs sm:text-sm font-semibold bg-md-surface-container-high border border-md-outline-variant/40 text-md-on-surface hover:bg-md-surface-container-highest disabled:opacity-40 disabled:pointer-events-none transition-all duration-200 cursor-pointer"
            >
              <span>Trang sau</span>
              <ChevronRight class="w-4 h-4" />
            </button>
          </div>
        </section>

        <!-- Latest Tab Mode -->
        <section v-else-if="currentTab === 'latest'" class="max-w-7xl mx-auto px-4 sm:px-8 pt-8 view-enter">
          <div class="flex items-center justify-between mb-6">
            <h2 class="text-2xl font-bold text-md-on-surface font-sans">
              Anime Mới cập nhật (Trang {{ latestPage }})
            </h2>
          </div>

          <!-- Loading Skeleton -->
          <div v-if="isLoadingTabCards" class="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 xl:grid-cols-6 gap-3 sm:gap-4 md:gap-6">
            <div v-for="i in 18" :key="i" class="w-full aspect-[2/3] rounded-2xl skeleton-shimmer" />
          </div>

          <!-- Card Grid -->
          <div v-else class="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 xl:grid-cols-6 gap-3 sm:gap-4 md:gap-6 stagger-reveal">
            <AnimeCard
              v-for="(item, i) in filteredLatest"
              :key="item.id"
              :anime="item"
              :style="{ '--stagger-i': i }"
              @click="openAnimeDetail(item)"
              @play="quickPlay(item)"
            />
          </div>

          <!-- Material 3 Pagination Controls -->
          <div class="flex items-center justify-center gap-2 sm:gap-3 pt-10 pb-6 select-none">
            <button
              :disabled="latestPage === 1 || isLoadingTabCards"
              @click="changeTabPage('latest', latestPage - 1)"
              class="inline-flex items-center gap-1.5 px-4 py-2.5 rounded-full text-xs sm:text-sm font-semibold bg-md-surface-container-high border border-md-outline-variant/40 text-md-on-surface hover:bg-md-surface-container-highest disabled:opacity-40 disabled:pointer-events-none transition-all duration-200 cursor-pointer"
            >
              <ChevronLeft class="w-4 h-4" />
              <span>Trang trước</span>
            </button>

            <div class="flex items-center gap-1 sm:gap-1.5">
              <button
                v-for="p in getVisiblePages(latestPage)"
                :key="p"
                @click="changeTabPage('latest', p)"
                :class="[
                  'w-9 h-9 sm:w-10 sm:h-10 rounded-full text-xs sm:text-sm font-bold flex items-center justify-center transition-all duration-200 cursor-pointer',
                  latestPage === p
                    ? 'bg-md-primary text-md-on-primary shadow-elevation-2 scale-105'
                    : 'bg-md-surface-container-high/70 hover:bg-md-surface-container-highest text-md-on-surface-variant hover:text-md-on-surface border border-md-outline-variant/30'
                ]"
              >
                {{ p }}
              </button>
            </div>

            <button
              :disabled="isLoadingTabCards"
              @click="changeTabPage('latest', latestPage + 1)"
              class="inline-flex items-center gap-1.5 px-4 py-2.5 rounded-full text-xs sm:text-sm font-semibold bg-md-surface-container-high border border-md-outline-variant/40 text-md-on-surface hover:bg-md-surface-container-highest disabled:opacity-40 disabled:pointer-events-none transition-all duration-200 cursor-pointer"
            >
              <span>Trang sau</span>
              <ChevronRight class="w-4 h-4" />
            </button>
          </div>
        </section>

        <!-- Schedule Tab Mode (Lịch chiếu phim Anime) -->
        <ScheduleView
          v-else-if="currentTab === 'schedule'"
          class="view-enter"
          :schedules="schedules"
          :is-loading="isLoadingSchedule"
          :current-provider="currentProvider"
          @click="openAnimeDetail"
          @play="quickPlay"
        />

        <!-- Genre Showcase Mode (Active when a genre tag is selected) -->
        <section v-else-if="selectedGenre !== 'Tất cả'" class="max-w-7xl mx-auto px-4 sm:px-8 pt-8 view-enter">
          <div class="flex flex-col sm:flex-row sm:items-center justify-between gap-4 mb-6">
            <div class="space-y-1">
              <div class="flex items-center gap-2.5">
                <div class="w-9 h-9 rounded-full bg-md-primary/15 border border-md-primary/20 flex items-center justify-center text-md-primary shadow-elevation-1">
                  <component :is="activeGenreIcon" class="w-4 h-4" />
                </div>
                <h2 class="text-2xl sm:text-3xl font-bold text-md-on-surface font-sans flex items-center gap-2">
                  Thể loại: <span class="text-md-primary font-bold">{{ selectedGenre }}</span>
                </h2>
              </div>
              <p class="text-xs sm:text-sm text-md-on-surface-variant font-sans">
                Danh sách anime thuộc thể loại {{ selectedGenre }} • Trang {{ genrePage }}
              </p>
            </div>

            <!-- Clear filter action -->
            <button
              @click="clearGenreFilter"
              class="self-start sm:self-auto inline-flex items-center gap-1.5 px-3.5 py-1.5 rounded-full text-xs font-semibold bg-md-surface-container-high border border-md-outline-variant/40 text-md-on-surface hover:bg-md-secondary-container hover:text-md-on-secondary-container hover:border-transparent transition-all duration-200 cursor-pointer shadow-elevation-1 active:scale-95"
            >
              <X class="w-3.5 h-3.5" />
              <span>Bỏ lọc</span>
            </button>
          </div>

          <!-- Skeleton Loading -->
          <div
            v-if="isLoadingGenre"
            class="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 xl:grid-cols-6 gap-3 sm:gap-4 md:gap-6"
          >
            <div
              v-for="i in 18"
              :key="i"
              class="w-full aspect-[2/3] rounded-2xl skeleton-shimmer"
            />
          </div>

          <!-- Cards Grid -->
          <div
            v-else-if="genreAnimes.length > 0"
            class="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 xl:grid-cols-6 gap-3 sm:gap-4 md:gap-6 stagger-reveal"
          >
            <AnimeCard
              v-for="(item, i) in genreAnimes"
              :key="item.id"
              :anime="item"
              :style="{ '--stagger-i': i }"
              @click="openAnimeDetail(item)"
              @play="quickPlay(item)"
            />
          </div>

          <!-- Empty state -->
          <div v-else class="text-center py-16 space-y-3">
            <p class="text-md-on-surface-variant italic font-sans text-base">
              Không tìm thấy anime nào thuộc thể loại "{{ selectedGenre }}".
            </p>
            <button
              @click="clearGenreFilter"
              class="px-4 py-2 rounded-full text-xs font-semibold bg-md-primary text-md-on-primary shadow-elevation-1 hover:shadow-elevation-2 cursor-pointer transition-all duration-200"
            >
              Quay lại tất cả
            </button>
          </div>

          <!-- Pagination Controls -->
          <div
            v-if="!isLoadingGenre && genreAnimes.length > 0"
            class="flex items-center justify-center gap-2 sm:gap-3 pt-10 pb-6 select-none"
          >
            <button
              :disabled="genrePage === 1 || isLoadingGenre"
              @click="changeGenrePage(genrePage - 1)"
              class="inline-flex items-center gap-1.5 px-4 py-2.5 rounded-full text-xs sm:text-sm font-semibold bg-md-surface-container-high border border-md-outline-variant/40 text-md-on-surface hover:bg-md-surface-container-highest disabled:opacity-40 disabled:pointer-events-none transition-all duration-200 cursor-pointer"
            >
              <ChevronLeft class="w-4 h-4" />
              <span>Trang trước</span>
            </button>

            <div class="flex items-center gap-1 sm:gap-1.5">
              <button
                v-for="p in getVisiblePages(genrePage)"
                :key="p"
                @click="changeGenrePage(p)"
                :class="[
                  'w-9 h-9 sm:w-10 sm:h-10 rounded-full text-xs sm:text-sm font-bold flex items-center justify-center transition-all duration-200 cursor-pointer',
                  genrePage === p
                    ? 'bg-md-primary text-md-on-primary shadow-elevation-2 scale-105'
                    : 'bg-md-surface-container-high/70 hover:bg-md-surface-container-highest text-md-on-surface-variant hover:text-md-on-surface border border-md-outline-variant/30'
                ]"
              >
                {{ p }}
              </button>
            </div>

            <button
              :disabled="isLoadingGenre"
              @click="changeGenrePage(genrePage + 1)"
              class="inline-flex items-center gap-1.5 px-4 py-2.5 rounded-full text-xs sm:text-sm font-semibold bg-md-surface-container-high border border-md-outline-variant/40 text-md-on-surface hover:bg-md-surface-container-highest disabled:opacity-40 disabled:pointer-events-none transition-all duration-200 cursor-pointer"
            >
              <span>Trang sau</span>
              <ChevronRight class="w-4 h-4" />
            </button>
          </div>
        </section>

        <!-- Standard Cinema Home View -->
        <div v-else>
          <!-- Skeleton Loading for Home Feed -->
          <div v-if="isLoadingHome" class="space-y-10 pt-4">
            <!-- Hero billboard skeleton -->
            <div class="max-w-7xl mx-auto px-4 sm:px-8">
              <div class="w-full aspect-[21/9] min-h-[280px] sm:min-h-[440px] rounded-3xl bg-md-surface-container-high/60 animate-pulse border border-md-outline-variant/20 flex flex-col justify-end p-6 sm:p-12 gap-4">
                <div class="h-8 w-2/5 rounded-xl bg-md-outline-variant/40" />
                <div class="h-4 w-3/5 rounded bg-md-outline-variant/30" />
                <div class="flex gap-3 pt-2">
                  <div class="h-11 w-32 rounded-full bg-md-outline-variant/40" />
                  <div class="h-11 w-32 rounded-full bg-md-outline-variant/30" />
                </div>
              </div>
            </div>

            <!-- Rails skeletons -->
            <div class="max-w-7xl mx-auto px-4 sm:px-8 space-y-4">
              <div class="h-6 w-48 rounded bg-md-outline-variant/40" />
              <div class="flex gap-4 overflow-hidden">
                <div v-for="i in 6" :key="i" class="w-48 aspect-[2/3] shrink-0 rounded-2xl bg-md-surface-container-high/60 animate-pulse border border-md-outline-variant/20" />
              </div>
            </div>
          </div>

          <!-- Real Home Content -->
          <div v-else>
            <!-- Netflix / Stremio Spotlight Billboard Carousel -->
            <HeroBillboard
              :items="trendingAnimes"
              @play="quickPlay"
              @detail="openAnimeDetail"
            />

            <!-- Continue Watching Rail (Next Up) -->
            <ContinueWatchingRail
              :items="continueWatching"
              @play="(item) => openAnimeDetail({ id: item.animeId, title: item.animeTitle, source: item.provider })"
            />

            <!-- Trending Rail -->
            <AnimeRail
              title="Đang thịnh hành"
              subtitle="Các bộ anime được quan tâm và theo dõi nhiều nhất"
              :items="filteredTrending"
              @click="openAnimeDetail"
              @play="quickPlay"
            />

            <!-- Top 10 trong tuần (with Netflix giant rank numbers) -->
            <AnimeRail
              title="Top 10 trong tuần"
              subtitle="Bảng xếp hạng lượt xem tuần này"
              :items="trendingAnimes.slice(0, 10)"
              :show-rank="true"
              @click="openAnimeDetail"
              @play="quickPlay"
            />

            <!-- Latest Updates Rail -->
            <AnimeRail
              title="Mới cập nhật"
              subtitle="Các tập phim mới nhất vừa phát sóng"
              :items="filteredLatest"
              @click="openAnimeDetail"
              @play="quickPlay"
            />

            <!-- Upcoming Rail (Phim Sắp khởi chiếu) -->
            <AnimeRail
              v-if="filteredUpcoming.length > 0"
              title="Phim sắp khởi chiếu"
              subtitle="Các siêu phẩm anime được mong chờ nhất chuẩn bị lên sóng"
              :items="filteredUpcoming"
              @click="openAnimeDetail"
              @play="quickPlay"
            />
          </div>
        </div>
        </Transition>
      </main>

      <!-- Material 3 Cinema Footer -->
      <Footer @select-tab="handleTabSwitch" />
    </div>

    <!-- Detail Modal (Stremio / Netflix style) -->
    <DetailModal
      :detail="selectedAnime ? animeDetail : null"
      :episodes="animeEpisodes"
      :selected-episode="selectedEpisode"
      :servers="episodeServers"
      :is-loading-servers="isLoadingServers"
      :is-loading="isLoadingDetail"
      @close="selectedAnime = null"
      @select-episode="selectEpisode"
      @play-server="playServer"
    />

    <!-- Cinema Video Player Modal -->
    <VideoPlayerModal
      :stream="currentStream"
      :title="currentPlayingAnimeTitle"
      :episode-title="currentPlayingEpisodeTitle"
      :episodes="animeEpisodes"
      :current-episode="selectedEpisode"
      :servers="episodeServers"
      :current-server="currentServer"
      @close="handlePlayerClose"
      @switch-server="playServer"
      @select-episode="handlePlayerSelectEpisode"
    />

    <!-- Global Watch Party Persistent Components (Desktop Only) -->
    <template v-if="isDesktop">
      <!-- Floating Voice Control Pill (visible when active in lobby / home) -->
      <div
        v-if="isPartyActive && !currentStream"
        class="fixed bottom-6 left-6 z-40 transition-all duration-300"
      >
        <VoiceControlBar
          :members="partyMembers"
          :voice-connected="voiceConnected"
          :unread-count="unreadChatCount"
          @toggle-chat="showPartySideSheet = !showPartySideSheet; unreadChatCount = 0"
        />
      </div>

      <!-- Global Party Side Sheet (Chat & Members) -->
      <PartySideSheet
        :is-open="showPartySideSheet"
        :dock-offset="true"
        :members="partyMembers"
        :chat-messages="partyChatMessages"
        :settings="partySettings"
        :current-video-time="0"
        @close="showPartySideSheet = false"
        @seek-to="() => {}"
        @share="showCreatePartyModal = true"
        @leave="leavePartyRoom"
      />

      <!-- Create / Manage Party Dialog -->
      <CreatePartyDialog
        v-model="showCreatePartyModal"
        :anime-id="selectedAnime?.id"
        :episode-id="selectedEpisode?.id"
        @joined="handlePartyJoined"
      />
    </template>

    <!-- Web Party Notice Modal (When party URL opened in Web Browser) -->
    <WebPartyNoticeModal
      v-model="showWebPartyNotice"
      :party-code="webPartyCode"
      @dismiss="showWebPartyNotice = false"
    />

    <!-- Login Modal (AnimeVietsub Auth) -->
    <LoginModal
      :is-open="showLoginModal"
      @close="showLoginModal = false"
      @success="handleLoginSuccess"
    />
  </div>
</template>

<style scoped>
/*
 * W1.3 — App view ladder transition (MD3 asymmetric motion contract):
 *   enter = emphasized decelerate cubic-bezier(0.05, 0.7, 0.1, 1) @ 300ms
 *   leave = emphasized accelerate cubic-bezier(0.3, 0, 0.8, 0.15) @ 200ms
 * <Transition name="view" mode="out-in"> prevents overlapping layouts, and only
 * compositor properties (transform, opacity) are animated — no reflow/repaint.
 */
.view-enter-active {
  transition:
    transform var(--md-sys-motion-duration-medium2, 300ms) var(--md-sys-motion-easing-emphasized-decelerate, cubic-bezier(0.05, 0.7, 0.1, 1)),
    opacity var(--md-sys-motion-duration-medium2, 300ms) var(--md-sys-motion-easing-emphasized-decelerate, cubic-bezier(0.05, 0.7, 0.1, 1));
}

.view-enter-from {
  opacity: 0;
  transform: translateY(10px);
}

.view-leave-active {
  /* The global `.view-enter` animation (style.css) carries a `both` fill that
     would otherwise pin opacity/transform to its final keyframe and swallow the
     leave transition; suspend it for the duration of the leave. */
  animation: none !important;
  transition:
    transform var(--md-sys-motion-duration-short4, 200ms) var(--md-sys-motion-easing-emphasized-accelerate, cubic-bezier(0.3, 0, 0.8, 0.15)),
    opacity var(--md-sys-motion-duration-short4, 200ms) var(--md-sys-motion-easing-emphasized-accelerate, cubic-bezier(0.3, 0, 0.8, 0.15));
}

.view-leave-to {
  opacity: 0;
  transform: translateY(-6px);
}

/* R3 — prefers-reduced-motion: spatial motion collapses to an opacity-only fade
   (mirrors the global reduced-motion contract in web/src/style.css). */
@media (prefers-reduced-motion: reduce) {
  .view-enter-active,
  .view-leave-active {
    transition-property: opacity !important;
    transition-duration: 150ms !important;
    transform: none !important;
  }

  .view-enter-from,
  .view-leave-to {
    transform: none !important;
  }
}
</style>
