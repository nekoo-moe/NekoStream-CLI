<script setup lang="ts">
import { ref, computed, onMounted, onUnmounted } from 'vue'
import {
  X,
  Search,
  Check,
  SlidersHorizontal,
} from 'lucide-vue-next'
import { ALL_GENRES, GENRE_CATEGORIES, type GenreItem } from '../lib/genres'

const props = defineProps<{
  isOpen: boolean
  selectedGenre: string
}>()

const emit = defineEmits<{
  (e: 'select', genreName: string): void
  (e: 'close'): void
}>()

const searchQuery = ref('')
const selectedCategory = ref<string>('all')

const filteredGenres = computed(() => {
  let list = ALL_GENRES
  if (selectedCategory.value !== 'all') {
    list = list.filter((g) => g.category === selectedCategory.value)
  }
  if (searchQuery.value.trim()) {
    const q = searchQuery.value.trim().toLowerCase()
    list = list.filter(
      (g) =>
        g.name.toLowerCase().includes(q) ||
        g.enName.toLowerCase().includes(q) ||
        g.slug.toLowerCase().includes(q)
    )
  }
  return list
})

function handleSelect(genre: GenreItem) {
  emit('select', genre.name)
  emit('close')
}

function handleKeyDown(e: KeyboardEvent) {
  if (e.key === 'Escape' && props.isOpen) {
    emit('close')
  }
}

onMounted(() => {
  window.addEventListener('keydown', handleKeyDown)
})

onUnmounted(() => {
  window.removeEventListener('keydown', handleKeyDown)
})
</script>

<template>
  <div
    v-if="isOpen"
    class="fixed inset-0 z-50 flex items-center justify-center p-3 sm:p-6 bg-md-surface/85 backdrop-blur-2xl animate-fade-in select-none"
    @click="emit('close')"
  >
    <!-- Modal Container -->
    <div
      @click.stop
      class="relative w-full max-w-3xl rounded-modal bg-md-surface-container border border-md-outline-variant/30 shadow-elevation-5 overflow-hidden flex flex-col max-h-[85vh] my-auto animate-scale-in"
    >
      <!-- Header -->
      <div class="px-5 sm:px-6 py-4 border-b border-md-outline-variant/20 flex items-center justify-between bg-md-surface-container-high/60 backdrop-blur-md">
        <div class="flex items-center gap-2.5">
          <div class="w-9 h-9 rounded-full bg-md-primary/15 text-md-primary flex items-center justify-center">
            <SlidersHorizontal class="w-5 h-5" />
          </div>
          <div>
            <h3 class="text-base sm:text-lg font-bold text-md-on-surface font-sans">
              Khám Phá Tất Cả Thể Loại
            </h3>
            <p class="text-xs text-md-on-surface-variant font-sans">
              Chọn thể loại anime bạn muốn xem và lọc trực tiếp
            </p>
          </div>
        </div>

        <button
          @click="emit('close')"
          class="w-8 h-8 rounded-full bg-md-surface-container-highest hover:bg-rose/20 hover:text-rose text-md-on-surface flex items-center justify-center transition-all cursor-pointer"
          title="Đóng (ESC)"
        >
          <X class="w-4 h-4" />
        </button>
      </div>

      <!-- Quick Search & Category Tabs -->
      <div class="p-4 sm:p-5 border-b border-md-outline-variant/20 space-y-3 bg-md-surface-container-low">
        <!-- Search input inside modal -->
        <div class="flex items-center gap-2.5 px-3.5 py-2 rounded-2xl bg-md-surface-container-high border border-md-outline-variant/30 focus-within:border-md-primary transition-colors">
          <Search class="w-4 h-4 text-md-on-surface-variant shrink-0" />
          <input
            v-model="searchQuery"
            type="text"
            placeholder="Tìm kiếm thể loại (ví dụ: Isekai, Hành động, School...)"
            class="bg-transparent text-xs sm:text-sm text-md-on-surface placeholder-md-on-surface-variant/60 focus:outline-none w-full font-sans"
          />
          <button v-if="searchQuery" @click="searchQuery = ''" class="text-md-on-surface-variant hover:text-md-on-surface cursor-pointer">
            <X class="w-3.5 h-3.5" />
          </button>
        </div>

        <!-- Thematic Category Filter Chips -->
        <div class="flex items-center gap-1.5 overflow-x-auto no-scrollbar pb-1">
          <button
            v-for="cat in GENRE_CATEGORIES"
            :key="cat.id"
            @click="selectedCategory = cat.id"
            :class="[
              'px-3 py-1 rounded-full text-xs font-sans transition-all duration-200 cursor-pointer shrink-0 border select-none',
              selectedCategory === cat.id
                ? 'bg-md-secondary-container text-md-on-secondary-container border-md-secondary font-bold'
                : 'bg-md-surface-container text-md-on-surface-variant hover:text-md-on-surface border-md-outline-variant/20 font-medium'
            ]"
          >
            {{ cat.label }}
          </button>
        </div>
      </div>

      <!-- Genres Grid -->
      <div class="p-5 sm:p-6 overflow-y-auto custom-scrollbar flex-1">
        <div
          v-if="filteredGenres.length > 0"
          class="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 gap-2.5 sm:gap-3"
        >
          <button
            v-for="genre in filteredGenres"
            :key="genre.name"
            @click="handleSelect(genre)"
            :class="[
              'group p-3 rounded-2xl border text-left transition-all duration-200 cursor-pointer flex items-center justify-between active:scale-95 select-none',
              selectedGenre === genre.name
                ? 'bg-gradient-to-r from-md-primary-container/90 to-md-secondary-container/90 text-md-on-primary-container border-md-primary shadow-elevation-1'
                : 'bg-md-surface-container-high/70 hover:bg-md-surface-container-highest text-md-on-surface border-md-outline-variant/30 hover:border-md-primary/40'
            ]"
          >
            <div class="flex items-center gap-2.5 truncate mr-2">
              <div
                :class="[
                  'w-8 h-8 rounded-full flex items-center justify-center shrink-0 transition-colors',
                  selectedGenre === genre.name
                    ? 'bg-md-on-primary-container/20 text-md-on-primary-container'
                    : 'bg-md-surface-container text-md-primary group-hover:bg-md-primary/20'
                ]"
              >
                <component :is="genre.icon" class="w-4 h-4" />
              </div>
              <div class="truncate">
                <h4 class="text-xs sm:text-sm font-bold font-sans truncate">
                  {{ genre.name }}
                </h4>
                <p class="text-[10px] font-mono opacity-70 truncate">
                  {{ genre.enName }}
                </p>
              </div>
            </div>

            <!-- Selected Checkmark -->
            <Check
              v-if="selectedGenre === genre.name"
              class="w-4 h-4 text-md-on-primary-container stroke-[2.5] shrink-0"
            />
          </button>
        </div>

        <!-- Empty search result -->
        <div v-else class="py-12 text-center space-y-2">
          <p class="text-sm font-sans text-md-on-surface-variant italic">
            Không tìm thấy thể loại nào phù hợp với "{{ searchQuery }}"
          </p>
          <button
            @click="searchQuery = ''; selectedCategory = 'all'"
            class="text-xs font-mono font-bold text-md-primary hover:underline cursor-pointer"
          >
            Xem lại tất cả thể loại
          </button>
        </div>
      </div>
    </div>
  </div>
</template>
