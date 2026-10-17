<script setup lang="ts">
import { ref, onMounted, computed } from 'vue'
import AmbientBackground from './components/AmbientBackground.vue'
import Navbar from './components/Navbar.vue'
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
const activeTab = ref('home')

const billboardAnime = ref<AnimeSearchResult | null>(null)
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
const isLoadingServers = ref(false)

// Video Player State
const currentStream = ref<StreamInfo | null>(null)
const currentPlayingAnimeTitle = ref('')
const currentPlayingEpisodeTitle = ref('')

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
    billboardAnime.value = home.billboard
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
  } catch (e) {
    console.error('Lỗi tải server phát:', e)
  } finally {
    isLoadingServers.value = false
  }
}

async function playServer(server: VideoServer) {
  if (!selectedAnime.value || !selectedEpisode.value) return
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
  <div class="min-h-screen bg-bg text-cream font-sans relative selection:bg-accent selection:text-bg">
    <!-- Ambient Aurora Background Layer -->
    <AmbientBackground />

    <!-- Top Fixed Navigation -->
    <Navbar
      :providers="providers"
      :current-provider="currentProvider"
      :active-tab="activeTab"
      @select-provider="handleProviderSwitch"
      @search="handleSearch"
      @select-tab="activeTab = $event"
    />

    <!-- Deprecated Provider Warning (Anime47 / AnimeHay) -->
    <ProviderWarning :provider="currentProvider" @switch="handleProviderSwitch" />

    <!-- Main Content Area -->
    <main class="pb-24">
      <!-- Search View Mode -->
      <section v-if="isSearching" class="max-w-7xl mx-auto px-4 sm:px-8 pt-28">
        <h2 class="text-2xl font-bold text-cream mb-6 font-sans">
          Kết quả tìm kiếm ({{ searchResults.length }})
        </h2>
        <div v-if="searchResults.length > 0" class="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 gap-4 sm:gap-6">
          <AnimeCard
            v-for="item in searchResults"
            :key="item.id"
            :anime="item"
            @click="openAnimeDetail(item)"
            @play="quickPlay(item)"
          />
        </div>
        <p v-else class="text-cream-50 italic">
          Không tìm thấy anime phù hợp với từ khóa của bạn.
        </p>
      </section>

      <!-- Normal Browsing Mode -->
      <div v-else>
        <!-- Netflix Spotlight Billboard -->
        <HeroBillboard
          :anime="billboardAnime"
          @play="quickPlay"
          @detail="openAnimeDetail"
        />

        <!-- Continue Watching Rail -->
        <ContinueWatchingRail
          :items="continueWatching"
          @play="(item) => openAnimeDetail({ id: item.animeId, title: item.animeTitle, source: item.provider })"
        />

        <!-- Trending Rail -->
        <AnimeRail
          title="Đang thịnh hành"
          :items="trendingAnimes"
          @click="openAnimeDetail"
          @play="quickPlay"
        />

        <!-- Top 10 trong tuần (with Netflix Rank Numbers) -->
        <AnimeRail
          title="Top 10 trong tuần"
          :items="trendingAnimes.slice(0, 10)"
          :show-rank="true"
          @click="openAnimeDetail"
          @play="quickPlay"
        />

        <!-- Latest Updated Rail -->
        <AnimeRail
          title="Mới cập nhật"
          :items="latestAnimes"
          @click="openAnimeDetail"
          @play="quickPlay"
        />
      </div>
    </main>

    <!-- Detail Modal -->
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
      @close="currentStream = null"
    />
  </div>
</template>

