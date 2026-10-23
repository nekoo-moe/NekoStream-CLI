import type { App, Directive } from 'vue'

/**
 * v-reveal — fade-slide-up an element the first time it scrolls into view.
 *
 * The element starts with `.reveal-hidden` and gains `.revealed` on first
 * intersection; the transition itself lives in style.css alongside the other
 * MD3 motion tokens. Users with reduced-motion are shown content immediately.
 */
export function createRevealDirective(): Directive<HTMLElement> {
  const reduced = typeof window !== 'undefined' && window.matchMedia('(prefers-reduced-motion: reduce)').matches

  const observer =
    typeof IntersectionObserver !== 'undefined'
      ? new IntersectionObserver(
          (entries) => {
            for (const entry of entries) {
              if (entry.isIntersecting) {
                entry.target.classList.add('revealed')
                observer.unobserve(entry.target)
              }
            }
          },
          { rootMargin: '0px 0px -8% 0px', threshold: 0.05 }
        )
      : null

  return {
    mounted(el) {
      if (!observer || reduced) return
      el.classList.add('reveal-hidden')
      observer.observe(el)
    },
    unmounted(el) {
      observer?.unobserve(el)
    },
  }
}

export function registerDirectives(app: App): void {
  app.directive('reveal', createRevealDirective())
}
