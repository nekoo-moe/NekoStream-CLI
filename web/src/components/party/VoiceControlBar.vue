<template>
  <div
    class="flex items-center gap-2 px-3 py-1.5 rounded-full bg-md-surface-container-highest/95 backdrop-blur border border-md-outline-variant/60 shadow-lg text-md-on-surface"
  >
    <!-- Voice Connection Status -->
    <div class="flex items-center gap-2 pr-2 border-r border-md-outline-variant/60">
      <span
        class="w-2.5 h-2.5 rounded-full transition-colors"
        :class="voiceConnected ? 'bg-md-tertiary animate-pulse' : 'bg-md-on-surface-variant/40'"
        :title="voiceConnected ? 'Đã kết nối thoại' : 'Chưa kết nối thoại'"
      />
      <span class="text-label-small font-medium text-md-on-surface-variant">
        {{ voiceConnected ? 'Voice P2P' : 'Chỉ Text' }}
      </span>
    </div>

    <!-- Active Speakers Mini-Avatars -->
    <div v-if="speakingMembers.length > 0" class="flex items-center -space-x-1.5 px-1">
      <div
        v-for="speaker in speakingMembers.slice(0, 3)"
        :key="speaker.peerId"
        class="w-6 h-6 rounded-full bg-md-tertiary text-md-on-tertiary flex items-center justify-center text-[10px] font-bold ring-2 ring-md-surface-container animate-pulse"
        :title="speaker.nickname + ' đang nói'"
      >
        {{ speaker.nickname.charAt(0).toUpperCase() }}
      </div>
    </div>

    <!-- Mic Toggle Button -->
    <button
      type="button"
      :disabled="!voiceConnected"
      class="w-9 h-9 flex items-center justify-center rounded-full transition-all"
      :class="isMuted
        ? 'bg-md-error/15 text-md-error hover:bg-md-error/25'
        : 'bg-md-primary/15 text-md-primary hover:bg-md-primary/25'"
      :title="isMuted ? 'Bật mic' : 'Tắt mic'"
      @click="toggleMic"
    >
      <span class="material-symbols-rounded text-lg">
        {{ isMuted ? 'mic_off' : 'mic' }}
      </span>
    </button>

    <!-- Deafen (Mute Audio Output) Button -->
    <button
      type="button"
      :disabled="!voiceConnected"
      class="w-9 h-9 flex items-center justify-center rounded-full transition-all"
      :class="isDeafened
        ? 'bg-md-error/15 text-md-error hover:bg-md-error/25'
        : 'text-md-on-surface-variant hover:bg-md-on-surface/10'"
      :title="isDeafened ? 'Bật âm thanh thoại' : 'Tắt âm thanh thoại'"
      @click="toggleDeafen"
    >
      <span class="material-symbols-rounded text-lg">
        {{ isDeafened ? 'volume_off' : 'volume_up' }}
      </span>
    </button>

    <!-- Side Sheet / Chat Toggle Button -->
    <button
      type="button"
      class="w-9 h-9 flex items-center justify-center rounded-full text-md-on-surface-variant hover:bg-md-on-surface/10 active:scale-95 transition-all relative"
      title="Mở trò chuyện"
      @click="$emit('toggleChat')"
    >
      <span class="material-symbols-rounded text-lg">chat</span>
      <span
        v-if="unreadCount > 0"
        class="absolute -top-0.5 -right-0.5 px-1 min-w-[16px] h-4 rounded-full bg-md-primary text-md-on-primary text-[10px] font-bold flex items-center justify-center"
      >
        {{ unreadCount > 9 ? '9+' : unreadCount }}
      </span>
    </button>
  </div>
</template>

<script setup lang="ts">
import { ref, computed } from 'vue'
import type { PartyMember } from '@/types/party'
import { voiceEngine } from '@/lib/webrtc-voice'

const props = defineProps<{
  members: PartyMember[]
  voiceConnected: boolean
  unreadCount?: number
}>()

defineEmits<{
  (e: 'toggleChat'): void
}>()

const isMuted = ref(false)
const isDeafened = ref(false)

const speakingMembers = computed(() => {
  return props.members.filter((m) => m.speaking)
})

function toggleMic() {
  isMuted.value = !isMuted.value
  voiceEngine.setMuted(isMuted.value)
}

function toggleDeafen() {
  isDeafened.value = !isDeafened.value
  voiceEngine.setDeafened(isDeafened.value)
}
</script>

