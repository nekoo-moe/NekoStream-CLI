<template>
  <aside
    class="fixed top-0 left-0 z-50 h-full w-full sm:w-80 md:w-96 bg-md-surface-container-high border-r border-md-outline-variant flex flex-col shadow-2xl transition-[transform,visibility,opacity] duration-300 ease-in-out select-none"
    :class="[
      isOpen
        ? ['opacity-100 visible pointer-events-auto', dockOffset ? 'translate-x-0 md:translate-x-20' : 'translate-x-0']
        : '-translate-x-full opacity-0 invisible pointer-events-none'
    ]"
    aria-label="Thanh bên xem chung"
  >
    <!-- Top Bar -->
    <div class="h-16 px-4 flex items-center justify-between border-b border-md-outline-variant bg-md-surface-container">
      <div class="flex items-center gap-2">
        <span class="material-symbols-rounded text-md-primary">forum</span>
        <h3 class="text-title-medium font-semibold text-md-on-surface">Phòng xem chung</h3>
        <span class="px-2 py-0.5 rounded-full text-label-small font-medium bg-md-primary/10 text-md-primary">
          {{ members.length }}
        </span>
      </div>
      <button
        type="button"
        class="w-10 h-10 flex items-center justify-center rounded-full text-md-on-surface-variant hover:bg-md-on-surface/8 active:scale-95 transition-all"
        title="Đóng thanh bên"
        @click="$emit('close')"
      >
        <span class="material-symbols-rounded">close</span>
      </button>
    </div>

    <!-- Navigation Tabs -->
    <div class="flex border-b border-md-outline-variant bg-md-surface-container">
      <button
        v-for="tab in tabs"
        :key="tab.id"
        type="button"
        class="flex-1 py-3 px-2 text-center text-label-medium font-medium transition-colors relative"
        :class="activeTab === tab.id ? 'text-md-primary font-semibold' : 'text-md-on-surface-variant hover:text-md-on-surface'"
        @click="activeTab = tab.id"
      >
        {{ tab.label }}
        <span
          v-if="activeTab === tab.id"
          class="absolute bottom-0 left-0 right-0 h-0.5 bg-md-primary rounded-t"
        />
      </button>
    </div>

    <!-- Tab 1: Chat -->
    <div v-show="activeTab === 'chat'" class="flex-1 flex flex-col min-h-0">
      <!-- Message List -->
      <div ref="chatContainer" class="flex-1 overflow-y-auto p-4 space-y-3 touch-scroll">
        <div v-if="chatMessages.length === 0" class="h-full flex flex-col items-center justify-center text-center text-md-on-surface-variant/70 p-6">
          <span class="material-symbols-rounded text-4xl mb-2 opacity-50">chat_bubble_outline</span>
          <p class="text-body-medium">Chưa có tin nhắn nào</p>
          <p class="text-body-small">Hãy gửi tin nhắn đầu tiên để cùng trò chuyện!</p>
        </div>

        <div
          v-for="(msg, index) in chatMessages"
          :key="index"
          class="flex flex-col"
          :class="msg.isSelf ? 'items-end' : 'items-start'"
        >
          <div class="flex items-center gap-1.5 mb-1 px-1">
            <span class="text-label-small text-md-on-surface-variant font-medium">{{ msg.nickname }}</span>
            <button
              v-if="msg.videoTime > 0"
              type="button"
              class="inline-flex items-center gap-0.5 px-1.5 py-0.5 rounded text-[11px] font-mono bg-md-secondary-container text-md-on-secondary-container hover:brightness-110 transition-all"
              title="Tua đến mốc thời gian này"
              @click="$emit('seekTo', msg.videoTime)"
            >
              <span class="material-symbols-rounded text-xs">schedule</span>
              {{ formatTime(msg.videoTime) }}
            </button>
          </div>
          <div
            class="max-w-[85%] rounded-2xl px-3.5 py-2 text-body-medium break-words leading-relaxed"
            :class="msg.isSelf
              ? 'bg-md-primary text-md-on-primary rounded-br-xs'
              : 'bg-md-surface-container-highest text-md-on-surface rounded-bl-xs'"
          >
            {{ msg.text }}
          </div>
        </div>
      </div>

      <!-- Chat Input Area -->
      <form class="p-3 border-t border-md-outline-variant bg-md-surface-container flex flex-col gap-2" @submit.prevent="sendMessage">
        <div class="flex items-center justify-between text-label-small text-md-on-surface-variant px-1">
          <label class="flex items-center gap-1.5 cursor-pointer select-none">
            <input
              v-model="sendAsDanmaku"
              type="checkbox"
              class="w-3.5 h-3.5 accent-md-primary rounded"
            />
            <span>Bay trên màn hình (Danmaku)</span>
          </label>
        </div>
        <div class="flex items-center gap-2">
          <input
            v-model="inputMessage"
            type="text"
            maxlength="200"
            placeholder="Nhập tin nhắn..."
            class="flex-1 bg-md-surface-container-highest text-md-on-surface rounded-full px-4 py-2 text-body-medium outline-none border border-transparent focus:border-md-primary transition-colors"
          />
          <button
            type="submit"
            :disabled="!inputMessage.trim()"
            class="w-10 h-10 flex items-center justify-center rounded-full bg-md-primary text-md-on-primary disabled:opacity-40 hover:bg-md-primary/90 active:scale-95 transition-all shrink-0"
            title="Gửi"
          >
            <span class="material-symbols-rounded text-lg">send</span>
          </button>
        </div>
      </form>
    </div>

    <!-- Tab 2: Members -->
    <div v-show="activeTab === 'members'" class="flex-1 overflow-y-auto p-4 space-y-2 touch-scroll">
      <div
        v-for="member in members"
        :key="member.peerId"
        class="flex items-center justify-between p-3 rounded-2xl bg-md-surface-container hover:bg-md-surface-container-highest/60 transition-colors"
      >
        <div class="flex items-center gap-3 min-w-0">
          <!-- Avatar + Speaking Ring -->
          <div
            class="relative w-10 h-10 rounded-full flex items-center justify-center text-label-large font-bold shrink-0 transition-all"
            :class="[
              member.isHost ? 'bg-md-primary text-md-on-primary' : 'bg-md-secondary-container text-md-on-secondary-container',
              member.speaking ? 'ring-2 ring-md-tertiary ring-offset-2 ring-offset-md-surface-container animate-pulse' : ''
            ]"
          >
            {{ member.nickname.charAt(0).toUpperCase() }}
            <span
              v-if="member.speaking"
              class="absolute -top-0.5 -right-0.5 w-3 h-3 bg-md-tertiary rounded-full border-2 border-md-surface-container"
              title="Đang nói"
            />
          </div>

          <div class="min-w-0">
            <div class="flex items-center gap-1.5">
              <span class="text-body-medium font-medium text-md-on-surface truncate">{{ member.nickname }}</span>
              <span
                v-if="member.isHost"
                class="px-1.5 py-0.2 rounded text-[10px] font-semibold bg-md-primary/20 text-md-primary shrink-0"
              >
                HOST
              </span>
            </div>
            <p class="text-label-small text-md-on-surface-variant">
              {{ member.speaking ? 'Đang nói...' : (member.micMuted ? 'Đã tắt mic' : 'Đang nghe') }}
            </p>
          </div>
        </div>

        <div class="flex items-center gap-1 shrink-0">
          <span
            class="material-symbols-rounded text-lg"
            :class="member.micMuted ? 'text-md-error' : (member.speaking ? 'text-md-tertiary' : 'text-md-on-surface-variant')"
          >
            {{ member.micMuted ? 'mic_off' : 'mic' }}
          </span>

          <!-- Host Kick Button -->
          <button
            v-if="isHost && !member.isHost"
            type="button"
            class="w-8 h-8 flex items-center justify-center rounded-full text-md-error hover:bg-md-error/10 active:scale-90 transition-all ml-1"
            title="Đá khỏi phòng"
            @click="kickMember(member.peerId)"
          >
            <span class="material-symbols-rounded text-base">person_remove</span>
          </button>
        </div>
      </div>
    </div>

    <!-- Tab 3: Settings -->
    <div v-show="activeTab === 'settings'" class="flex-1 overflow-y-auto p-4 space-y-4 touch-scroll">
      <div class="bg-md-surface-container rounded-2xl p-4 space-y-4">
        <h4 class="text-label-large font-semibold text-md-on-surface">Quyền điều khiển</h4>

        <label class="flex items-center justify-between gap-3 cursor-pointer select-none">
          <div>
            <p class="text-body-medium text-md-on-surface font-medium">Bạn bè cùng điều khiển</p>
            <p class="text-body-small text-md-on-surface-variant">Cho phép khách play, pause hoặc seek video</p>
          </div>
          <input
            type="checkbox"
            :disabled="!isHost"
            :checked="settings.allowPeerControl"
            class="w-5 h-5 accent-md-primary rounded"
            @change="togglePeerControl"
          />
        </label>

        <label class="flex items-center justify-between gap-3 cursor-pointer select-none border-t border-md-outline-variant/50 pt-3">
          <div>
            <p class="text-body-medium text-md-on-surface font-medium">Khóa phòng</p>
            <p class="text-body-small text-md-on-surface-variant">Không cho phép người mới tham gia</p>
          </div>
          <input
            type="checkbox"
            :disabled="!isHost"
            :checked="settings.locked"
            class="w-5 h-5 accent-md-primary rounded"
            @change="toggleRoomLock"
          />
        </label>
      </div>

      <!-- Room Action Buttons -->
      <div class="space-y-2">
        <button
          type="button"
          class="w-full flex items-center justify-center gap-2 py-3 rounded-full bg-md-surface-container-highest text-md-on-surface hover:bg-md-surface-container-highest/80 active:scale-98 transition-all text-label-large font-medium"
          @click="$emit('share')"
        >
          <span class="material-symbols-rounded text-lg">share</span>
          Chia sẻ liên kết mời
        </button>

        <button
          type="button"
          class="w-full flex items-center justify-center gap-2 py-3 rounded-full bg-md-error/10 text-md-error hover:bg-md-error/20 active:scale-98 transition-all text-label-large font-semibold"
          @click="$emit('leave')"
        >
          <span class="material-symbols-rounded text-lg">logout</span>
          {{ isHost ? 'Giải tán phòng' : 'Rời phòng' }}
        </button>
      </div>
    </div>
  </aside>
