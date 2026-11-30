import type { Metadata } from "next";
import { notFound } from "next/navigation";
import { ArrowUpRight, FilePenLine } from "lucide-react";
import { createRelativeLink } from "fumadocs-ui/mdx";
import {
  DocsBody,
  DocsDescription,
  DocsPage,
  DocsTitle,
} from "@/layouts/docs/page";
import { getMDXComponents } from "@/components/mdx";
import { source } from "@/lib/source";

type Props = { params: Promise<{ lang: string; slug?: string[] }> };

export default async function Page({ params }: Props) {
  const { lang, slug } = await params;
  const page = source.getPage(slug, lang);
  if (!page) notFound();
  const MDX = page.data.body;
  const RelativeLink = createRelativeLink(source, page);
  const editUrl = `https://github.com/nekoo-moe/NekoStream-CLI/edit/main/guide/${page.path}`;
  return (
    <DocsPage toc={page.data.toc} breadcrumb={{ enabled: false }}>
      <div id="main-content" className="docs-kicker" tabIndex={-1}>
        <span className="status-dot" />{" "}
        {lang === "vi" ? "HƯỚNG DẪN SỬ DỤNG" : "USER GUIDE"}
      </div>
      <DocsTitle>{page.data.title}</DocsTitle>
      <DocsDescription>{page.data.description}</DocsDescription>
      <DocsBody>
        <MDX
          components={getMDXComponents({
            a: ({ href, ...props }) => {
              // Guides link to their physical translated files. Fumadocs' i18n
              // index uses locale-neutral paths and selects the page's locale.
              const normalizedHref =
                href?.startsWith("./") || href?.startsWith("../")
                  ? href.replace(new RegExp(`\\.${lang}\\.mdx(?=#|$)`), ".mdx")
                  : href;
              return <RelativeLink href={normalizedHref} {...props} />;
            },
          })}
        />
      </DocsBody>
      <div className="doc-edit-row">
        <a href={editUrl} target="_blank" rel="noreferrer">
          <FilePenLine size={14} />
          {lang === "vi" ? "Sửa trang trên GitHub" : "Edit this page on GitHub"}
          <ArrowUpRight size={13} />
        </a>
        <span>NekoStream CLI</span>
      </div>
    </DocsPage>
  );
}

export function generateStaticParams() {
  return source.generateParams();
}

export async function generateMetadata({ params }: Props): Promise<Metadata> {
  const { lang, slug } = await params;
  const page = source.getPage(slug, lang);
  if (!page) notFound();
  const suffix = slug?.length ? `/${slug.join("/")}` : "";
  return {
    title: page.data.title,
    description: page.data.description,
    alternates: {
      languages: { en: `/en/docs${suffix}`, vi: `/vi/docs${suffix}` },
    },
  };
}
