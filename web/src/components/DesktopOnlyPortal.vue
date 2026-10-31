<template>
  <div class="min-h-screen bg-md-surface text-md-on-surface font-sans relative selection:bg-md-primary selection:text-md-on-primary flex flex-col justify-between overflow-x-hidden">
    <!-- Ambient Aurora Glow -->
    <div class="fixed inset-0 pointer-events-none z-0 overflow-hidden">
      <div class="absolute -top-40 -left-40 w-96 h-96 bg-md-primary/20 rounded-full blur-[120px] animate-pulse" />
      <div class="absolute top-1/3 -right-40 w-[500px] h-[500px] bg-md-tertiary/15 rounded-full blur-[140px]" />
      <div class="absolute -bottom-40 left-1/3 w-[600px] h-[600px] bg-md-secondary/15 rounded-full blur-[150px]" />
    </div>

    <!-- Header Bar -->
    <header class="relative z-10 w-full max-w-6xl mx-auto px-6 py-6 flex items-center justify-between">
      <div class="flex items-center gap-3">
        <div class="w-11 h-11 rounded-2xl bg-md-primary text-md-on-primary flex items-center justify-center shadow-elevation-2 shadow-md-primary/20">
          <span class="material-symbols-rounded text-2xl">movie</span>
        </div>
        <div>
          <span class="text-title-medium font-black tracking-tight text-md-on-surface">NekoStream</span>
          <span class="ml-2 px-2 py-0.5 rounded-full text-[10px] font-bold font-mono uppercase bg-md-primary/15 text-md-primary border border-md-primary/30">
            Full Desktop Platform
          </span>
        </div>
      </div>

      <a
        href="https://github.com/nekoo-moe/NekoStream-CLI"
        target="_blank"
        rel="noopener"
        class="hidden sm:inline-flex items-center gap-2 px-4 py-2 rounded-full bg-md-surface-container-high border border-md-outline-variant/40 hover:border-md-primary text-xs font-bold text-md-on-surface transition-all hover:scale-105 active:scale-95"
      >
        <span class="material-symbols-rounded text-base">code</span>
        GitHub Repository
      </a>
    </header>

    <!-- Main Container -->
    <main class="relative z-10 w-full max-w-5xl mx-auto px-6 py-8 sm:py-12 flex flex-col items-center text-center space-y-10">
      <!-- Eyebrow Pill -->
      <div class="inline-flex items-center gap-2 px-4 py-1.5 rounded-full bg-md-surface-container-high border border-md-outline-variant/40 shadow-elevation-1">
        <span class="w-2 h-2 rounded-full bg-mint animate-pulse" />
        <span class="text-xs font-bold text-md-on-surface">Chuyển đổi sang ứng dụng NekoStream Desktop thuần túy</span>
      </div>

      <!-- Headline & Description -->
      <div class="space-y-4 max-w-3xl">
        <h1 class="text-headline-large sm:text-display-small font-black tracking-tight text-md-on-surface leading-tight">
          Trải nghiệm Anime mượt mà, không giới hạn trên <span class="text-transparent bg-clip-text bg-gradient-to-r from-md-primary via-md-tertiary to-pink-400">NekoStream Desktop</span>
        </h1>
        <p class="text-body-large text-md-on-surface-variant leading-relaxed">
          Các nhà cung cấp phim (AnimeVietsub, Anime47, AbyssPlayer, Hydrax) đã nâng cấp cơ chế bảo mật và hoàn toàn chặn phát trên trình duyệt web thông thường (lỗi CORS, chặn iframe và bẫy quảng cáo). Để đảm bảo chất lượng phát video cao nhất, NekoStream chính thức chuyển toàn bộ nền tảng sang ứng dụng Desktop chuyên dụng.
        </p>
      </div>

      <!-- Party Invite Callout (If ?party= query present) -->
      <div
        v-if="partyCode"
        class="w-full max-w-xl bg-md-primary-container/30 border border-md-primary/40 rounded-3xl p-6 text-center space-y-4 shadow-elevation-2 backdrop-blur-xl animate-scale-up"
      >
        <div class="inline-flex items-center gap-2 px-3 py-1 rounded-full text-xs font-bold bg-md-primary text-md-on-primary">
          <span class="material-symbols-rounded text-sm">groups</span>
          Lời mời xem chung (Watch Party)
        </div>
        <div>
          <p class="text-xs text-md-on-surface-variant font-medium">Mã phòng xem chung của bạn bè:</p>
          <p class="text-headline-medium font-black font-mono text-md-primary tracking-widest mt-1">
            {{ partyCode }}
          </p>
        </div>
        <div class="flex flex-col sm:flex-row items-center justify-center gap-2.5 pt-1">
          <a
            :href="desktopPartyProtocolUrl"
            class="w-full sm:w-auto px-6 py-3 rounded-full bg-md-primary text-md-on-primary font-bold text-xs hover:bg-md-primary/90 transition-all flex items-center justify-center gap-1.5 shadow-md shadow-md-primary/20"
          >
            <span class="material-symbols-rounded text-base">open_in_new</span>
            Mở phòng trong Desktop App
          </a>
          <button
            type="button"
            class="w-full sm:w-auto px-5 py-3 rounded-full bg-md-surface-container-highest hover:bg-md-primary/15 text-md-on-surface hover:text-md-primary font-bold text-xs transition-all flex items-center justify-center gap-1.5 cursor-pointer"
            @click="copyPartyCode"
          >
            <span class="material-symbols-rounded text-base">{{ copied ? 'check' : 'content_copy' }}</span>
            {{ copied ? 'Đã sao chép mã!' : 'Sao chép mã phòng' }}
          </button>
        </div>
      </div>

      <!-- Call to Action Buttons -->
      <div class="flex flex-col sm:flex-row items-center justify-center gap-4 w-full max-w-md pt-2">
        <a
          href="nekostream://"
          class="w-full sm:flex-1 py-4 px-6 rounded-full bg-md-primary text-md-on-primary font-bold text-label-large hover:bg-md-primary/90 active:scale-[.98] transition-all shadow-xl shadow-md-primary/25 flex items-center justify-center gap-2.5 cursor-pointer text-center"
        >
          <span class="material-symbols-rounded text-2xl">desktop_windows</span>
          Mở NekoStream Desktop
        </a>

        <a
          href="https://github.com/nekoo-moe/NekoStream-CLI/releases"
          target="_blank"
          rel="noopener"
          class="w-full sm:flex-1 py-4 px-6 rounded-full bg-md-surface-container-high border border-md-outline-variant/50 hover:border-md-primary text-md-on-surface font-bold text-label-large hover:bg-md-surface-container-highest active:scale-[.98] transition-all flex items-center justify-center gap-2 cursor-pointer text-center"
        >
          <span class="material-symbols-rounded text-xl">download</span>
          Tải bản cài đặt (Windows)
        </a>
      </div>

      <!-- Quick Command Snippet -->
      <div class="bg-md-surface-container-high/80 backdrop-blur-xl border border-md-outline-variant/30 rounded-2xl p-4 flex items-center justify-between gap-4 max-w-md w-full">
        <div class="flex items-center gap-2 text-xs font-mono text-md-on-surface-variant truncate">
          <span class="text-md-primary select-none">$</span>
          <span class="font-bold text-md-on-surface">npm run desktop</span>
        </div>
        <button
          type="button"
          class="shrink-0 text-xs font-bold text-md-primary hover:underline cursor-pointer flex items-center gap-1"
          @click="copySnippet('npm run desktop')"
        >
          <span class="material-symbols-rounded text-sm">{{ copiedSnippet ? 'check' : 'content_copy' }}</span>
          {{ copiedSnippet ? 'Đã chép' : 'Sao chép lệnh' }}
        </button>
      </div>

      <!-- 4 Core Advantages of Desktop App -->
      <div class="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-4 gap-4 w-full text-left pt-6">
        <!-- Feature 1 -->
        <div class="bg-md-surface-container-low/70 backdrop-blur-xl rounded-3xl p-5 border border-md-outline-variant/30 space-y-3">
          <div class="w-10 h-10 rounded-2xl bg-mint/15 text-mint flex items-center justify-center">
            <span class="material-symbols-rounded text-2xl">play_circle</span>
          </div>
          <h3 class="text-title-small font-bold text-md-on-surface">Bypass 100% Chặn Video</h3>
          <p class="text-xs text-md-on-surface-variant leading-relaxed">
            Tự động tiêm native Referer và Origin headers vào tầng mạng Electron, mở khóa các máy chủ HDX, Abyss, Hydrax và Anime47 mà không bị lỗi.
          </p>
        </div>

        <!-- Feature 2 -->
        <div class="bg-md-surface-container-low/70 backdrop-blur-xl rounded-3xl p-5 border border-md-outline-variant/30 space-y-3">
          <div class="w-10 h-10 rounded-2xl bg-md-error/15 text-md-error flex items-center justify-center">
            <span class="material-symbols-rounded text-2xl">shield</span>
          </div>
          <h3 class="text-title-small font-bold text-md-on-surface">Chặn sạch quảng cáo tầng mạng</h3>
          <p class="text-xs text-md-on-surface-variant leading-relaxed">
            Ngăn chặn triệt để pop-up nhảy tab, quảng cáo cờ bạc độc hại và bẫy anti-adblock ngay từ tiến trình nền trước khi trình duyệt hiển thị.
          </p>
        </div>

        <!-- Feature 3 -->
        <div class="bg-md-surface-container-low/70 backdrop-blur-xl rounded-3xl p-5 border border-md-outline-variant/30 space-y-3">
          <div class="w-10 h-10 rounded-2xl bg-md-primary/15 text-md-primary flex items-center justify-center">
            <span class="material-symbols-rounded text-2xl">cloud_sync</span>
          </div>
          <h3 class="text-title-small font-bold text-md-on-surface">Xem chung & Cloudflare Quick Tunnel</h3>
          <p class="text-xs text-md-on-surface-variant leading-relaxed">
            Tạo phòng Watch Party toàn cầu với đường link Cloudflare HTTPS siêu tốc, thoại Voice P2P độ trễ thấp và đồng bộ chuẩn từng mili-giây.
          </p>
        </div>

        <!-- Feature 4 -->
        <div class="bg-md-surface-container-low/70 backdrop-blur-xl rounded-3xl p-5 border border-md-outline-variant/30 space-y-3">
          <div class="w-10 h-10 rounded-2xl bg-md-tertiary/15 text-md-tertiary flex items-center justify-center">
            <span class="material-symbols-rounded text-2xl">smart_toy</span>
          </div>
          <h3 class="text-title-small font-bold text-md-on-surface">Discord Rich Presence</h3>
          <p class="text-xs text-md-on-surface-variant leading-relaxed">
            Tự động cập nhật tên anime, số tập và thời gian xem phim trực tiếp lên Discord profile của bạn một cách mượt mà và tự nhiên.
          </p>
        </div>
      </div>
    </main>

    <!-- Footer -->
    <footer class="relative z-10 w-full py-8 text-center text-xs text-md-on-surface-variant/60 font-medium">
      <p>NekoStream CLI & Desktop • Phát triển cho cộng đồng yêu thích Anime</p>
    </footer>
  </div>
