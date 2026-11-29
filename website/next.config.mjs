import { createMDX } from "fumadocs-mdx/next";
import path from "node:path";
import { fileURLToPath } from "node:url";

const withMDX = createMDX();
const websiteRoot = path.dirname(fileURLToPath(import.meta.url));
const repositoryRoot = path.resolve(websiteRoot, "..");
const markdownRuntime = fileURLToPath(
  import.meta.resolve("fumadocs-core/server"),
);

/** @type {import('next').NextConfig} */
const config = {
  reactStrictMode: true,
  turbopack: {
    root: repositoryRoot,
    // guide/ lives outside website/, so generated MDX imports need an explicit
    // route to the website's installed Markdown runtime.
    resolveAlias: {
      "fumadocs-core/server": `./${path.relative(websiteRoot, markdownRuntime)}`,
    },
  },
  outputFileTracingRoot: repositoryRoot,
  poweredByHeader: false,
  async rewrites() {
    return [
      {
        source: "/:lang(en|vi)/docs.md",
        destination: "/llms.mdx/:lang/docs.md",
      },
      {
        source: "/:lang(en|vi)/docs/:path*.md",
        destination: "/llms.mdx/:lang/docs/:path*.md",
      },
    ];
  },
};

export default withMDX(config);
