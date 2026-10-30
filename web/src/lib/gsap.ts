import gsap from 'gsap'
import { CustomEase } from 'gsap/CustomEase'

// Register CustomEase plugin unconditionally (safe in Node.js and browser)
gsap.registerPlugin(CustomEase)

// MD3 Canonical Easing Curves registered with CustomEase
export const MD3_EMPHASIZED = CustomEase.create('md3Emphasized', '0.2, 0.0, 0.0, 1.0')
export const MD3_EMPHASIZED_DECELERATE = CustomEase.create('md3EmphasizedDecelerate', '0.05, 0.7, 0.1, 1.0')
export const MD3_EMPHASIZED_ACCELERATE = CustomEase.create('md3EmphasizedAccelerate', '0.3, 0.0, 0.8, 0.15')
export const MD3_STANDARD = CustomEase.create('md3Standard', '0.2, 0.0, 0.0, 1.0')
export const MD3_STANDARD_DECELERATE = CustomEase.create('md3StandardDecelerate', '0.0, 0.0, 0.2, 1.0')
export const MD3_STANDARD_ACCELERATE = CustomEase.create('md3StandardAccelerate', '0.4, 0.0, 1.0, 1.0')

// Harmonized Easing Constants (MD3 aliases)
export const EASE_OUT = 'md3EmphasizedDecelerate'
export const EASE_IN_OUT = 'md3Emphasized'

/**
 * SSR-safe utility to check if the user prefers reduced motion.
 */
export function isReducedMotion(): boolean {
  if (typeof window === 'undefined' || typeof window.matchMedia !== 'function') return false
  return window.matchMedia('(prefers-reduced-motion: reduce)').matches
}

export function animateCardHover(element: HTMLElement, isHovering: boolean) {
  if (isReducedMotion()) {
    gsap.set(element, {
      scale: 1,
      y: 0,
      boxShadow: isHovering
        ? '0 20px 30px -10px rgba(0, 0, 0, 0.7), 0 0 25px -5px rgba(255, 92, 147, 0.25)'
        : '0 4px 6px -1px rgba(0, 0, 0, 0.1)',
    })
    return
  }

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
  if (isReducedMotion()) {
    gsap.set(element, { opacity: 1, y: 0 })
    return
  }

  gsap.fromTo(
    element,
    { opacity: 0, y: 16 },
    { opacity: 1, y: 0, duration: 0.5, delay, ease: EASE_OUT }
  )
}

export function animateRailSlide(container: HTMLElement, direction: 'left' | 'right') {
  const scrollAmount = container.clientWidth * 0.75
  const target = direction === 'left' ? container.scrollLeft - scrollAmount : container.scrollLeft + scrollAmount

  if (isReducedMotion()) {
    container.scrollLeft = target
    return
  }

  gsap.to(container, {
    scrollLeft: target,
    duration: 0.6,
    ease: EASE_OUT,
  })
}

export { gsap }
