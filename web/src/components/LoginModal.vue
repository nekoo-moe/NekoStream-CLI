<script setup lang="ts">
import { ref } from 'vue'
import { X, Globe, Key, CheckCircle, AlertCircle, Loader2, Sparkles, LogIn } from 'lucide-vue-next'
import { loginInteractive, saveAuthCookies } from '../lib/api'
import type { AuthStatus } from '../types/anime'

defineProps<{
  isOpen: boolean
}>()

const emit = defineEmits<{
  (e: 'close'): void
  (e: 'success', status: AuthStatus): void
}>()

const activeTab = ref<'browser' | 'cookie'>('browser')
const isLoading = ref(false)
const errorMessage = ref('')
const successMessage = ref('')

// Manual cookie form
const cookieString = ref('')
const userDisplayName = ref('')

async function handleBrowserLogin() {
  isLoading.value = true
  errorMessage.value = ''
  successMessage.value = ''

  try {
    const res = await loginInteractive('animevietsub')
    if (res.success && res.status.loggedIn) {
      successMessage.value = `Đăng nhập thành công! Xin chào ${res.status.userDisplayName || 'bạn'}`
      emit('success', res.status)
      setTimeout(() => {
        emit('close')
      }, 1200)
    } else {
      errorMessage.value = 'Không tìm thấy phiên đăng nhập hợp lệ.'
    }
  } catch (err: any) {
    errorMessage.value = err?.message || 'Đăng nhập bị hủy hoặc quá thời gian.'
  } finally {
    isLoading.value = false
  }
}

async function handleCookieLogin() {
  if (!cookieString.value.trim()) {
    errorMessage.value = 'Vui lòng nhập chuỗi cookie từ trình duyệt'
    return
  }

  isLoading.value = true
  errorMessage.value = ''
  successMessage.value = ''

  try {
    const res = await saveAuthCookies({
      provider: 'animevietsub',
      cookieString: cookieString.value.trim(),
      userDisplayName: userDisplayName.value.trim() || undefined,
    })

    if (res.success && res.status.loggedIn) {
      successMessage.value = `Lưu cookie thành công! Xin chào ${res.status.userDisplayName || 'bạn'}`
      emit('success', res.status)
      setTimeout(() => {
        emit('close')
      }, 1200)
    } else {
      errorMessage.value = 'Cookie không hợp lệ hoặc đã hết hạn.'
    }
  } catch (err: any) {
    errorMessage.value = err?.message || 'Lỗi khi lưu cookie'
  } finally {
    isLoading.value = false
  }
}
</script>

