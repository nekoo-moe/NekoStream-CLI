<script setup lang="ts">
import { ref, onMounted, computed } from 'vue'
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
import {
  fetchProviders,
  fetchHome,
  searchAnime,
  fetchAnimeDetail,
  fetchEpisodeServers,
  fetchStream,
  saveWatchProgress,
} from './lib/api'
import type {
  AnimeDetail,
  AnimeSearchResult,
  Episode,
  HistoryItem,
  ProviderItem,
  StreamInfo,
  VideoServer,
} from './types/anime'

// State
const providers = ref<ProviderItem[]>([])
const currentProvider = ref('animevietsub')
const currentTab = ref('home')
const selectedGenre = ref('Tất cả')

// Home Feed Data
const trendingAnimes = ref<AnimeSearchResult[]>([])
const latestAnimes = ref<AnimeSearchResult[]>([])
const continueWatching = ref<HistoryItem[]>([])
const searchResults = ref<AnimeSearchResult[]>([])
const isSearching = ref(false)
const isLoadingHome = ref(true)

// Detail Modal State
const selectedAnime = ref<AnimeSearchResult | null>(null)
const animeDetail = ref<AnimeDetail | null>(null)
const animeEpisodes = ref<Episode[]>([])
const selectedEpisode = ref<Episode | null>(null)
const episodeServers = ref<VideoServer[]>([])
const currentServer = ref<VideoServer | null>(null)
const isLoadingServers = ref(false)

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

async function loadInitialData() {
  try {
    const provs = await fetchProviders()
    providers.value = provs
  } catch (e) {
    console.warn('Could not fetch providers', e)
  }
  await loadHomeData()
}

async function loadHomeData() {
  isLoadingHome.value = true
  try {
    const home = await fetchHome(currentProvider.value)
    trendingAnimes.value = home.trending || []
    latestAnimes.value = home.latest || []
    continueWatching.value = home.continueWatching || []
  } catch (e) {
    console.error('Lỗi tải dữ liệu trang chủ:', e)
  } finally {
    isLoadingHome.value = false
  }
}

function handleProviderSwitch(id: string) {
  currentProvider.value = id
  searchResults.value = []
  isSearching.value = false
  loadHomeData()
}

async function handleSearch(query: string) {
  if (!query.trim()) {
    isSearching.value = false
    searchResults.value = []
    return
  }
  isSearching.value = true
  try {
    const res = await searchAnime(query, currentProvider.value)
    searchResults.value = res
  } catch (e) {
    console.error('Lỗi tìm kiếm anime:', e)
  }
}

