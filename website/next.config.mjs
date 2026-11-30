import { createMDX } from "fumadocs-mdx/next";
import { PHASE_DEVELOPMENT_SERVER } from "next/constants.js";
import path from "node:path";
import { fileURLToPath } from "node:url";

const withMDX = createMDX();
const websiteRoot = path.dirname(fileURLToPath(import.meta.url));
const repositoryRoot = path.resolve(websiteRoot, "..");
const markdownRuntime = fileURLToPath(
  import.meta.resolve("fumadocs-core/server"),
);

/** @param {string} phase */
export default function nextConfig(phase) {
  // Turbopack dev needs guide/ inside its root. Production Webpack builds use
  // the package root so OpenNext can locate the standalone output.
  const root =
    phase === PHASE_DEVELOPMENT_SERVER ? repositoryRoot : websiteRoot;

  /** @type {import('next').NextConfig} */
  const config = {
    reactStrictMode: true,
    turbopack: {
      root,
      // guide/ lives outside website/, so generated MDX imports need an explicit
      // route to the website's installed Markdown runtime.
      resolveAlias: {
        "fumadocs-core/server": `./${path.relative(websiteRoot, markdownRuntime)}`,
      },
    },
    outputFileTracingRoot: root,
    webpack(config) {
      config.resolve.alias["fumadocs-core/server"] = markdownRuntime;
      return config;
    },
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

  return withMDX(config);
}
