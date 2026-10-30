<template>
  <!-- Create Party Dialog -->
  <Teleport to="body">
    <Transition name="party-dialog">
      <div
        v-if="modelValue"
        class="fixed inset-0 z-[200] flex items-center justify-center p-3 sm:p-6"
        @click.self="$emit('update:modelValue', false)"
      >
        <!-- Scrim -->
        <div class="absolute inset-0 bg-black/70 backdrop-blur-md" />

        <!-- Dialog surface (Horizontal rectangle on desktop) -->
        <div
          class="relative w-full max-h-[92vh] bg-md-surface-container-high rounded-[28px] shadow-2xl flex flex-col border border-md-outline-variant/40 overflow-hidden transition-all duration-300"
          :class="roomInfo ? 'max-w-4xl' : 'max-w-md'"
          role="dialog"
          aria-modal="true"
          aria-label="Tạo phòng Watch Party"
        >
          <!-- Header -->
          <div class="flex items-center justify-between px-6 pt-5 pb-4 border-b border-md-outline-variant/40 bg-md-surface-container shrink-0">
            <div class="flex items-center gap-3">
              <div class="w-10 h-10 rounded-full bg-md-primary/15 text-md-primary flex items-center justify-center">
                <span class="material-symbols-rounded text-2xl">groups</span>
              </div>
              <div>
                <h2 class="text-title-large text-md-on-surface font-bold">Xem chung (Watch Party)</h2>
                <p class="text-body-small text-md-on-surface-variant">Chia sẻ phim cùng bạn bè với thoại trực tiếp và đồng bộ 100%</p>
              </div>
            </div>
            <button
              type="button"
              class="w-10 h-10 rounded-full hover:bg-md-on-surface/10 text-md-on-surface-variant flex items-center justify-center transition-colors"
              title="Đóng"
              @click="$emit('update:modelValue', false)"
            >
              <span class="material-symbols-rounded">close</span>
            </button>
          </div>

          <!-- Body Container (Scrollable if needed) -->
          <div class="p-5 sm:p-6 overflow-y-auto touch-scroll flex-1">
            <!-- Step 1: Input Nickname & Create -->
            <div v-if="!roomInfo" class="space-y-5 py-2">
              <div>
                <label class="text-label-medium text-md-on-surface-variant mb-2 block font-medium">Tên hiển thị của bạn trong phòng</label>
                <input
                  v-model="nickname"
                  type="text"
                  maxlength="20"
                  placeholder="Nhập tên của bạn (ví dụ: Neko, heiznerd...)"
                  class="w-full bg-md-surface-container rounded-2xl px-4 py-3.5 text-body-large text-md-on-surface outline-none border border-md-outline-variant focus:border-md-primary transition-colors"
                  @keydown.enter="createRoom"
                />
              </div>

              <button
                type="button"
                :disabled="!nickname.trim() || isCreating"
                class="w-full flex items-center justify-center gap-2 bg-md-primary text-md-on-primary rounded-full py-3.5 font-bold text-label-large disabled:opacity-40 hover:bg-md-primary/90 active:scale-[.98] transition-all shadow-lg shadow-md-primary/20"
                @click="createRoom"
              >
                <span class="material-symbols-rounded text-xl">add</span>
                {{ isCreating ? 'Đang khởi tạo phòng...' : 'Tạo phòng xem chung' }}
              </button>
            </div>

            <!-- Step 2: Landscape Rectangle 2-Column Layout after Room Created -->
            <div v-else class="space-y-5">
              <!-- Top Banner: Room Code Display -->
              <div class="flex flex-col sm:flex-row items-center justify-between gap-3 bg-md-surface-container rounded-2xl p-4 border border-md-outline-variant/40">
                <div class="flex items-center gap-3">
                  <span class="text-label-large text-md-on-surface-variant font-medium">Mã phòng:</span>
                  <span class="text-headline-small font-black font-mono text-md-primary tracking-wider">
                    {{ roomInfo.roomId }}
                  </span>
                </div>

                <div class="flex items-center gap-2 w-full sm:w-auto">
                  <button
                    type="button"
                    class="flex-1 sm:flex-none flex items-center justify-center gap-1.5 px-4 py-2 rounded-full font-medium text-label-medium transition-all"
                    :class="copied === 'code' ? 'bg-md-tertiary-container text-md-on-tertiary-container' : 'bg-md-surface-container-highest text-md-primary hover:bg-md-primary/10'"
                    @click="copyText(roomInfo!.roomId, 'code')"
                  >
                    <span class="material-symbols-rounded text-base">
                      {{ copied === 'code' ? 'check' : 'content_copy' }}
                    </span>
                    {{ copied === 'code' ? 'Đã sao chép mã!' : 'Sao chép mã' }}
                  </button>

                  <button
                    type="button"
                    class="flex-1 sm:flex-none flex items-center justify-center gap-1.5 px-4 py-2 rounded-full font-medium text-label-medium transition-all"
                    :class="copied === 'primary_link' ? 'bg-md-tertiary-container text-md-on-tertiary-container' : 'bg-md-primary text-md-on-primary hover:bg-md-primary/90'"
                    @click="copyText(primaryShareLink, 'primary_link')"
                  >
                    <span class="material-symbols-rounded text-base">
                      {{ copied === 'primary_link' ? 'check' : 'link' }}
                    </span>
                    {{ copied === 'primary_link' ? 'Đã sao chép link!' : 'Sao chép link mời' }}
                  </button>
                </div>
              </div>

              <!-- Two Equal Columns: LAN vs Internet -->
              <div class="grid grid-cols-1 md:grid-cols-2 gap-5">
                <!-- Column 1: Local Network (Wi-Fi / LAN) -->
                <div class="bg-md-surface-container rounded-3xl p-5 border border-md-outline-variant/40 flex flex-col justify-between space-y-4">
                  <div>
                    <div class="flex items-center gap-2 mb-1">
                      <span class="material-symbols-rounded text-md-primary">wifi</span>
                      <h3 class="text-title-medium font-bold text-md-on-surface">Cùng mạng Wi-Fi (Nhanh nhất)</h3>
                    </div>
                    <p class="text-body-small text-md-on-surface-variant">Dành cho bạn bè, người thân ở cùng nhà hoặc chung kết nối Wi-Fi.</p>
                  </div>

                  <!-- LAN QR Code -->
                  <div class="flex flex-col items-center justify-center py-2">
                    <div class="bg-white p-3 rounded-2xl shadow-md">
                      <img
                        :src="qrUrl"
                        alt="Wi-Fi QR Code"
                        width="150"
                        height="150"
                        class="rounded-lg block"
                        @error="qrError = true"
                      />
                    </div>
                    <p class="text-label-small text-md-on-surface-variant mt-2">Quét camera điện thoại để vào</p>
                  </div>

                  <!-- LAN Links list -->
                  <div class="space-y-1.5">
                    <div
                      v-for="(link, idx) in displayLanLinks"
                      :key="link"
                      class="flex items-center justify-between bg-md-surface-container-highest/70 rounded-xl px-3 py-2 border border-md-outline-variant/30"
                    >
                      <span class="text-body-small text-md-on-surface font-mono truncate mr-2">{{ link }}</span>
                      <button
                        type="button"
                        class="shrink-0 flex items-center gap-1 text-label-small font-medium transition-colors"
                        :class="copied === 'lan_' + idx ? 'text-md-tertiary font-bold' : 'text-md-primary hover:underline'"
                        @click="copyText(link, 'lan_' + idx)"
                      >
                        <span class="material-symbols-rounded text-base">
                          {{ copied === 'lan_' + idx ? 'check' : 'content_copy' }}
                        </span>
                        {{ copied === 'lan_' + idx ? 'Đã chép' : 'Chép' }}
                      </button>
                    </div>
                  </div>
                </div>

                <!-- Column 2: Remote Internet (Cloudflare Quick Tunnel) -->
                <div class="bg-md-surface-container rounded-3xl p-5 border border-md-outline-variant/40 flex flex-col justify-between space-y-4">
                  <div>
                    <div class="flex items-center gap-2 mb-1">
                      <span class="material-symbols-rounded text-md-tertiary">public</span>
                      <h3 class="text-title-medium font-bold text-md-on-surface">Link Internet (Khác mạng / 4G)</h3>
                    </div>
                    <p class="text-body-small text-md-on-surface-variant">Dùng Cloudflare Quick Tunnel — bảo mật HTTPS, miễn phí, không cần mở port.</p>
                  </div>

                  <!-- Internet Tunnel Content -->
                  <div class="flex-1 flex flex-col justify-center">
                    <!-- Case A: Cloudflared Not installed -->
                    <div v-if="systemCtx?.cloudflaredStatus === 'not_installed' && !cloudflaredInstalled" class="bg-md-secondary-container/30 rounded-2xl p-4 space-y-3 text-center my-auto">
                      <span class="material-symbols-rounded text-3xl text-md-secondary">cloud_download</span>
                      <p class="text-body-small text-md-on-surface">Cần tải <strong>cloudflared</strong> (~14 MB) để tạo liên kết Internet công khai.</p>
                      <button
                        type="button"
                        :disabled="isInstalling"
                        class="w-full flex items-center justify-center gap-2 bg-md-primary text-md-on-primary rounded-full py-2.5 text-label-medium font-bold disabled:opacity-50 hover:bg-md-primary/90 active:scale-[.98] transition-all"
                        @click="installCloudflared"
                      >
                        <span class="material-symbols-rounded text-base">download</span>
                        {{ isInstalling ? 'Đang tải cloudflared...' : 'Tải về & Cài đặt 1-Click' }}
                      </button>
                      <div v-if="isInstalling" class="space-y-1 pt-1">
                        <div class="h-1.5 bg-md-surface-variant rounded-full overflow-hidden">
                          <div class="h-full bg-md-primary rounded-full transition-all duration-300" :style="{ width: installProgress + '%' }" />
                        </div>
                        <p class="text-label-small text-md-on-surface-variant text-right">{{ installProgress }}%</p>
                      </div>
                    </div>

                    <!-- Case B: Cloudflared ready, tunnel not started yet -->
                    <div v-else-if="!tunnelUrl" class="text-center py-6 my-auto space-y-3">
                      <span class="material-symbols-rounded text-4xl text-md-tertiary">rocket_launch</span>
                      <p class="text-body-small text-md-on-surface-variant px-4">Tạo đường link HTTPS toàn cầu để bạn bè ở xa cùng tham gia phòng.</p>
                      <button
                        type="button"
                        :disabled="isTunnelStarting"
                        class="w-full flex items-center justify-center gap-2 bg-md-tertiary-container text-md-on-tertiary-container rounded-full py-3 text-label-large font-bold hover:brightness-105 active:scale-[.98] transition-all shadow-md"
                        @click="startTunnel"
                      >
                        <span class="material-symbols-rounded text-lg">{{ isTunnelStarting ? 'sync' : 'bolt' }}</span>
                        {{ isTunnelStarting ? 'Đang kết nối Cloudflare...' : 'Bật Link Internet' }}
                      </button>
                    </div>

                    <!-- Case C: Tunnel is running -->
                    <div v-else class="space-y-3 flex flex-col items-center">
                      <div class="bg-white p-3 rounded-2xl shadow-md">
                        <img :src="tunnelQrUrl" alt="Tunnel QR" width="150" height="150" class="rounded-lg block" />
                      </div>
                      <p class="text-label-small text-md-on-surface-variant">Quét để vào qua Internet 4G/5G</p>

                      <div class="w-full flex items-center justify-between bg-md-tertiary-container/30 rounded-xl px-3 py-2 border border-md-tertiary/30">
                        <span class="text-body-small text-md-on-surface font-mono truncate mr-2">{{ tunnelLink }}</span>
                        <button
                          type="button"
                          class="shrink-0 flex items-center gap-1 text-label-small font-bold text-md-tertiary hover:underline"
                          @click="copyText(tunnelLink!, 'tunnel')"
                        >
                          <span class="material-symbols-rounded text-base">
                            {{ copied === 'tunnel' ? 'check' : 'content_copy' }}
                          </span>
                          {{ copied === 'tunnel' ? 'Đã chép' : 'Chép' }}
                        </button>
                      </div>

                      <button
                        type="button"
                        class="text-label-small text-md-error hover:underline pt-1"
                        @click="stopTunnel"
                      >
                        Tắt link Internet
                      </button>
                    </div>
                  </div>
                </div>
              </div>
            </div>
          </div>

          <!-- Footer Actions -->
          <div class="px-6 py-4 border-t border-md-outline-variant/40 bg-md-surface-container flex items-center justify-between shrink-0">
            <span class="text-body-small text-md-on-surface-variant hidden sm:inline">
              {{ roomInfo ? 'Bạn bè quét QR hoặc dán link vào trình duyệt là có thể xem chung ngay.' : 'Khởi tạo phòng xem chung hoàn toàn miễn phí.' }}
            </span>
            <button
              type="button"
              class="ml-auto px-6 py-2.5 rounded-full bg-md-surface-container-highest text-md-on-surface font-semibold text-label-large hover:bg-md-on-surface/10 active:scale-95 transition-all"
              @click="$emit('update:modelValue', false)"
            >
              {{ roomInfo ? 'Xong & Tiếp tục xem' : 'Hủy' }}
            </button>
          </div>
        </div>
      </div>
    </Transition>
  </Teleport>