async function openAnimeDetail(anime: AnimeSearchResult) {
  selectedAnime.value = anime
  selectedEpisode.value = null
  episodeServers.value = []
  currentServer.value = null
  try {
    const res = await fetchAnimeDetail(anime.id, currentProvider.value)
    animeDetail.value = res.detail
    animeEpisodes.value = res.episodes
    if (res.episodes.length > 0) {
      selectEpisode(res.episodes[0])
    }
  } catch (e) {
    console.error('Lỗi tải thông tin chi tiết:', e)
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
  try {
    const stream = await fetchStream(server, currentProvider.value)
    if (stream) {
      currentStream.value = stream
      currentPlayingAnimeTitle.value = selectedAnime.value.title
      currentPlayingEpisodeTitle.value = selectedEpisode.value.title || `Tập ${selectedEpisode.value.number}`

      saveWatchProgress({
        provider: currentProvider.value,
        animeId: selectedAnime.value.id,
        animeTitle: selectedAnime.value.title,
        episodeId: selectedEpisode.value.id,
        episodeTitle: currentPlayingEpisodeTitle.value,
      })
    }
  } catch (e) {
    console.error('Lỗi lấy luồng stream:', e)
  }
}

async function quickPlay(anime: AnimeSearchResult) {
  await openAnimeDetail(anime)
  if (episodeServers.value.length > 0) {
    await playServer(episodeServers.value[0])
  }
}

onMounted(() => {
  loadInitialData()
})
</script>

<template>
  <div class="min-h-screen bg-md-surface text-md-on-surface font-sans relative selection:bg-md-primary selection:text-md-on-primary">
    <!-- Ambient Aurora Background Layer -->
    <AmbientBackground />

    <!-- Material 3 Navigation Rail (Fixed Left on desktop, bottom bar on mobile) -->
    <NavigationRail
      :current-tab="currentTab"
      :current-provider="currentProvider"
      :providers="providers"
      @select-tab="currentTab = $event"
      @select-provider="handleProviderSwitch"
    />

    <!-- Main Viewport (Offset by 80px left on desktop) -->
    <div class="md:pl-20 min-h-screen flex flex-col transition-all duration-300 pb-16 md:pb-0">
      <!-- Top App Bar with Search & Genre Filter Chips -->
      <TopAppBar
        :current-provider="currentProvider"
        :providers="providers"
        :selected-genre="selectedGenre"
        @search="handleSearch"
        @select-provider="handleProviderSwitch"
        @select-genre="selectedGenre = $event"
      />

      <!-- Deprecated Provider Warning (Anime47 / AnimeHay) -->
      <ProviderWarning :provider="currentProvider" @switch="handleProviderSwitch" />

      <!-- Main Content Area -->
      <main class="flex-1 pb-20">
        <!-- Search Mode -->
        <section v-if="isSearching" class="max-w-7xl mx-auto px-4 sm:px-8 pt-8">
          <h2 class="text-2xl font-bold text-md-on-surface mb-6 font-sans">
            Kết quả tìm kiếm ({{ searchResults.length }})
          </h2>
          <div v-if="searchResults.length > 0" class="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 xl:grid-cols-6 gap-4 sm:gap-6">
            <AnimeCard
              v-for="item in searchResults"
              :key="item.id"
              :anime="item"
              @click="openAnimeDetail(item)"
              @play="quickPlay(item)"
            />
          </div>
          <p v-else class="text-md-on-surface-variant italic py-8">
            Không tìm thấy anime phù hợp với từ khóa của bạn.
          </p>
        </section>

        <!-- History Tab Mode -->
        <section v-else-if="currentTab === 'history'" class="max-w-7xl mx-auto px-4 sm:px-8 pt-8">
          <h2 class="text-2xl font-bold text-md-on-surface mb-6 font-sans">
            Lịch sử xem phim ({{ continueWatching.length }})
          </h2>
          <div v-if="continueWatching.length > 0" class="grid grid-cols-1 sm:grid-cols-2 md:grid-cols-3 lg:grid-cols-4 gap-4 sm:gap-6">
            <div
              v-for="item in continueWatching"
              :key="item.animeId + item.episodeId"
              @click="openAnimeDetail({ id: item.animeId, title: item.animeTitle, source: item.provider })"
              class="p-4 rounded-2xl bg-md-surface-container border border-md-outline-variant/30 hover:border-md-primary/60 cursor-pointer transition-all duration-200 hover:scale-[1.02] hover:shadow-elevation-2 space-y-2"
            >
              <h3 class="text-sm font-bold text-md-on-surface line-clamp-1 font-sans">
                {{ item.animeTitle }}
              </h3>
              <p class="text-xs font-mono text-md-on-surface-variant">
                {{ item.episodeTitle || 'Tập đã xem' }} • {{ item.provider }}
              </p>
            </div>
          </div>
          <p v-else class="text-md-on-surface-variant italic py-8">
            Bạn chưa xem tập phim nào gần đây.
          </p>
        </section>

        <!-- Trending Tab Mode -->
        <section v-else-if="currentTab === 'trending'" class="max-w-7xl mx-auto px-4 sm:px-8 pt-8">
          <h2 class="text-2xl font-bold text-md-on-surface mb-6 font-sans">
            Anime Đang thịnh hành ({{ filteredTrending.length }})
          </h2>
          <div class="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 xl:grid-cols-6 gap-4 sm:gap-6">
            <AnimeCard
              v-for="item in filteredTrending"
              :key="item.id"
              :anime="item"
              @click="openAnimeDetail(item)"
              @play="quickPlay(item)"
            />
          </div>
        </section>

        <!-- Latest Tab Mode -->
        <section v-else-if="currentTab === 'latest'" class="max-w-7xl mx-auto px-4 sm:px-8 pt-8">
          <h2 class="text-2xl font-bold text-md-on-surface mb-6 font-sans">
            Anime Mới cập nhật ({{ filteredLatest.length }})
          </h2>
          <div class="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 xl:grid-cols-6 gap-4 sm:gap-6">
            <AnimeCard
              v-for="item in filteredLatest"
              :key="item.id"
              :anime="item"
              @click="openAnimeDetail(item)"
              @play="quickPlay(item)"
            />
          </div>
        </section>

        <!-- Standard Cinema Home View -->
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
        </div>
      </main>
    </div>

    <!-- Detail Modal (Stremio / Netflix style) -->
    <DetailModal
      v-if="selectedAnime"
      :detail="animeDetail"
      :episodes="animeEpisodes"
      :selected-episode="selectedEpisode"
      :servers="episodeServers"
      :is-loading-servers="isLoadingServers"
      @close="selectedAnime = null"
      @select-episode="selectEpisode"
      @play-server="playServer"
    />

    <!-- Cinema Video Player Modal -->
    <VideoPlayerModal
      v-if="currentStream"
      :stream="currentStream"
      :title="currentPlayingAnimeTitle"
      :episode-title="currentPlayingEpisodeTitle"
      :servers="episodeServers"
      :current-server="currentServer"
      @close="currentStream = null"
      @switch-server="playServer"
    />
  </div>
</template>
