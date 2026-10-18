<script setup lang="ts">
import { Film, Github, Heart, ShieldAlert, Sparkles, ArrowUp } from 'lucide-vue-next'

const emit = defineEmits<{
  (e: 'selectTab', tab: string): void
}>()

function scrollToTop() {
  window.scrollTo({ top: 0, behavior: 'smooth' })
}
</script>

<template>
  <footer class="mt-auto border-t border-md-outline-variant/20 bg-md-surface-container-lowest/80 backdrop-blur-xl relative z-10 transition-colors">
    <div class="max-w-7xl mx-auto px-4 sm:px-8 py-10 sm:py-14">
      <div class="grid grid-cols-1 md:grid-cols-4 gap-8 sm:gap-10 mb-10">
        <!-- Brand & Description -->
        <div class="md:col-span-2 space-y-4">
          <div class="flex items-center gap-3">
            <div class="w-10 h-10 rounded-2xl bg-gradient-to-tr from-md-primary via-md-secondary to-orange flex items-center justify-center shadow-elevation-2">
              <Film class="w-5 h-5 text-md-on-primary" />
            </div>
            <div>
              <span class="text-xl font-extrabold tracking-tight bg-gradient-to-r from-md-primary via-rose to-md-tertiary bg-clip-text text-transparent font-sans">
                NekoStream
              </span>
              <span class="ml-2 px-2 py-0.5 rounded-full text-[10px] font-mono font-bold bg-md-primary-container text-md-on-primary-container border border-md-primary/30">
                v2026.4.4
              </span>
            </div>
          </div>

          <p class="text-sm text-md-on-surface-variant max-w-md leading-relaxed font-sans">
            Trải nghiệm xem anime điện ảnh đỉnh cao kết hợp với <span class="text-md-on-surface font-semibold">Material 3 Expressive</span>, hỗ trợ đa nguồn dữ liệu, phụ đề tiếng Việt tự động và khả năng stream HLS mượt mà.
          </p>

          <div class="flex flex-wrap items-center gap-2 pt-1 font-mono text-xs">
            <span class="px-2.5 py-1 rounded-lg bg-md-surface-container border border-md-outline-variant/30 text-md-on-surface-variant">
              Material 3
            </span>
            <span class="px-2.5 py-1 rounded-lg bg-md-surface-container border border-md-outline-variant/30 text-md-on-surface-variant">
              Vue 3 + Vite
            </span>
            <span class="px-2.5 py-1 rounded-lg bg-md-surface-container border border-md-outline-variant/30 text-md-on-surface-variant">
              Tailwind CSS
            </span>
            <span class="px-2.5 py-1 rounded-lg bg-md-surface-container border border-md-outline-variant/30 text-md-on-surface-variant">
              ArtPlayer HLS
            </span>
          </div>
        </div>

        <!-- Quick Navigation -->
        <div class="space-y-3">
          <h4 class="text-xs font-bold uppercase tracking-wider text-md-on-surface font-mono">
            Khám phá
          </h4>
          <ul class="space-y-2 text-sm text-md-on-surface-variant font-sans">
            <li>
              <button
                @click="emit('selectTab', 'home')"
                class="hover:text-md-primary transition-colors cursor-pointer"
              >
                Trang chủ & Đề xuất
              </button>
            </li>
            <li>
              <button
                @click="emit('selectTab', 'trending')"
                class="hover:text-md-primary transition-colors cursor-pointer"
              >
                Thịnh hành tuần
              </button>
            </li>
            <li>
              <button
                @click="emit('selectTab', 'latest')"
                class="hover:text-md-primary transition-colors cursor-pointer"
              >
                Mới cập nhật
              </button>
            </li>
            <li>
              <button
                @click="emit('selectTab', 'schedule')"
                class="hover:text-md-primary transition-colors cursor-pointer"
              >
                Lịch chiếu phim
              </button>
            </li>
            <li>
              <button
                @click="emit('selectTab', 'history')"
                class="hover:text-md-primary transition-colors cursor-pointer"
              >
                Lịch sử xem phim
              </button>
            </li>
          </ul>
        </div>

        <!-- Disclaimer & Sources -->
        <div class="space-y-3">
          <h4 class="text-xs font-bold uppercase tracking-wider text-md-on-surface font-mono flex items-center gap-1.5">
            <ShieldAlert class="w-3.5 h-3.5 text-md-tertiary" />
            <span>Tuyên bố miễn trừ</span>
          </h4>
          <p class="text-xs text-md-on-surface-variant/90 leading-relaxed font-sans">
            NekoStream là trình thu thập dữ liệu mã nguồn mở phi thương mại. Mọi nội dung video được lập chỉ mục tự động từ các nguồn bên thứ ba trên internet và không lưu trữ trên máy chủ của ứng dụng.
          </p>
          <div class="pt-2">
            <button
              @click="scrollToTop"
              class="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-full bg-md-surface-container-high hover:bg-md-primary hover:text-md-on-primary text-md-on-surface text-xs font-mono transition-all duration-200 cursor-pointer shadow-elevation-1"
            >
              <ArrowUp class="w-3.5 h-3.5" />
              <span>Về đầu trang</span>
            </button>
          </div>
        </div>
      </div>

      <!-- Bottom Bar -->
      <div class="pt-6 border-t border-md-outline-variant/15 flex flex-col sm:flex-row items-center justify-between gap-4 text-xs text-md-on-surface-variant font-mono">
        <div class="flex items-center gap-2">
          <span>&copy; 2026 NekoStream-CLI.</span>
          <span>Phát triển vì cộng đồng yêu thích Anime.</span>
        </div>
        <div class="flex items-center gap-4">
          <span class="inline-flex items-center gap-1 text-md-tertiary">
            <Sparkles class="w-3.5 h-3.5" />
            <span>Roll</span>
          </span>
        </div>
      </div>
    </div>
  </footer>
</template>

