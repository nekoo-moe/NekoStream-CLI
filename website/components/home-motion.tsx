"use client";

import { useRef, type ReactNode } from "react";
import { useGSAP } from "@gsap/react";
import { gsap } from "gsap";
import { ScrollTrigger } from "gsap/ScrollTrigger";

gsap.registerPlugin(useGSAP, ScrollTrigger);

export function HomeMotion({ children }: { children: ReactNode }) {
  const container = useRef<HTMLDivElement>(null);

  useGSAP(
    () => {
      const motion = gsap.matchMedia(container.current ?? undefined);
      motion.add("(prefers-reduced-motion: no-preference)", () => {
        const intro = gsap.timeline({
          defaults: { ease: "power3.out" },
        });

        intro
          .from("[data-home-motion='logo-line']", {
            autoAlpha: 0,
            y: 10,
            duration: 0.4,
            stagger: 0.08,
          })
          .from(
            "[data-home-motion='hero-title']",
            {
              clipPath: "inset(0 100% 0 0)",
              filter: "blur(9px)",
              y: 12,
              duration: 0.82,
              ease: "power2.out",
            },
            "-=0.12",
          )
          .from(
            "[data-home-motion='hero-description']",
            { y: 14, duration: 0.5 },
            "-=0.25",
          )
          .from(
            "[data-home-motion='hero-action']",
            { y: 10, duration: 0.42, stagger: 0.08 },
            "-=0.18",
          )
          .from(
            "[data-home-motion='platform']",
            { y: 6, duration: 0.32 },
            "-=0.12",
          )
          .from(
            "[data-home-motion='install']",
            { y: 18, duration: 0.5 },
            "-=0.02",
          );

        gsap.from("[data-home-motion='guide-heading']", {
          y: 14,
          duration: 0.45,
          ease: "power2.out",
          scrollTrigger: {
            trigger: "[data-home-motion='guide-section']",
            start: "top 88%",
            once: true,
          },
        });

        gsap.from("[data-home-motion='guide-card']", {
          y: 16,
          duration: 0.48,
          stagger: 0.08,
          ease: "power2.out",
          scrollTrigger: {
            trigger: "[data-home-motion='guide-grid']",
            start: "top 90%",
            once: true,
          },
        });

        gsap.from("[data-home-motion='footer']", {
          y: 10,
          duration: 0.38,
          ease: "power2.out",
          scrollTrigger: {
            trigger: "[data-home-motion='footer']",
            start: "top 98%",
            once: true,
          },
        });
      });

      return () => motion.revert();
    },
    { scope: container },
  );

  return (
    <div className="home-page" ref={container}>
      {children}
    </div>
  );
}
