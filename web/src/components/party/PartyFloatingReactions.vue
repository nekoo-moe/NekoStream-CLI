<template>
  <div class="pointer-events-none absolute inset-0 z-40 overflow-hidden">
    <!-- Danmaku Canvas / Overlay -->
    <div class="absolute inset-0 select-none">
      <div
        v-for="item in activeDanmaku"
        :key="item.id"
        class="danmaku-item absolute whitespace-nowrap font-bold text-lg md:text-xl drop-shadow-[0_2px_4px_rgba(0,0,0,0.8)]"
        :style="{
          top: item.top + '%',
          color: item.color,
          animationDuration: item.duration + 's'
        }"
      >
        <span class="opacity-80 text-xs mr-1 bg-black/40 px-1 py-0.5 rounded text-white">{{ item.nickname }}</span>
        {{ item.text }}
      </div>
    </div>

    <!-- Floating Reactions Animation Container -->
    <div class="absolute bottom-20 right-6 w-24 h-64 pointer-events-none">
      <div
        v-for="item in activeReactions"
        :key="item.id"
        class="floating-reaction absolute bottom-0 text-3xl select-none"
        :style="{
          left: item.x + '%',
          animationDuration: item.duration + 's'
        }"
      >
        {{ item.emoji }}
      </div>
    </div>

    <!-- Emoji Reaction Bar (Interactive) -->
    <div
      v-if="showReactionsBar"
      class="pointer-events-auto absolute bottom-4 right-4 flex items-center gap-1.5 p-1.5 rounded-full bg-md-surface-container-highest/90 backdrop-blur border border-md-outline-variant/60 shadow-lg"
    >
      <button
        v-for="emoji in reactionOptions"
        :key="emoji"
        type="button"
        class="w-10 h-10 flex items-center justify-center rounded-full hover:bg-md-on-surface/10 active:scale-125 transition-all text-xl"
        :title="'Thả cảm xúc ' + emoji"
        @click="sendReaction(emoji)"
      >
        {{ emoji }}
      </button>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref } from 'vue'
import type { DanmakuItem, ReactionItem } from '@/types/party'
import { partyClient } from '@/lib/party-client'

defineProps<{
  showReactionsBar?: boolean
}>()

const reactionOptions = ['❤️', '😂', '🔥', '😭', '😮']

interface RenderDanmaku extends DanmakuItem {
  top: number
  duration: number
}

interface RenderReaction extends ReactionItem {
  duration: number
}

const activeDanmaku = ref<RenderDanmaku[]>([])
const activeReactions = ref<RenderReaction[]>([])

function sendReaction(emoji: string) {
  partyClient.sendReaction(emoji)
}

// Add Danmaku item with randomized track height
function triggerDanmaku(item: DanmakuItem) {
  const top = Math.floor(Math.random() * 60) + 10 // 10% - 70% height
  const duration = Math.floor(Math.random() * 3) + 6 // 6s - 8s
  const renderItem: RenderDanmaku = {
    ...item,
    top,
    duration,
  }
  activeDanmaku.value.push(renderItem)

  setTimeout(() => {
    activeDanmaku.value = activeDanmaku.value.filter((d) => d.id !== item.id)
  }, duration * 1000)
}

// Add floating emoji
function triggerReaction(item: ReactionItem) {
  const duration = 2.5
  const renderItem: RenderReaction = {
    ...item,
    duration,
  }
  activeReactions.value.push(renderItem)

  setTimeout(() => {
    activeReactions.value = activeReactions.value.filter((r) => r.id !== item.id)
  }, duration * 1000)
}

defineExpose({
  triggerDanmaku,
  triggerReaction,
})
</script>

<style scoped>
@keyframes danmaku-slide {
  from {
    transform: translateX(100vw);
  }
  to {
    transform: translateX(-100%);
  }
}

.danmaku-item {
  right: 0;
  animation-name: danmaku-slide;
  animation-timing-function: linear;
  animation-fill-mode: forwards;
}

@keyframes float-up {
  0% {
    transform: translateY(0) scale(0.6);
    opacity: 1;
  }
  50% {
    transform: translateY(-100px) scale(1.2);
    opacity: 0.9;
  }
  100% {
    transform: translateY(-220px) scale(1);
    opacity: 0;
  }
}

.floating-reaction {
  animation-name: float-up;
  animation-timing-function: ease-out;
  animation-fill-mode: forwards;
}
</style>
