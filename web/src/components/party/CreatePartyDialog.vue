<template>
  <!-- Create Party Dialog -->
  <Teleport to="body">
    <Transition name="party-dialog">
      <div
        v-if="modelValue"
        class="fixed inset-0 z-[200] flex items-center justify-center p-4"
        @click.self="$emit('update:modelValue', false)"
      >
        <!-- Scrim -->
        <div class="absolute inset-0 bg-black/60 backdrop-blur-sm" />

        <!-- Dialog surface -->
        <div
          class="relative w-full max-w-md bg-md-surface-container-high rounded-[28px] shadow-2xl overflow-hidden"
          role="dialog"
          aria-modal="true"
          aria-label="Tạo phòng Watch Party"
        >
          <!-- Header -->
          <div class="flex items-center gap-3 px-6 pt-6 pb-4">
            <span class="material-symbols-rounded text-md-primary text-3xl">groups</span>
            <div>
              <h2 class="text-title-large text-md-on-surface font-semibold">Xem chung</h2>
              <p class="text-body-small text-md-on-surface-variant">Mời bạn bè xem anime cùng bạn</p>
            </div>
            <button
              class="ml-auto touch-target rounded-full hover:bg-md-on-surface/8 transition-colors p-2"
              @click="$emit('update:modelValue', false)"
            >
              <span class="material-symbols-rounded text-md-on-surface-variant">close</span>
            </button>
          </div>

          <div class="px-6 pb-6 space-y-5">
            <!-- Nickname input -->
            <div>
              <label class="text-label-medium text-md-on-surface-variant mb-1 block">Tên hiển thị của bạn</label>
              <input
                v-model="nickname"
                type="text"
                maxlength="20"
                placeholder="Nhập tên..."
                class="w-full bg-md-surface-container rounded-2xl px-4 py-3 text-body-large text-md-on-surface outline-none border border-md-outline-variant focus:border-md-primary transition-colors"
              />
            </div>

            <!-- Create button -->
            <button
              :disabled="!nickname.trim() || isCreating"
              class="w-full flex items-center justify-center gap-2 bg-md-primary text-md-on-primary rounded-full py-3 font-semibold text-label-large disabled:opacity-40 hover:bg-md-primary/90 active:scale-[.98] transition-all"
              @click="createRoom"
            >
              <span class="material-symbols-rounded text-lg">add</span>
              {{ isCreating ? 'Đang tạo phòng...' : 'Tạo phòng mới' }}
            </button>

            <!-- Room info (after created) -->
            <template v-if="roomInfo">
              <!-- Room code -->
              <div class="bg-md-surface-container rounded-2xl p-4 space-y-3">
                <div class="flex items-center justify-between">
                  <span class="text-label-medium text-md-on-surface-variant">Mã phòng</span>
                  <button
                    class="flex items-center gap-1 text-md-primary text-label-medium hover:underline"
                    @click="copyText(roomInfo!.roomId)"
                  >
                    <span class="material-symbols-rounded text-base">content_copy</span>
                    {{ copied === 'code' ? 'Đã sao chép!' : 'Sao chép' }}
                  </button>
                </div>
                <div class="text-display-small font-bold text-md-primary tracking-widest text-center">
                  {{ roomInfo.roomId }}
                </div>
              </div>

              <!-- LAN links -->
              <div class="space-y-2">
                <p class="text-label-medium text-md-on-surface-variant flex items-center gap-1">
                  <span class="material-symbols-rounded text-base">wifi</span>
                  Cùng mạng Wi-Fi (nhanh nhất)
                </p>
                <div
                  v-for="link in displayLanLinks"
                  :key="link"
                  class="flex items-center justify-between bg-md-surface-container rounded-xl px-3 py-2"
                >
                  <span class="text-body-small text-md-on-surface font-mono truncate mr-2">{{ link }}</span>
                  <button
                    class="shrink-0 text-md-primary"
                    @click="copyText(link)"
                  >
                    <span class="material-symbols-rounded text-base">content_copy</span>
                  </button>
                </div>
              </div>

              <!-- QR Code (LAN) -->
              <div class="flex justify-center">
                <div class="bg-white p-3 rounded-2xl">
                  <img
                    :src="qrUrl"
                    alt="QR Code"
                    width="160"
                    height="160"
                    class="rounded-lg"
                    @error="qrError = true"
                  />
                </div>
              </div>
              <p class="text-body-small text-md-on-surface-variant text-center -mt-2">
                Quét QR bằng điện thoại để vào nhanh
              </p>

              <!-- Internet tunnel section -->
              <div class="border border-md-outline-variant rounded-2xl p-4 space-y-3">
                <div class="flex items-center justify-between">
                  <div>
                    <p class="text-label-large text-md-on-surface font-medium flex items-center gap-1">
                      <span class="material-symbols-rounded text-base text-md-tertiary">public</span>
                      Link Internet (4G/5G, khác mạng)
                    </p>
                    <p class="text-body-small text-md-on-surface-variant mt-0.5">
                      Dùng Cloudflare Quick Tunnel — miễn phí, không cần tài khoản
                    </p>
                  </div>
                </div>

                <!-- Desktop: cloudflared flow -->
                <template v-if="canUseInternetTunnel">
                  <!-- Not installed → install prompt -->
                  <template v-if="systemCtx.cloudflaredStatus === 'not_installed' && !cloudflaredInstalled">
                    <div class="bg-md-secondary-container/40 rounded-xl p-3 space-y-2">
                      <p class="text-body-small text-md-on-surface-variant">
                        Cần tải <strong>cloudflared</strong> (~14 MB) để tạo link Internet
                      </p>
                      <button
                        :disabled="isInstalling"
                        class="w-full flex items-center justify-center gap-2 bg-md-secondary-container text-md-on-secondary-container rounded-full py-2.5 text-label-medium font-medium disabled:opacity-50 hover:brightness-105 active:scale-[.98] transition-all"
                        @click="installCloudflared"
                      >
                        <span class="material-symbols-rounded text-base">download</span>
                        {{ isInstalling ? 'Đang tải...' : 'Tải về & Cài đặt' }}
                      </button>
                      <!-- Progress bar -->
                      <div v-if="isInstalling" class="space-y-1">
                        <div class="h-1 bg-md-surface-variant rounded-full overflow-hidden">
                          <div
                            class="h-full bg-md-primary rounded-full transition-all duration-300"
                            :style="{ width: installProgress + '%' }"
                          />
                        </div>
                        <p class="text-body-small text-md-on-surface-variant text-right">{{ installProgress }}%</p>
                      </div>
                    </div>
                  </template>

                  <!-- Installed → start tunnel button -->
                  <template v-else-if="!tunnelUrl">
                    <button
                      :disabled="isTunnelStarting"
                      class="w-full flex items-center justify-center gap-2 bg-md-tertiary-container text-md-on-tertiary-container rounded-full py-2.5 text-label-medium font-medium disabled:opacity-50 hover:brightness-105 active:scale-[.98] transition-all"
                      @click="startTunnel"
                    >
                      <span class="material-symbols-rounded text-base">{{ isTunnelStarting ? 'sync' : 'rocket_launch' }}</span>
                      {{ isTunnelStarting ? 'Đang kết nối Cloudflare...' : 'Bật link Internet' }}
                    </button>
                  </template>

                  <!-- Tunnel active → show URL -->
                  <template v-else>
                    <div class="space-y-2">
                      <div class="flex items-center justify-between bg-md-tertiary-container/40 rounded-xl px-3 py-2">
                        <span class="text-body-small text-md-on-surface font-mono truncate mr-2">{{ tunnelLink }}</span>
                        <button class="shrink-0 text-md-tertiary" @click="copyText(tunnelLink!)">
                          <span class="material-symbols-rounded text-base">content_copy</span>
                        </button>
                      </div>
                      <div class="flex justify-center">
                        <div class="bg-white p-2 rounded-xl">
                          <img :src="tunnelQrUrl" alt="Tunnel QR" width="128" height="128" class="rounded" />
                        </div>
                      </div>
                      <button
                        class="w-full text-label-small text-md-error hover:underline"
                        @click="stopTunnel"
                      >
                        Tắt link Internet
                      </button>
                    </div>
                  </template>
                </template>

                <!-- Not desktop → info message -->
                <template v-else>
                  <p class="text-body-small text-md-on-surface-variant italic">
                    Tính năng Internet Link chỉ khả dụng trên <strong>Desktop app</strong>.
                  </p>
                </template>
              </div>
            </template>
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
  displayLanLinks.value[1] ?? displayLanLinks.value[0] ?? ''
)

