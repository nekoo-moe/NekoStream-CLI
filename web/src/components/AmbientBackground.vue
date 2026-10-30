<script setup lang="ts">
import { ref, onMounted, onUnmounted } from 'vue'

const pointerX = ref(0)
const pointerY = ref(0)
const isReducedMotion = ref(false)

let rafId: number | null = null
let targetX = 0
let targetY = 0
let mediaQuery: MediaQueryList | null = null

function updateReducedMotion(e?: MediaQueryListEvent | MediaQueryList) {
  const matches = e ? e.matches : (mediaQuery ? mediaQuery.matches : false)
  isReducedMotion.value = matches
  if (matches) {
    if (rafId !== null) {
      cancelAnimationFrame(rafId)
      rafId = null
    }
    pointerX.value = 0
    pointerY.value = 0
  }
}

function handleMouseMove(e: MouseEvent) {
  if (isReducedMotion.value) return

  const { innerWidth, innerHeight } = window
  targetX = (e.clientX / innerWidth - 0.5) * 40
  targetY = (e.clientY / innerHeight - 0.5) * 40

  if (rafId === null) {
    rafId = requestAnimationFrame(() => {
      pointerX.value = targetX
      pointerY.value = targetY
      rafId = null
    })
  }
}

onMounted(() => {
  if (typeof window !== 'undefined' && typeof window.matchMedia === 'function') {
    mediaQuery = window.matchMedia('(prefers-reduced-motion: reduce)')
    updateReducedMotion(mediaQuery)
    mediaQuery.addEventListener('change', updateReducedMotion)
  }

  window.addEventListener('mousemove', handleMouseMove, { passive: true })
})

onUnmounted(() => {
  if (rafId !== null) {
    cancelAnimationFrame(rafId)
    rafId = null
  }
  window.removeEventListener('mousemove', handleMouseMove)
  if (mediaQuery) {
    mediaQuery.removeEventListener('change', updateReducedMotion)
  }
})
</script>

<template>
  <div class="fixed inset-0 pointer-events-none -z-10 overflow-hidden bg-bg">
    <!-- Restrained ambient wash: two tonal blooms, barely there. Color stays
         on components; the canvas stays quiet. -->
    <div
      class="ambient-orb absolute -top-40 -left-24 w-[620px] h-[620px] rounded-full blur-[150px] opacity-[0.07] bg-accent transition-transform duration-700 ease-out"
      :style="isReducedMotion ? undefined : { transform: `translate3d(${pointerX * 0.8}px, ${pointerY * 0.8}px, 0)` }"
    />
    <div
      class="ambient-orb absolute bottom-0 right-0 w-[560px] h-[560px] rounded-full blur-[150px] opacity-[0.06] bg-violet transition-transform duration-700 ease-out"
      :style="isReducedMotion ? undefined : { transform: `translate3d(${pointerX * -0.6}px, ${pointerY * -0.6}px, 0)` }"
    />
  </div>
</template>

<style scoped>
@media (prefers-reduced-motion: reduce) {
  .ambient-orb {
    transform: none !important;
    transition: none !important;
  }
}
</style>
