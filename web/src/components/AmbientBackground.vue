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
    <!-- Aurora gradient blobs -->
    <div
      class="absolute -top-32 -left-32 w-[650px] h-[650px] rounded-full blur-[140px] opacity-20 bg-accent transition-transform duration-700 ease-out"
      :style="{ transform: `translate3d(${pointerX * 0.8}px, ${pointerY * 0.8}px, 0)` }"
    />
    <div
      class="absolute top-1/4 -right-32 w-[550px] h-[550px] rounded-full blur-[130px] opacity-15 bg-violet transition-transform duration-700 ease-out"
      :style="{ transform: `translate3d(${pointerX * -0.6}px, ${pointerY * -0.6}px, 0)` }"
    />
    <div
      class="absolute bottom-10 left-1/3 w-[500px] h-[500px] rounded-full blur-[120px] opacity-15 bg-orange transition-transform duration-700 ease-out"
      :style="{ transform: `translate3d(${pointerX * 0.5}px, ${pointerY * 0.5}px, 0)` }"
    />
    <div
      class="absolute top-2/3 right-1/4 w-[400px] h-[400px] rounded-full blur-[110px] opacity-10 bg-sky transition-transform duration-700 ease-out"
      :style="{ transform: `translate3d(${pointerX * -0.4}px, ${pointerY * -0.4}px, 0)` }"
    />
  </div>
</template>

