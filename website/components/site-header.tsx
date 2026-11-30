"use client";

import Link from "next/link";
import { usePathname } from "next/navigation";
import { useEffect, useState } from "react";
import { useTheme } from "next-themes";
import { useSearchContext } from "fumadocs-ui/contexts/search";
import {
  ArrowUpRight,
  Languages,
  Menu,
  Moon,
  Search,
  Sun,
  X,
} from "lucide-react";
import { BrandMark, GitHubMark } from "./brand";
import type { Locale } from "@/lib/i18n";

export function SiteHeader({ locale }: { locale: Locale }) {
  const pathname = usePathname();
  const { setOpenSearch } = useSearchContext();
  const { resolvedTheme, setTheme } = useTheme();
  const [menuOpen, setMenuOpen] = useState(false);
  const vi = locale === "vi";
  const alternate = pathname.replace(/^\/(en|vi)(?=\/|$)/, vi ? "/en" : "/vi");
  const links = [
    {
      href: `/${locale}/docs`,
      label: vi ? "Hướng dẫn" : "Guide",
      active:
        pathname.includes("/docs") && !pathname.endsWith("/cli-reference"),
    },
    {
      href: `/${locale}/docs/cli-reference`,
      label: vi ? "Tham chiếu" : "Reference",
      active: pathname.endsWith("/cli-reference"),
    },
    {
      href: "https://github.com/nekoo-moe/NekoStream-CLI/releases",
      label: vi ? "Phát hành" : "Releases",
      external: true,
    },
  ];
  useEffect(() => {
    setMenuOpen(false);
  }, [pathname]);

  return (
    <header className="site-header">
      <div className="header-inner">
        <Link
          className="brand"
          href={`/${locale}`}
          aria-label={vi ? "NekoStream — Trang chủ" : "NekoStream home"}
        >
          <BrandMark />
          <span>
            NekoStream<span className="brand-suffix"> / docs</span>
          </span>
        </Link>
        <button
          className="header-search"
          onClick={() => setOpenSearch(true)}
          aria-label={vi ? "Tìm tài liệu" : "Search documentation"}
        >
          <Search size={15} />
          <span>{vi ? "Tìm tài liệu..." : "Search documentation..."}</span>
          <kbd>Ctrl K</kbd>
        </button>
        <nav
          className="desktop-nav"
          aria-label={vi ? "Điều hướng chính" : "Main navigation"}
        >
          {links.map((link) => (
            <Link
              key={link.href}
              href={link.href}
              className={link.active ? "active" : ""}
              aria-current={link.active ? "page" : undefined}
              {...(link.external
                ? { target: "_blank", rel: "noreferrer" }
                : {})}
            >
              {link.label}
              {link.external && <ArrowUpRight size={12} />}
            </Link>
          ))}
        </nav>
        <div className="header-tools">
          <Link
            className="language-link"
            href={alternate}
            aria-label={vi ? "Switch to English" : "Chuyển sang tiếng Việt"}
          >
            <Languages size={16} />
            <span>{vi ? "VI" : "EN"}</span>
          </Link>
          <button
            className="icon-button theme-toggle"
            onClick={() =>
              setTheme(resolvedTheme === "dark" ? "light" : "dark")
            }
            aria-label={vi ? "Đổi giao diện" : "Toggle color theme"}
          >
            <Sun className="sun-icon" size={17} />
            <Moon className="moon-icon" size={17} />
          </button>
          <a
            className="icon-button github-link"
            href="https://github.com/nekoo-moe/NekoStream-CLI"
            target="_blank"
            rel="noreferrer"
            aria-label="NekoStream on GitHub"
          >
            <GitHubMark size={18} />
          </a>
          <button
            className="icon-button mobile-search"
            onClick={() => setOpenSearch(true)}
            aria-label={vi ? "Tìm tài liệu" : "Search documentation"}
          >
            <Search size={18} />
          </button>
          <button
            className="icon-button mobile-menu-toggle"
            aria-expanded={menuOpen}
            aria-controls="mobile-navigation"
            aria-label={vi ? "Mở menu" : "Toggle navigation"}
            onClick={() => setMenuOpen(!menuOpen)}
          >
            {menuOpen ? <X size={20} /> : <Menu size={20} />}
          </button>
        </div>
      </div>
      {menuOpen && (
        <nav
          className="mobile-navigation"
          id="mobile-navigation"
          aria-label={vi ? "Điều hướng di động" : "Mobile navigation"}
        >
          {links.map((link) => (
            <Link
              href={link.href}
              key={link.href}
              aria-current={link.active ? "page" : undefined}
              {...(link.external
                ? { target: "_blank", rel: "noreferrer" }
                : {})}
              onClick={() => setMenuOpen(false)}
            >
              {link.label}
              {link.external && <ArrowUpRight size={14} />}
            </Link>
          ))}
        </nav>
      )}
    </header>
  );
}
