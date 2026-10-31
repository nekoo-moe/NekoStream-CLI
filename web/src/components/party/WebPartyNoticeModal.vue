<template>
  <Teleport to="body">
    <Transition name="fade-modal">
      <div
        v-if="modelValue"
        class="fixed inset-0 z-[220] flex items-center justify-center p-4 sm:p-6"
        @click.self="$emit('update:modelValue', false)"
      >
        <!-- Backdrop Scrim -->
        <div class="absolute inset-0 bg-black/80 backdrop-blur-md" />

        <!-- Dialog Surface -->
        <div
          class="relative w-full max-w-lg bg-md-surface-container-high rounded-[28px] border border-md-outline-variant/40 shadow-2xl p-6 sm:p-7 overflow-hidden text-md-on-surface space-y-5 animate-scale-up"
          role="dialog"
          aria-modal="true"
        >
          <!-- Top Icon & Header -->
          <div class="flex items-start gap-4">
            <div class="w-12 h-12 rounded-2xl bg-md-primary/15 text-md-primary flex items-center justify-center shrink-0">
              <span class="material-symbols-rounded text-3xl">desktop_windows</span>
            </div>
            <div class="space-y-1">
              <div class="inline-flex items-center gap-1.5 px-2.5 py-0.5 rounded-full text-[10px] font-bold uppercase tracking-wider bg-md-primary/15 text-md-primary">
                <span class="w-1.5 h-1.5 rounded-full bg-md-primary animate-pulse" />
                NekoStream Desktop Exclusive
              </div>
              <h2 class="text-title-large font-bold leading-tight">
                Xem chung (Watch Party)
              </h2>
              <p class="text-xs text-md-on-surface-variant font-medium">
                Tính năng được tối ưu và thiết kế riêng cho NekoStream Desktop
              </p>
            </div>
          </div>

          <!-- Description Box -->
          <div class="bg-md-surface-container rounded-2xl p-4 border border-md-outline-variant/30 text-xs text-md-on-surface-variant leading-relaxed space-y-2">
            <p>
              Trình duyệt web thông thường có nhiều rào cản kỹ thuật từ nhà cung cấp phim (chặn iframe cross-origin, lỗi phân giải player, và giới hạn âm thanh).
            </p>
            <p class="text-md-on-surface font-medium">
              Để đảm bảo phát video chuẩn Full HD không quảng cáo, đồng bộ độ trễ chuẩn mili-giây và đàm thoại Voice Chat P2P siêu mượt, tính năng <strong>Xem chung (Watch Party)</strong> hoạt động độc quyền trên ứng dụng <strong>NekoStream Desktop</strong>.
            </p>
          </div>

          <!-- Room Code Card if party param present -->
          <div v-if="partyCode" class="bg-md-surface-container rounded-2xl p-4 border border-md-outline-variant/30 space-y-3">
            <div class="flex items-center justify-between text-xs">
              <span class="text-md-on-surface-variant font-medium">Mã phòng xem chung:</span>
              <span class="text-label-large font-mono font-black text-md-primary tracking-wider">{{ partyCode }}</span>
            </div>

            <div class="flex items-center gap-2">
              <button
                type="button"
                class="flex-1 py-2 px-3 rounded-xl bg-md-surface-container-highest hover:bg-md-primary/15 text-md-on-surface hover:text-md-primary text-xs font-bold transition-all flex items-center justify-center gap-1.5 cursor-pointer"
                @click="copyCode"
              >
                <span class="material-symbols-rounded text-sm">{{ copied === 'code' ? 'check' : 'content_copy' }}</span>
                {{ copied === 'code' ? 'Đã chép mã!' : 'Sao chép mã phòng' }}
              </button>

              <button
                type="button"
                class="flex-1 py-2 px-3 rounded-xl bg-md-surface-container-highest hover:bg-md-primary/15 text-md-on-surface hover:text-md-primary text-xs font-bold transition-all flex items-center justify-center gap-1.5 cursor-pointer"
                @click="copyLink"
              >
                <span class="material-symbols-rounded text-sm">{{ copied === 'link' ? 'check' : 'link' }}</span>
                {{ copied === 'link' ? 'Đã chép link!' : 'Sao chép link mời' }}
              </button>
            </div>
          </div>

          <!-- Actions -->
          <div class="space-y-2.5 pt-1">
            <!-- Open in Desktop App via protocol -->
            <a
              :href="desktopProtocolUrl"
              class="w-full py-3.5 px-4 rounded-full bg-md-primary text-md-on-primary font-bold text-label-large hover:bg-md-primary/90 active:scale-[.98] transition-all shadow-md shadow-md-primary/20 flex items-center justify-center gap-2 cursor-pointer text-center"
            >
              <span class="material-symbols-rounded text-xl">open_in_new</span>
              Mở trên NekoStream Desktop
            </a>

            <!-- Dismiss and watch alone on web -->
            <button
              type="button"
              class="w-full py-2.5 px-4 rounded-full hover:bg-md-on-surface/8 text-md-on-surface-variant text-xs font-bold transition-all text-center cursor-pointer"
              @click="dismissWebParty"
            >
              Xem phim một mình trên Web
            </button>
          </div>
        </div>
      </div>
    </Transition>
  </Teleport>
</template>

<script setup lang="ts">
import { ref, computed } from 'vue'

const props = defineProps<{
  modelValue: boolean
  partyCode?: string
}>()

const emit = defineEmits<{
  (e: 'update:modelValue', value: boolean): void
  (e: 'dismiss'): void
}>()

const copied = ref<'code' | 'link' | null>(null)

const desktopProtocolUrl = computed(() => {
  const currentUrl = typeof window !== 'undefined' ? window.location.href : ''
  if (props.partyCode) {
    return `nekostream://party?code=${encodeURIComponent(props.partyCode)}&url=${encodeURIComponent(currentUrl)}`
  }
  return `nekostream://party?url=${encodeURIComponent(currentUrl)}`
})

async function copyText(text: string, type: 'code' | 'link') {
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
    copied.value = type
    setTimeout(() => {
      if (copied.value === type) copied.value = null
    }, 2000)
  } catch {
    /* ignore */
  }
}

function copyCode() {
  if (props.partyCode) {
    copyText(props.partyCode, 'code')
  }
}

function copyLink() {
  if (typeof window !== 'undefined') {
    copyText(window.location.href, 'link')
  }
}

function dismissWebParty() {
  if (typeof window !== 'undefined') {
    const url = new URL(window.location.href)
    url.searchParams.delete('party')
    window.history.replaceState(null, '', url.pathname + (url.search ? url.search : ''))
    sessionStorage.removeItem('neko_guest_mode')
  }
  emit('update:modelValue', false)
  emit('dismiss')
}
</script>

<style scoped>
.fade-modal-enter-active,
.fade-modal-leave-active {
  transition: opacity 0.25s ease;
}
.fade-modal-enter-from,
.fade-modal-leave-to {
  opacity: 0;
}
.animate-scale-up {
  animation: scaleUp 0.25s cubic-bezier(0.16, 1, 0.3, 1) forwards;
}
@keyframes scaleUp {
  from {
    transform: scale(0.95);
    opacity: 0;
  }
  to {
    transform: scale(1);
    opacity: 1;
  }
}
</style>

