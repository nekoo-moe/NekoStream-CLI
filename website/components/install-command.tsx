"use client";

import { Check, Copy, Terminal } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import type { Locale } from "@/lib/i18n";

const commands = {
  linux:
    "curl -fsSL https://github.com/nekoo-moe/NekoStream-CLI/releases/latest/download/install.sh | sh",
  windows:
    "irm https://github.com/nekoo-moe/NekoStream-CLI/releases/latest/download/install.ps1 | iex",
};

export function InstallCommand({ locale }: { locale: Locale }) {
  const [platform, setPlatform] = useState<"linux" | "windows">("linux");
  const [copyState, setCopyState] = useState<"idle" | "copied" | "error">(
    "idle",
  );
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const vi = locale === "vi";
  useEffect(
    () => () => {
      if (timer.current) clearTimeout(timer.current);
    },
    [],
  );
  async function copy() {
    try {
      await navigator.clipboard.writeText(commands[platform]);
      setCopyState("copied");
    } catch {
      setCopyState("error");
    }
    if (timer.current) clearTimeout(timer.current);
    timer.current = setTimeout(() => setCopyState("idle"), 2400);
  }
  return (
    <section
      className="install-command"
      aria-label={vi ? "Cài nhanh" : "Quick installation"}
    >
      <div
        className="install-tabs"
        role="tablist"
        aria-label={vi ? "Hệ điều hành" : "Operating system"}
      >
        {(["linux", "windows"] as const).map((key) => (
          <button
            id={`tab-${key}`}
            role="tab"
            aria-selected={platform === key}
            aria-controls={`install-${key}`}
            tabIndex={platform === key ? 0 : -1}
            key={key}
            onClick={() => {
              setPlatform(key);
              setCopyState("idle");
            }}
            onKeyDown={(event) => {
              if (
                ["ArrowLeft", "ArrowRight", "Home", "End"].includes(event.key)
              ) {
                event.preventDefault();
                const next =
                  event.key === "Home"
                    ? "linux"
                    : event.key === "End"
                      ? "windows"
                      : key === "linux"
                        ? "windows"
                        : "linux";
                setPlatform(next);
                document.getElementById(`tab-${next}`)?.focus();
              }
            }}
          >
            {key === "linux" ? "Linux" : "Windows"}
          </button>
        ))}
        <span>{vi ? "CÀI BẰNG MỘT LỆNH" : "ONE-LINE INSTALL"}</span>
      </div>
      {(["linux", "windows"] as const).map((key) => (
        <div
          key={key}
          className="install-code"
          role="tabpanel"
          id={`install-${key}`}
          aria-labelledby={`tab-${key}`}
          hidden={platform !== key}
        >
          <Terminal size={15} aria-hidden="true" />
          <code>{commands[key]}</code>
          <button
            className="copy-install"
            onClick={copy}
            aria-label={vi ? "Sao chép lệnh cài đặt" : "Copy install command"}
          >
            {copyState === "copied" ? <Check size={16} /> : <Copy size={16} />}
          </button>
        </div>
      ))}
      <p className="copy-status" role="status">
        {copyState === "copied"
          ? vi
            ? "Đã sao chép lệnh."
            : "Command copied."
          : copyState === "error"
            ? vi
              ? "Chọn và sao chép lệnh ở trên."
              : "Select and copy the command above."
            : "\u00a0"}
      </p>
    </section>
  );
}