<template>
  <div
    v-if="isOpen"
    class="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/80 backdrop-blur-md animate-fade-in"
    @click.self="emit('close')"
  >
    <div
      class="relative w-full max-w-md rounded-[28px] bg-md-surface-container-high border border-md-outline-variant/30 p-6 sm:p-8 shadow-elevation-4 overflow-hidden flex flex-col gap-6 animate-scale-up"
    >
      <!-- Background Ambient Glow -->
      <div
        class="absolute -top-24 -right-24 w-48 h-48 bg-rose/20 rounded-full blur-3xl pointer-events-none"
      />
      <div
        class="absolute -bottom-24 -left-24 w-48 h-48 bg-md-primary/20 rounded-full blur-3xl pointer-events-none"
      />

      <!-- Header: Logo, Title & Close -->
      <div class="relative flex items-center justify-between">
        <div class="flex items-center gap-3">
          <div
            class="w-12 h-12 rounded-2xl bg-gradient-to-tr from-rose via-orange to-amber-500 flex items-center justify-center shadow-elevation-2"
          >
            <LogIn class="w-6 h-6 text-white" />
          </div>
          <div>
            <h2 class="text-lg font-bold text-md-on-surface font-sans">
              Đăng nhập AnimeVietsub
            </h2>
            <p class="text-xs text-md-on-surface-variant font-mono">
              Đồng bộ Tủ phim & Lịch sử tài khoản
            </p>
          </div>
        </div>

        <button
          @click="emit('close')"
          class="w-9 h-9 rounded-full bg-md-surface-container-highest hover:bg-md-surface-container-highest/80 text-md-on-surface-variant flex items-center justify-center transition-colors cursor-pointer"
        >
          <X class="w-4 h-4" />
        </button>
      </div>

      <!-- Tab Buttons (Material 3 Segmented Buttons) -->
      <div class="flex rounded-2xl bg-md-surface-container p-1 border border-md-outline-variant/30">
        <button
          @click="activeTab = 'browser'"
          :class="[
            'flex-1 flex items-center justify-center gap-2 py-2 rounded-xl text-xs font-semibold transition-all cursor-pointer',
            activeTab === 'browser'
              ? 'bg-md-primary text-md-on-primary shadow-elevation-1'
              : 'text-md-on-surface-variant hover:text-md-on-surface'
          ]"
        >
          <Globe class="w-3.5 h-3.5" />
          <span>Mở trình duyệt (Tự động)</span>
        </button>

        <button
          @click="activeTab = 'cookie'"
          :class="[
            'flex-1 flex items-center justify-center gap-2 py-2 rounded-xl text-xs font-semibold transition-all cursor-pointer',
            activeTab === 'cookie'
              ? 'bg-md-primary text-md-on-primary shadow-elevation-1'
              : 'text-md-on-surface-variant hover:text-md-on-surface'
          ]"
        >
          <Key class="w-3.5 h-3.5" />
          <span>Dán Cookie</span>
        </button>
      </div>

      <!-- Tab Content 1: Browser Interactive Login -->
      <div v-if="activeTab === 'browser'" class="flex flex-col gap-4">
        <div class="p-4 rounded-2xl bg-md-surface-container border border-md-outline-variant/20 flex flex-col gap-2.5">
          <div class="flex items-center gap-2 text-xs font-bold text-md-primary">
            <Sparkles class="w-4 h-4 text-md-primary" />
            <span>Tiện lợi & Bảo mật 100%</span>
          </div>
          <p class="text-xs text-md-on-surface-variant leading-relaxed">
            Hệ thống sẽ mở một cửa sổ Chromium riêng biệt để bạn đăng nhập trực tiếp trên AnimeVietsub. Sau khi đăng nhập thành công, cửa sổ sẽ tự động đóng và lưu cookie an toàn.
          </p>
        </div>

        <button
          @click="handleBrowserLogin"
          :disabled="isLoading"
          class="w-full py-3.5 rounded-2xl bg-gradient-to-r from-rose to-orange hover:from-rose/90 hover:to-orange/90 text-white font-bold text-sm shadow-elevation-2 flex items-center justify-center gap-2.5 transition-all duration-200 cursor-pointer disabled:opacity-50 disabled:cursor-not-allowed hover:scale-[1.01] active:scale-[0.99]"
        >
          <Loader2 v-if="isLoading" class="w-4 h-4 animate-spin" />
          <Globe v-else class="w-4 h-4" />
          <span>{{ isLoading ? 'Đang chờ đăng nhập trong trình duyệt...' : 'Bắt đầu đăng nhập ngay' }}</span>
        </button>
      </div>

      <!-- Tab Content 2: Manual Cookie Login -->
      <div v-else class="flex flex-col gap-4">
        <div class="flex flex-col gap-1.5">
          <label class="text-xs font-bold text-md-on-surface">Tên hiển thị (Tùy chọn)</label>
          <input
            v-model="userDisplayName"
            type="text"
            placeholder="Ví dụ: Heiznerd Nguyễn"
            class="px-3.5 py-2.5 rounded-xl bg-md-surface-container border border-md-outline-variant/40 text-xs text-md-on-surface focus:outline-none focus:border-md-primary"
          />
        </div>

        <div class="flex flex-col gap-1.5">
          <label class="text-xs font-bold text-md-on-surface">Cookie AnimeVietsub</label>
          <textarea
            v-model="cookieString"
            rows="4"
            placeholder="Dán chuỗi cookie (e.g. PHPSESSID=...; user=...)"
            class="px-3.5 py-2.5 rounded-xl bg-md-surface-container border border-md-outline-variant/40 text-xs text-md-on-surface font-mono focus:outline-none focus:border-md-primary resize-none"
          />
        </div>

        <button
          @click="handleCookieLogin"
          :disabled="isLoading"
          class="w-full py-3.5 rounded-2xl bg-md-primary hover:bg-md-primary/90 text-md-on-primary font-bold text-sm shadow-elevation-2 flex items-center justify-center gap-2 transition-all duration-200 cursor-pointer disabled:opacity-50 disabled:cursor-not-allowed hover:scale-[1.01] active:scale-[0.99]"
        >
          <Loader2 v-if="isLoading" class="w-4 h-4 animate-spin" />
          <CheckCircle v-else class="w-4 h-4" />
          <span>{{ isLoading ? 'Đang xác thực cookie...' : 'Xác nhận & Kết nối' }}</span>
        </button>
      </div>

      <!-- Status Alerts -->
      <div
        v-if="errorMessage"
        class="p-3 rounded-xl bg-rose/15 border border-rose/30 text-rose text-xs flex items-center gap-2"
      >
        <AlertCircle class="w-4 h-4 shrink-0" />
        <span>{{ errorMessage }}</span>
      </div>

      <div
        v-if="successMessage"
        class="p-3 rounded-xl bg-mint/15 border border-mint/30 text-mint text-xs flex items-center gap-2"
      >
        <CheckCircle class="w-4 h-4 shrink-0" />
        <span>{{ successMessage }}</span>
      </div>
    </div>
  </div>
</template>