const qrUrl = computed(() => {
  if (!primaryShareLink.value || qrError.value) return ''
  return `https://api.qrserver.com/v1/create-qr-code/?size=160x160&data=${encodeURIComponent(primaryShareLink.value)}`
})

const tunnelLink = computed(() =>
  tunnelUrl.value && roomInfo.value
    ? `${tunnelUrl.value}/?party=${roomInfo.value.roomId}`
    : null
)

const tunnelQrUrl = computed(() =>
  tunnelLink.value
    ? `https://api.qrserver.com/v1/create-qr-code/?size=128x128&data=${encodeURIComponent(tunnelLink.value)}`
    : ''
)

const canUseInternetTunnel = computed(() => {
  if (!systemCtx.value) return true
  return systemCtx.value.isDesktop !== false
})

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
    const data = await res.json() as CreateRoomResponse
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
    const data = await res.json() as { ok: boolean; tunnelUrl?: string }
    if (data.ok && data.tunnelUrl) tunnelUrl.value = data.tunnelUrl
  } catch { /* ignore */ } finally {
    isTunnelStarting.value = false
  }
}

async function stopTunnel() {
  await fetch(`${API_BASE}/party/tunnel/stop`, { method: 'POST' })
  tunnelUrl.value = null
}

async function copyText(text: string) {
  try {
    await navigator.clipboard.writeText(text)
    copied.value = text
    setTimeout(() => { copied.value = null }, 2000)
  } catch { /* ignore */ }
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
  transform: scale(0.9) translateY(12px);
  opacity: 0;
}

.touch-target {
  min-width: 44px;
  min-height: 44px;
  display: flex;
  align-items: center;
  justify-content: center;
}
</style>