</template>

<script setup lang="ts">
import { ref, computed } from 'vue'

const props = defineProps<{
  partyCode?: string
}>()

const copied = ref(false)
const copiedSnippet = ref(false)

const desktopPartyProtocolUrl = computed(() => {
  const currentUrl = typeof window !== 'undefined' ? window.location.href : ''
  if (props.partyCode) {
    return `nekostream://party?code=${encodeURIComponent(props.partyCode)}&url=${encodeURIComponent(currentUrl)}`
  }
  return `nekostream://`
})

async function copyText(text: string) {
  try {
    if (navigator.clipboard?.writeText) {
      await navigator.clipboard.writeText(text)
    } else {
      const el = document.createElement('textarea')
      el.value = text
      document.body.appendChild(el)
      el.select()
      document.execCommand('copy')
      document.body.removeChild(el)
    }
  } catch {
    /* ignore */
  }
}

function copyPartyCode() {
  if (props.partyCode) {
    copyText(props.partyCode)
    copied.value = true
    setTimeout(() => {
      copied.value = false
    }, 2000)
  }
}

function copySnippet(cmd: string) {
  copyText(cmd)
  copiedSnippet.value = true
  setTimeout(() => {
    copiedSnippet.value = false
  }, 2000)
}
</script>

<style scoped>
.animate-scale-up {
  animation: scaleUp 0.3s cubic-bezier(0.16, 1, 0.3, 1) forwards;
}
@keyframes scaleUp {
  from {
    transform: scale(0.96);
    opacity: 0;
  }
  to {
    transform: scale(1);
    opacity: 1;
  }
}
</style>