</template>

<script setup lang="ts">
import { ref, computed, onMounted, watch } from 'vue'
import { API_BASE } from '@/lib/api'
import type { CreateRoomResponse, SystemContext } from '@/types/party'
import { partyClient } from '@/lib/party-client'

const props = defineProps<{
  modelValue: boolean
  animeId?: string
  episodeId?: string
}>()

const emit = defineEmits<{
  'update:modelValue': [value: boolean]
  joined: [roomId: string, peerId: string]
}>()

const nickname = ref('')
const isCreating = ref(false)
const roomInfo = ref<CreateRoomResponse | null>(null)
const systemCtx = ref<SystemContext | null>(null)
const copied = ref<string | null>(null)
const qrError = ref(false)

// Cloudflared install
const isInstalling = ref(false)
const installProgress = ref(0)
const cloudflaredInstalled = ref(false)

// Tunnel
const isTunnelStarting = ref(false)
const tunnelUrl = ref<string | null>(null)

const displayLanLinks = computed(() => {
  if (!roomInfo.value) return []
  return [roomInfo.value.localLink, ...(roomInfo.value.lanLinks ?? [])]
})

const primaryShareLink = computed(() =>
  tunnelLink.value || displayLanLinks.value[1] || displayLanLinks.value[0] || ''
)

