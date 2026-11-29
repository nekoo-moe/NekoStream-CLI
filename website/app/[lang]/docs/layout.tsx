import type { ReactNode } from "react";
import { notFound } from "next/navigation";
import { DocsLayout } from "@/layouts/docs";
import { source } from "@/lib/source";
import { isLocale } from "@/lib/i18n";

export default async function Layout({
  children,
  params,
}: {
  children: ReactNode;
  params: Promise<{ lang: string }>;
}) {
  const { lang } = await params;
  if (!isLocale(lang)) notFound();
  return (
    <DocsLayout
      tree={source.getPageTree(lang)}
      nav={{
        title: lang === "vi" ? "Tài liệu" : "Documentation",
        url: `/${lang}/docs`,
      }}
      sidebar={{
        collapsible: false,
        footer: (
          <a
            className="sidebar-help"
            href="https://github.com/nekoo-moe/NekoStream-CLI/issues"
            target="_blank"
            rel="noreferrer"
          >
            {lang === "vi"
              ? "Cần trợ giúp? Mở issue ↗"
              : "Need a hand? Open an issue ↗"}
          </a>
        ),
      }}
      themeSwitch={{ enabled: false }}
      i18n={false}
      tabs={false}
    >
      {children}
    </DocsLayout>
  );
}
