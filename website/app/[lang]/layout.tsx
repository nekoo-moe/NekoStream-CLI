import type { Metadata } from "next";
import type { ReactNode } from "react";
import { notFound } from "next/navigation";
import { RootProvider } from "fumadocs-ui/provider/next";
import { i18nProvider } from "fumadocs-ui/i18n";
import { isLocale, translations } from "@/lib/i18n";
import { SiteHeader } from "@/components/site-header";
import { siteMetadata } from "@/lib/shared";
import "@fontsource-variable/inter";
import "@fontsource-variable/jetbrains-mono";
import "../global.css";

export async function generateMetadata({
  params,
}: {
  params: Promise<{ lang: string }>;
}): Promise<Metadata> {
  const { lang } = await params;
  if (!isLocale(lang)) notFound();
  return {
    title: {
      default: siteMetadata[lang].title,
      template: "%s | NekoStream",
    },
    description: siteMetadata[lang].description,
    icons: {
      icon: [
        { url: "/icon.svg", type: "image/svg+xml", sizes: "any" },
        { url: "/icon-32.png", type: "image/png", sizes: "32x32" },
      ],
      apple: { url: "/icon-256.png", type: "image/png", sizes: "256x256" },
    },
  };
}

export default async function LocaleLayout({
  children,
  params,
}: {
  children: ReactNode;
  params: Promise<{ lang: string }>;
}) {
  const { lang } = await params;
  if (!isLocale(lang)) notFound();

  return (
    <html lang={lang} suppressHydrationWarning>
      <body>
        <RootProvider
          i18n={i18nProvider(translations, lang)}
          theme={{
            defaultTheme: "dark",
            enableSystem: true,
            disableTransitionOnChange: true,
          }}
          search={{ options: { api: "/api/search" } }}
        >
          <a className="skip-link" href="#main-content">
            {lang === "vi" ? "Đến nội dung" : "Skip to content"}
          </a>
          <SiteHeader locale={lang} />
          {children}
        </RootProvider>
      </body>
    </html>
  );
}