const qrUrl = computed(() => {
  const link = displayLanLinks.value[1] || displayLanLinks.value[0] || ''
  if (!link || qrError.value) return ''
  return `https://api.qrserver.com/v1/create-qr-code/?size=180x180&data=${encodeURIComponent(link)}`
})

const tunnelLink = computed(() =>
  tunnelUrl.value && roomInfo.value
    ? `${tunnelUrl.value}/?party=${roomInfo.value.roomId}`
    : null
)

const tunnelQrUrl = computed(() =>
  tunnelLink.value
    ? `https://api.qrserver.com/v1/create-qr-code/?size=180x180&data=${encodeURIComponent(tunnelLink.value)}`
    : ''
)

async function fetchSystemContext() {
  try {
    const res = await fetch(`${API_BASE}/system/context`)
    if (res.ok) {
      const data = (await res.json()) as SystemContext
      systemCtx.value = data
      if (data.cloudflaredStatus === 'ready') {
        cloudflaredInstalled.value = true
      }
    }
  } catch (err) {
    console.warn('Could not fetch system context:', err)
  }
}

watch(
  () => props.modelValue,
  (open) => {
    if (open) {
      fetchSystemContext()
    }
  },
  { immediate: true }
)

onMounted(() => {
  fetchSystemContext()
})

