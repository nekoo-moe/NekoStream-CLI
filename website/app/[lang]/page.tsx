import type { Metadata } from "next";
import Link from "next/link";
import { notFound } from "next/navigation";
import { ArrowRight, ArrowUpRight } from "lucide-react";
import { CliWordmark } from "@/components/cli-wordmark";
import { HomeMotion } from "@/components/home-motion";
import { InstallCommand } from "@/components/install-command";
import { isLocale } from "@/lib/i18n";

const content = {
  en: {
    title: "Anime from your terminal",
    description:
      "Search AnimeVietsub and Anime47, watch episodes, and export catalog data with a native Rust CLI.",
    start: "Get started",
    reference: "Command reference",
    supported: "Linux and Windows x64",
    guide: "Installation guide",
    heading: "Documentation",
    pages: [
      {
        title: "Installation",
        text: "Install the native bundle and check your setup.",
        slug: "installation",
      },
      {
        title: "Search and browse",
        text: "Find titles, episodes, and available servers.",
        slug: "browsing",
      },
      {
        title: "Playback",
        text: "Choose a server and use the bundled player.",
        slug: "playback",
      },
      {
        title: "Accounts and history",
        text: "Sign in to providers and manage viewing history.",
        slug: "accounts-and-history",
      },
      {
        title: "Configuration",
        text: "Set preferences and choose where data is stored.",
        slug: "configuration",
      },
      {
        title: "Automation",
        text: "Use JSON output and export catalogs from scripts.",
        slug: "automation",
      },
    ],
  },
  vi: {
    title: "Xem anime từ terminal",
    description:
      "Tìm phim trên AnimeVietsub và Anime47, xem các tập phim và xuất danh mục bằng CLI viết bằng Rust.",
    start: "Bắt đầu",
    reference: "Tham chiếu lệnh",
    supported: "Linux và Windows x64",
    guide: "Hướng dẫn cài đặt",
    heading: "Tài liệu",
    pages: [
      {
        title: "Cài đặt",
        text: "Cài bundle native và kiểm tra môi trường.",
        slug: "installation",
      },
      {
        title: "Tìm và duyệt phim",
        text: "Tìm phim, tập phim và các server hiện có.",
        slug: "browsing",
      },
      {
        title: "Xem phim",
        text: "Chọn server và dùng player đi kèm.",
        slug: "playback",
      },
      {
        title: "Tài khoản và lịch sử",
        text: "Đăng nhập provider và quản lý lịch sử xem.",
        slug: "accounts-and-history",
      },
      {
        title: "Cấu hình",
        text: "Đặt tùy chọn và chọn nơi lưu dữ liệu.",
        slug: "configuration",
      },
      {
        title: "Tự động hóa",
        text: "Dùng đầu ra JSON và xuất danh mục bằng script.",
        slug: "automation",
      },
    ],
  },
};

export default async function HomePage({
  params,
}: {
  params: Promise<{ lang: string }>;
}) {
  const { lang } = await params;
  if (!isLocale(lang)) notFound();
  const t = content[lang];

  return (
    <HomeMotion>
      <main id="main-content" className="home-main" tabIndex={-1}>
        <section className="hero" aria-labelledby="hero-heading">
          <CliWordmark />
          <h1 id="hero-heading" data-home-motion="hero-title">
            {t.title}
          </h1>
          <p className="hero-description" data-home-motion="hero-description">
            {t.description}
          </p>
          <div className="hero-actions" data-home-motion="hero-actions">
            <Link
              className="button button-primary"
              href={`/${lang}/docs/quick-start`}
              data-home-motion="hero-action"
            >
              {t.start}
              <ArrowRight size={16} aria-hidden="true" />
            </Link>
            <Link
              className="text-link"
              href={`/${lang}/docs/cli-reference`}
              data-home-motion="hero-action"
            >
              {t.reference}
              <ArrowRight size={16} aria-hidden="true" />
            </Link>
          </div>
          <p className="platform-note" data-home-motion="platform">
            {t.supported}
          </p>
        </section>
        <div className="home-install" data-home-motion="install">
          <InstallCommand locale={lang} />
          <Link
            className="installation-link"
            href={`/${lang}/docs/installation`}
          >
            {t.guide}
            <ArrowRight size={14} aria-hidden="true" />
          </Link>
        </div>
        <section
          className="guide-section"
          aria-labelledby="guides-heading"
          data-home-motion="guide-section"
        >
          <h2 id="guides-heading" data-home-motion="guide-heading">
            {t.heading}
          </h2>
          <div className="guide-grid" data-home-motion="guide-grid">
            {t.pages.map(({ title, text, slug }) => (
              <Link
                className="guide-link"
                key={slug}
                href={`/${lang}/docs/${slug}`}
                data-home-motion="guide-card"
              >
                <h3>
                  {title}
                  <ArrowUpRight size={16} aria-hidden="true" />
                </h3>
                <p>{text}</p>
              </Link>
            ))}
          </div>
        </section>
      </main>
      <footer className="site-footer" data-home-motion="footer">
        <span>NekoStream</span>
        <div>
          <a
            href="https://github.com/nekoo-moe/NekoStream-CLI"
            target="_blank"
            rel="noreferrer"
          >
            GitHub
          </a>
          <a
            href="https://github.com/nekoo-moe/NekoStream-CLI/blob/main/LICENSE"
            target="_blank"
            rel="noreferrer"
          >
            MIT License
          </a>
        </div>
      </footer>
    </HomeMotion>
  );
}

export function generateStaticParams() {
  return [{ lang: "en" }, { lang: "vi" }];
}

export async function generateMetadata({
  params,
}: {
  params: Promise<{ lang: string }>;
}): Promise<Metadata> {
  const { lang } = await params;
  return {
    title: {
      absolute:
        lang === "vi"
          ? "NekoStream — Anime ngay từ terminal"
          : "NekoStream — Anime from your terminal",
    },
    description: isLocale(lang) ? content[lang].description : undefined,
    alternates: { languages: { en: "/en", vi: "/vi" } },
  };
}
