import gsap from 'gsap'

// Custom expo-like easing as specified in DESIGN.md (hz.out)
export const EASE_OUT = 'power3.out'
export const EASE_IN_OUT = 'power3.inOut'

export function animateCardHover(element: HTMLElement, isHovering: boolean) {
  gsap.to(element, {
    scale: isHovering ? 1.06 : 1,
    y: isHovering ? -6 : 0,
    duration: 0.35,
    ease: EASE_OUT,
    boxShadow: isHovering
      ? '0 20px 30px -10px rgba(0, 0, 0, 0.7), 0 0 25px -5px rgba(255, 92, 147, 0.25)'
      : '0 4px 6px -1px rgba(0, 0, 0, 0.1)',
  })
}

export function animateFadeIn(element: HTMLElement | null, delay = 0) {
  if (!element) return
  gsap.fromTo(
    element,
    { opacity: 0, y: 16 },
    { opacity: 1, y: 0, duration: 0.5, delay, ease: EASE_OUT }
  )
}

export function animateRailSlide(container: HTMLElement, direction: 'left' | 'right') {
  const scrollAmount = container.clientWidth * 0.75
  const target = direction === 'left' ? container.scrollLeft - scrollAmount : container.scrollLeft + scrollAmount
  gsap.to(container, {
    scrollLeft: target,
    duration: 0.6,
    ease: EASE_OUT,
  })
}

export { gsap }