async function createRoom() {
  if (!nickname.value.trim() || isCreating.value) return
  isCreating.value = true
  try {
    const res = await fetch(`${API_BASE}/party/create`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        nickname: nickname.value.trim(),
        animeId: props.animeId,
        episodeId: props.episodeId,
      }),
    })
    if (!res.ok) throw new Error(await res.text())
    const data = (await res.json()) as CreateRoomResponse
    roomInfo.value = data

    // Connect as host
    partyClient.connect(data.roomId, nickname.value.trim(), data.hostPeerId)
    emit('joined', data.roomId, data.hostPeerId)

    if (data.tunnelRunning && data.tunnelLink) {
      tunnelUrl.value = data.tunnelLink.replace(`/?party=${data.roomId}`, '')
    }
    if (systemCtx.value?.cloudflaredStatus === 'ready') {
      cloudflaredInstalled.value = true
    }
  } catch (err) {
    console.error('Failed to create party room:', err)
  } finally {
    isCreating.value = false
  }
}

async function installCloudflared() {
  isInstalling.value = true
  installProgress.value = 0
  try {
    const res = await fetch(`${API_BASE}/party/tunnel/install`, { method: 'POST' })
    if (!res.ok || !res.body) throw new Error('Install failed')
    const reader = res.body.getReader()
    const decoder = new TextDecoder()
    let buf = ''
    while (true) {
      const { done, value } = await reader.read()
      if (done) break
      buf += decoder.decode(value, { stream: true })
      const lines = buf.split('\n')
      buf = lines.pop() ?? ''
      for (const line of lines) {
        if (line.startsWith('data: ')) {
          const data = JSON.parse(line.slice(6)) as { type: string; percent?: number }
          if (data.type === 'progress' && data.percent !== undefined) {
            installProgress.value = data.percent
          } else if (data.type === 'done') {
            cloudflaredInstalled.value = true
            if (systemCtx.value) systemCtx.value.cloudflaredStatus = 'ready'
          }
        }
      }
    }
  } catch (err) {
    console.error('cloudflared install error:', err)
  } finally {
    isInstalling.value = false
  }
}

