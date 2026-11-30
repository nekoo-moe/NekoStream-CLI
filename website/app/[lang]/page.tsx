import type { Metadata } from "next";
import Link from "next/link";
import { notFound } from "next/navigation";
import {
  ArrowRight,
  ArrowUpRight,
  BookOpen,
  Braces,
  Command,
  Layers,
  Play,
  Search,
  ShieldCheck,
  Terminal,
} from "lucide-react";
import { InstallCommand } from "@/components/install-command";
import { BrandMark, GitHubMark } from "@/components/brand";
import { PixelOcean } from "@/components/pixel-ocean";
import { isLocale } from "@/lib/i18n";

const content = {
  en: {
    eyebrow: "OPEN SOURCE. NATIVE RUST. YOUR TERMINAL.",
    title: ["Your next episode.", "One command away."],
    description:
      "Find anime. Explore the catalog. Press play. A fast, native CLI that brings AnimeVietsub and Anime47 to your terminal.",
    start: "Get started",
    github: "View on GitHub",
    supported: "Linux & Windows x64",
    guide: "Read the installation guide",
    section: "LESS FRICTION. MORE ANIME.",
    heading: "A little command line. A lot to explore.",
    subheading:
      "Everything you need to go from “what should I watch?” to the next episode.",
    features: [
      {
        title: "Find your next favorite",
        text: "Search both providers, browse trending titles, and explore complete paginated catalogs.",
        icon: Search,
        page: "browsing",
      },
      {
        title: "Pick a server. Press play.",
        text: "Open episodes in the bundled player, with support for provider iframes and direct streams.",
        icon: Play,
        page: "playback",
      },
      {
        title: "Make yourself at home",
        text: "A searchable terminal menu, keyboard navigation, and your preferences, kept between sessions.",
        icon: Command,
        page: "quick-start",
      },
      {
        title: "Your account, connected",
        text: "Sign in with your browser. Reuse saved sessions and browse your provider account lists.",
        icon: ShieldCheck,
        page: "accounts-and-history",
      },
      {
        title: "Built to be scripted",
        text: "Use JSON and JSONL output, bounded catalog exports, and clear exit codes in your workflows.",
        icon: Braces,
        page: "automation",
      },
      {
        title: "Small commands. Native core.",
        text: "Rust handles providers, scraping, storage, and playback orchestration. One native release bundle.",
        icon: Layers,
        page: "installation",
      },
    ],
    ctaTitle: "The terminal is just the beginning.",
    ctaText:
      "Install in a minute. Get comfortable with the guide. Make NekoStream yours.",
    cta: "Explore the documentation",
    reference: "Command reference",
    copyright: "An open-source project by NekoTech.",
    license: "Released under the MIT License.",
    terminalHint: "SEARCH → CHOOSE → WATCH",
    terminalLabel: "Example terminal session",
    found: "Pick your next watch",
    prompt: "One Piece",
    latest: "Recently updated",
    episode: "Episode 1",
    ready: "Ready when you are.",
  },
  vi: {
    eyebrow: "MÃ NGUỒN MỞ. RUST NATIVE. TERMINAL CỦA BẠN.",
    title: ["Tập phim tiếp theo.", "Chỉ một dòng lệnh."],
    description:
      "Tìm anime. Khám phá danh mục. Bấm phát. CLI native nhanh gọn đưa AnimeVietsub và Anime47 vào terminal của bạn.",
    start: "Bắt đầu",
    github: "Xem trên GitHub",
    supported: "Linux & Windows x64",
    guide: "Xem hướng dẫn cài đặt",
    section: "ÍT THAO TÁC. NHIỀU ANIME HƠN.",
    heading: "Một dòng lệnh. Cả kho phim để khám phá.",
    subheading:
      "Mọi thứ bạn cần để đi từ “xem gì hôm nay?” đến tập phim tiếp theo.",
    features: [
      {
        title: "Tìm bộ phim yêu thích",
        text: "Tìm trên hai provider, khám phá phim thịnh hành và duyệt danh mục phân trang đầy đủ.",
        icon: Search,
        page: "browsing",
      },
      {
        title: "Chọn server. Bấm phát.",
        text: "Mở tập phim trong player đi kèm, hỗ trợ iframe của provider và nguồn phát trực tiếp.",
        icon: Play,
        page: "playback",
      },
      {
        title: "Quen thuộc ngay từ đầu",
        text: "Menu terminal có tìm kiếm, điều hướng bằng bàn phím và các tùy chọn được lưu giữa các phiên.",
        icon: Command,
        page: "quick-start",
      },
      {
        title: "Kết nối tài khoản của bạn",
        text: "Đăng nhập qua trình duyệt. Dùng lại phiên đã lưu và đọc danh sách phim trong tài khoản.",
        icon: ShieldCheck,
        page: "accounts-and-history",
      },
      {
        title: "Sẵn sàng cho script",
        text: "Đầu ra JSON và JSONL, xuất danh mục có giới hạn và mã thoát rõ ràng cho luồng tự động hóa.",
        icon: Braces,
        page: "automation",
      },
      {
        title: "Lệnh gọn. Lõi native.",
        text: "Rust xử lý provider, thu thập dữ liệu, lưu trữ và điều phối playback trong một bundle native.",
        icon: Layers,
        page: "installation",
      },
    ],
    ctaTitle: "Terminal chỉ là điểm bắt đầu.",
    ctaText:
      "Cài đặt nhanh. Làm quen với hướng dẫn. Dùng NekoStream theo cách của bạn.",
    cta: "Khám phá tài liệu",
    reference: "Tham chiếu lệnh",
    copyright: "Dự án mã nguồn mở của NekoTech.",
    license: "Phát hành theo giấy phép MIT.",
    terminalHint: "TÌM KIẾM → CHỌN PHIM → XEM",
    terminalLabel: "Ví dụ phiên terminal",
    found: "Chọn bộ phim tiếp theo",
    prompt: "One Piece",
    latest: "Mới cập nhật",
    episode: "Tập 1",
    ready: "Sẵn sàng khi bạn muốn.",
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
    <>
      <main id="main-content" className="home-main">
        <section className="hero" aria-labelledby="hero-heading">
          <div className="hero-ocean">
            <PixelOcean locale={lang} />
          </div>
          <div className="hero-copy">
            <div className="eyebrow">
              <span className="status-dot" />
              {t.eyebrow}
            </div>
            <p className="hero-project">
              NekoStream<span>CLI</span>
            </p>
            <h1 id="hero-heading">
              {t.title[0]}
              <br />
              <span>{t.title[1]}</span>
            </h1>
            <p className="hero-description">{t.description}</p>
            <div className="hero-actions">
              <Link
                className="button button-primary"
                href={`/${lang}/docs/quick-start`}
              >
                {t.start}
                <ArrowRight size={16} />
              </Link>
              <a
                className="button button-secondary"
                href="https://github.com/nekoo-moe/NekoStream-CLI"
                target="_blank"
                rel="noreferrer"
              >
                <GitHubMark size={17} />
                {t.github}
              </a>
            </div>
            <div className="platform-note">
              <Terminal size={13} />
              <span>{t.supported}</span>
              <span aria-hidden="true">·</span>
              <span>AnimeVietsub & Anime47</span>
            </div>
          </div>
          <div className="terminal-scene">
            <div className="terminal" role="img" aria-label={t.terminalLabel}>
              <div className="terminal-titlebar">
                <span className="window-dots">
                  <i />
                  <i />
                  <i />
                </span>
                <span>nekostream — terminal</span>
                <Terminal size={13} />
              </div>
              <div className="terminal-body">
                <div className="terminal-command">
                  <span>~</span>
                  <span>$</span> nekostream search{" "}
                  <span className="terminal-string">"one piece"</span>
                </div>
                <div className="terminal-brand">
                  <BrandMark />
                  <div>
                    neko<span>stream</span>
                    <small>your anime, one command away.</small>
                  </div>
                </div>
                <div className="terminal-caption">{t.found}</div>
                <div className="terminal-result selected">
                  <span>›</span>
                  <div>
                    <strong>One Piece</strong>
                    <small>TV · {t.latest}</small>
                  </div>
                  <span className="result-label">AVS</span>
                </div>
                <div className="terminal-result">
                  <span> </span>
                  <div>
                    <strong>One Piece Fan Letter</strong>
                    <small>Special · 2024</small>
                  </div>
                  <span className="result-label">AVS</span>
                </div>
                <div className="terminal-separator" />
                <div className="terminal-play">
                  <Play size={13} />
                  <span>{t.episode}</span>
                  <span>HDX</span>
                  <span>1080p</span>
                </div>
                <div className="terminal-ready">
                  <span className="status-dot" />
                  {t.ready}
                  <span className="terminal-cursor" />
                </div>
              </div>
              <div className="terminal-status">
                <span>
                  ↑↓ navigate&nbsp;&nbsp; ↵ select&nbsp;&nbsp; esc back
                </span>
                <span>RUST</span>
              </div>
            </div>
            <div className="terminal-footnote">
              <span>01 /</span> {t.terminalHint}
            </div>
          </div>
        </section>
        <div className="home-install">
          <InstallCommand locale={lang} />
          <Link
            className="installation-link"
            href={`/${lang}/docs/installation`}
          >
            {t.guide}
            <ArrowUpRight size={14} />
          </Link>
        </div>
        <section className="features" aria-labelledby="features-heading">
          <div className="section-heading">
            <span className="eyebrow">{t.section}</span>
            <h2 id="features-heading">{t.heading}</h2>
            <p>{t.subheading}</p>
          </div>
          <div className="feature-grid">
            {t.features.map(({ title, text, icon: Icon, page }, i) => (
              <Link
                className="feature-card"
                key={page}
                href={`/${lang}/docs/${page}`}
              >
                <div className="feature-card-top">
                  <span className="feature-icon">
                    <Icon size={20} strokeWidth={1.7} />
                  </span>
                  <span className="feature-index">0{i + 1}</span>
                </div>
                <h3>{title}</h3>
                <p>{text}</p>
                <ArrowUpRight className="feature-arrow" size={17} />
              </Link>
            ))}
          </div>
        </section>
        <section className="home-cta">
          <div>
            <span className="eyebrow">NEKOSTREAM / DOCS</span>
            <h2>{t.ctaTitle}</h2>
            <p>{t.ctaText}</p>
          </div>
          <div className="cta-links">
            <Link href={`/${lang}/docs`}>
              <BookOpen size={17} />
              {t.cta}
              <ArrowRight size={16} />
            </Link>
            <Link href={`/${lang}/docs/cli-reference`}>
              {t.reference}
              <ArrowUpRight size={14} />
            </Link>
          </div>
        </section>
      </main>
      <footer className="site-footer">
        <div>
          <Link className="footer-brand" href={`/${lang}`}>
            <BrandMark />
            NekoStream
          </Link>
          <p>{t.copyright}</p>
        </div>
        <div>
          <p>{t.license}</p>
          <a
            href="https://github.com/nekoo-moe/NekoStream-CLI"
            target="_blank"
            rel="noreferrer"
          >
            GitHub <ArrowUpRight size={12} />
          </a>
          <span className="footer-dot">/</span>
          <Link href={`/${lang}/docs`}>
            {lang === "vi" ? "Tài liệu" : "Documentation"}
          </Link>
        </div>
      </footer>
    </>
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
