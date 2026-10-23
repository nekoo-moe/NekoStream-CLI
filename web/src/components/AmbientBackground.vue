<script setup lang="ts">
import { ref, onMounted, onUnmounted } from 'vue'

const pointerX = ref(0)
const pointerY = ref(0)

function handleMouseMove(e: MouseEvent) {
  const { innerWidth, innerHeight } = window
  pointerX.value = (e.clientX / innerWidth - 0.5) * 40
  pointerY.value = (e.clientY / innerHeight - 0.5) * 40
}

onMounted(() => {
  window.addEventListener('mousemove', handleMouseMove, { passive: true })
})

onUnmounted(() => {
  window.removeEventListener('mousemove', handleMouseMove)
})
</script>

<template>
  <div class="fixed inset-0 pointer-events-none -z-10 overflow-hidden bg-bg">
    <!-- Restrained ambient wash: two tonal blooms, barely there. Color stays
         on components; the canvas stays quiet. -->
    <div
      class="absolute -top-40 -left-24 w-[620px] h-[620px] rounded-full blur-[150px] opacity-[0.07] bg-accent transition-transform duration-700 ease-out"
      :style="{ transform: `translate3d(${pointerX * 0.8}px, ${pointerY * 0.8}px, 0)` }"
    />
    <div
      class="absolute bottom-0 right-0 w-[560px] h-[560px] rounded-full blur-[150px] opacity-[0.06] bg-violet transition-transform duration-700 ease-out"
      :style="{ transform: `translate3d(${pointerX * -0.6}px, ${pointerY * -0.6}px, 0)` }"
    />
  </div>
</template>