async function startTunnel() {
  isTunnelStarting.value = true
  try {
    const res = await fetch(`${API_BASE}/party/tunnel/start`, { method: 'POST' })
    const data = (await res.json()) as { ok: boolean; tunnelUrl?: string }
    if (data.ok && data.tunnelUrl) tunnelUrl.value = data.tunnelUrl
  } catch {
    /* ignore */
  } finally {
    isTunnelStarting.value = false
  }
}

async function stopTunnel() {
  await fetch(`${API_BASE}/party/tunnel/stop`, { method: 'POST' })
  tunnelUrl.value = null
}

/**
 * Robust clipboard copy supporting modern navigator.clipboard and execCommand fallback
 */
async function copyText(text: string, key?: string) {
  const id = key || text
  let copiedOk = false

  try {
    if (navigator.clipboard && typeof navigator.clipboard.writeText === 'function') {
      await navigator.clipboard.writeText(text)
      copiedOk = true
    }
  } catch (err) {
    console.warn('navigator.clipboard writeText failed, using fallback:', err)
  }

  if (!copiedOk) {
    try {
      const textArea = document.createElement('textarea')
      textArea.value = text
      textArea.setAttribute('readonly', '')
      textArea.style.position = 'fixed'
      textArea.style.left = '-9999px'
      textArea.style.top = '-9999px'
      document.body.appendChild(textArea)
      textArea.focus()
      textArea.select()
      textArea.setSelectionRange(0, 99999)
      copiedOk = document.execCommand('copy')
      document.body.removeChild(textArea)
    } catch (fallbackErr) {
      console.error('execCommand copy failed:', fallbackErr)
    }
  }

  copied.value = id
  setTimeout(() => {
    if (copied.value === id) copied.value = null
  }, 2200)
}
</script>

<style scoped>
.party-dialog-enter-active,
.party-dialog-leave-active {
  transition: opacity 0.25s cubic-bezier(0.2, 0, 0, 1);
}
.party-dialog-enter-active > div:last-child,
.party-dialog-leave-active > div:last-child {
  transition: transform 0.3s cubic-bezier(0.05, 0.7, 0.1, 1), opacity 0.25s;
}
.party-dialog-enter-from,
.party-dialog-leave-to {
  opacity: 0;
}
.party-dialog-enter-from > div:last-child,
.party-dialog-leave-to > div:last-child {
  transform: scale(0.95) translateY(12px);
  opacity: 0;
}
</style>