</template>

<script setup lang="ts">
import { ref, computed, watch, nextTick } from 'vue'
import type { PartyMember, ChatMessage, RoomSettings } from '@/types/party'
import { partyClient } from '@/lib/party-client'

const props = withDefaults(
  defineProps<{
    isOpen: boolean
    members: PartyMember[]
    chatMessages: ChatMessage[]
    settings: RoomSettings
    currentVideoTime: number
    dockOffset?: boolean
  }>(),
  {
    dockOffset: false,
  }
)

const emit = defineEmits<{
  (e: 'close'): void
  (e: 'seekTo', time: number): void
  (e: 'share'): void
  (e: 'leave'): void
}>()

const tabs = [
  { id: 'chat', label: 'Trò chuyện' },
  { id: 'members', label: 'Thành viên' },
  { id: 'settings', label: 'Cài đặt' },
] as const

type TabId = typeof tabs[number]['id']
const activeTab = ref<TabId>('chat')
const inputMessage = ref('')
const sendAsDanmaku = ref(true)
const chatContainer = ref<HTMLDivElement | null>(null)

const isHost = computed(() => partyClient.selfMember?.isHost ?? false)

function formatTime(seconds: number): string {
  const m = Math.floor(seconds / 60)
  const s = Math.floor(seconds % 60)
  return `${m}:${s < 10 ? '0' : ''}${s}`
}

function scrollToBottom() {
  nextTick(() => {
    if (chatContainer.value) {
      chatContainer.value.scrollTop = chatContainer.value.scrollHeight
    }
  })
}

watch(() => props.chatMessages.length, () => {
  if (activeTab.value === 'chat') {
    scrollToBottom()
  }
})

function sendMessage() {
  const text = inputMessage.value.trim()
  if (!text) return

  const videoTime = props.currentVideoTime || 0
  partyClient.sendChat(text, videoTime)

  if (sendAsDanmaku.value) {
    partyClient.sendDanmaku(text)
  }

  inputMessage.value = ''
  scrollToBottom()
}

function kickMember(peerId: string) {
  if (confirm('Bạn có chắc chắn muốn đá thành viên này khỏi phòng không?')) {
    partyClient.kickMember(peerId)
  }
}

function togglePeerControl(evt: Event) {
  const checked = (evt.target as HTMLInputElement).checked
  partyClient.sendSettingsUpdate({ allowPeerControl: checked })
}

function toggleRoomLock(evt: Event) {
  const checked = (evt.target as HTMLInputElement).checked
  partyClient.sendSettingsUpdate({ locked: checked })
}
</script>

