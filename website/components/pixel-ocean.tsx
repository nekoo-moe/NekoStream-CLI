"use client";

import { Pause, Play } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import type { Locale } from "@/lib/i18n";
import styles from "./pixel-ocean.module.css";

/** A deterministic, monochrome ocean drawn as small, flowing square pixels. */
export function PixelOcean({ locale }: { locale: Locale }) {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const timeRef = useRef(0);
  const [paused, setPaused] = useState(false);
  const [reducedMotion, setReducedMotion] = useState(false);
  const vi = locale === "vi";

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const context = canvas.getContext("2d", { alpha: true });
    if (!context) return;

    const media = window.matchMedia("(prefers-reduced-motion: reduce)");
    let width = 0;
    let height = 0;
    let dark = document.documentElement.classList.contains("dark");
    let visible = true;
    let frame = 0;
    let lastFrame = 0;

    function draw() {
      if (!context || !canvas || !width || !height) return;
      context.clearRect(0, 0, width, height);
      const time = timeRef.current;
      const columns = width < 600 ? 66 : 104;
      const rows = width < 600 ? 15 : 19;

      // Two broad folded ribbons leave breathing room around the terminal.
      // Every point shares its neighbours' phase: light travels along each
      // crest in coherent bands instead of making individual pixels twinkle.
      for (let ribbon = 0; ribbon < 2; ribbon++) {
        for (let row = 0; row < rows; row++) {
          const depth = row / (rows - 1);
          const spread = (depth - 0.5) * (ribbon ? 0.18 : 0.14);
          const size = 1.5 + depth * 1.3 + ribbon * 0.35;

          for (let column = 0; column < columns; column++) {
            const u = column / (columns - 1);
            const x = (u * 1.12 - 0.06) * width;
            const phase = u * 7 - time * 0.22 - (ribbon ? 0.6 : 0.9);
            const fold = Math.sin(phase + spread * 2.2);
            const ripple = Math.sin(u * 15 - depth * 1.3 + time * 0.15);
            const y =
              height *
              ((ribbon ? 1.01 : 0.32) -
                u * (ribbon ? 0.07 : 0.14) +
                fold * (ribbon ? 0.19 : 0.16) +
                ripple * 0.016 +
                spread);

            // Left-hand type stays quiet; the crest and trough retain enough
            // contrast to read as a sea of pixels on both tonal surfaces.
            const copyFade = 0.035 + smoothstep(0.32, 0.72, u) * 0.965;
            const edgeFade =
              smoothstep(0, 0.12, u) * (1 - smoothstep(0.95, 1, u));
            const verticalFade =
              smoothstep(-0.05, 0.08, y / height) *
              (1 - smoothstep(0.88, 1.06, y / height));
            const ribbonEdge = Math.sin(Math.PI * depth) * 0.7 + 0.3;
            const band =
              (Math.sin(u * 10.5 + depth * 3.1 - time * 0.55 + ribbon) + 1) / 2;
            const luminance = dark ? 75 + band * 180 : 150 - band * 135;
            const alpha =
              (0.25 + band * 0.65) *
              copyFade *
              edgeFade *
              verticalFade *
              ribbonEdge;
            context.fillStyle = `rgba(${luminance},${luminance},${luminance},${alpha})`;
            context.fillRect(x, y, size, size);
          }
        }
      }
    }

    function tick(now: number) {
      frame = 0;
      if (paused || media.matches || !visible || document.hidden) return;
      if (now - lastFrame >= 1000 / 30) {
        if (lastFrame)
          timeRef.current += Math.min((now - lastFrame) / 1000, 0.1);
        lastFrame = now;
        draw();
      }
      frame = requestAnimationFrame(tick);
    }

    function synchronize() {
      cancelAnimationFrame(frame);
      frame = 0;
      lastFrame = 0;
      draw();
      if (!paused && !media.matches && visible && !document.hidden) {
        frame = requestAnimationFrame(tick);
      }
    }

    function resize() {
      if (!canvas) return;
      const bounds = canvas.getBoundingClientRect();
      width = bounds.width;
      height = bounds.height;
      const ratio = Math.min(window.devicePixelRatio || 1, 2);
      canvas.width = Math.round(width * ratio);
      canvas.height = Math.round(height * ratio);
      context?.setTransform(ratio, 0, 0, ratio, 0, 0);
      synchronize();
    }

    function motionChanged() {
      setReducedMotion(media.matches);
      synchronize();
    }

    const resizeObserver = new ResizeObserver(resize);
    resizeObserver.observe(canvas);
    const intersectionObserver = new IntersectionObserver(([entry]) => {
      visible = entry.isIntersecting;
      synchronize();
    });
    intersectionObserver.observe(canvas);
    const themeObserver = new MutationObserver(() => {
      dark = document.documentElement.classList.contains("dark");
      draw();
    });
    themeObserver.observe(document.documentElement, {
      attributes: true,
      attributeFilter: ["class"],
    });
    media.addEventListener("change", motionChanged);
    document.addEventListener("visibilitychange", synchronize);
    motionChanged();
    resize();

    return () => {
      cancelAnimationFrame(frame);
      resizeObserver.disconnect();
      intersectionObserver.disconnect();
      themeObserver.disconnect();
      media.removeEventListener("change", motionChanged);
      document.removeEventListener("visibilitychange", synchronize);
    };
  }, [paused]);

  const label = paused
    ? vi
      ? "Tiếp tục chuyển động nền"
      : "Resume background motion"
    : vi
      ? "Tạm dừng chuyển động nền"
      : "Pause background motion";

  return (
    <div className={styles.ocean}>
      <canvas ref={canvasRef} className={styles.canvas} aria-hidden="true" />
      {!reducedMotion && (
        <button
          className={styles.motionToggle}
          type="button"
          aria-label={label}
          title={label}
          onClick={() => setPaused(!paused)}
        >
          {paused ? <Play size={12} /> : <Pause size={12} />}
          <span>{vi ? "Chuyển động" : "Motion"}</span>
        </button>
      )}
    </div>
  );
}

function smoothstep(start: number, end: number, value: number) {
  const x = Math.max(0, Math.min(1, (value - start) / (end - start)));
  return x * x * (3 - 2 * x);
}
