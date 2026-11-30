# NekoStream documentation website

A Next.js App Router site using Fumadocs, Tailwind CSS, and the English/Vietnamese
MDX guides in `../guide/`. The interface uses Material 3 color roles, tonal
surfaces, rounded controls, and responsive layouts in light and dark modes.
The pixel N logo and favicon reuse the native player's artwork in
`../src/player/assets/icons/`.

The landing page contains installation commands and links to the main guides.
Theme tokens and responsive spacing live in `app/global.css`. The site header
and documentation layout share `--site-header-height` for sticky positioning.

## Run locally

Use Node.js 24 LTS and npm. From the repository root:

```sh
cd website
npm ci
npm run dev
```

Open `http://localhost:3000`. The locale middleware redirects to `/en` or `/vi`.
The website is independent of Cargo and the CLI release bundle.

## Content and routes

| Location                               | Purpose                                                           |
| -------------------------------------- | ----------------------------------------------------------------- |
| `../guide/*.mdx`                       | English documentation                                             |
| `../guide/*.vi.mdx`                    | Matching Vietnamese translations                                  |
| `../guide/meta*.json`                  | Localized sidebar groups and ordering                             |
| `lib/source.ts`                        | Fumadocs collection, source loader, search data, and LLM export   |
| `lib/i18n.ts`                          | Locale definitions and Vietnamese interface labels                |
| `app/[lang]/page.tsx`                  | Localized landing page                                            |
| `app/[lang]/docs/[[...slug]]/page.tsx` | Documentation rendering and relative MDX links                    |
| `app/api/search/route.ts`              | Built-in local search, filtered by locale                         |
| `app/llms.txt`, `app/llms-full.txt`    | Documentation exports for tools                                   |
| `components/site-header.tsx`           | Navigation, search, language switching, theme, mobile menu        |
| `components/install-command.tsx`       | Accessible installation tabs and copy control                     |
| `app/global.css`                       | Colors, typography, responsive layouts, and reduced-motion styles |

The collection reads `guide/` directly and excludes its contributor README. There
is no copied documentation to synchronize. When building or deploying, keep the
repository checkout available, including `guide/`; a standalone copy of `website/`
does not include the content. Next.js tracing and Turbopack roots cover the parent
repository. The explicit Markdown runtime alias lets generated MDX resolve the
dependencies installed under `website/node_modules`.

## Editable Fumadocs source

After installing Fumadocs, this project ran:

```sh
npx @fumadocs/cli customize
```

The **Docs Layout → All** selection installed local source in `layouts/`,
`components/docs-sidebar/`, `components/toc/`, and related UI helpers. The docs routes
import `@/layouts/docs` and `@/layouts/docs/page`, so these files can be edited
directly. Local changes already account for the persistent site header and article
spacing. Avoid overwriting customized source when upgrading or rerunning the CLI;
review its diff against the installed version.

The site uses Fumadocs' maintained provider, MDX components, and search dialog.
Inter and JetBrains Mono are bundled locally, including Vietnamese font coverage;
the site does not fetch fonts from Google during builds or page loads.

## Verify

For Cloudflare Workers setup, preview, deployment, and custom domains, see
[Deploy to Cloudflare Workers](DEPLOY-CLOUDFLARE.md).

```sh
npm run format:check
npm run types:check
npm run build
npx playwright install --with-deps chromium
npm run test:e2e
```

Browser tests use the production build, starting a local server when one is not
already running. They check all 22 guide routes, locale links, search, clipboard
copying, keyboard installation tabs, theme persistence, mobile navigation, unknown
pages, and WCAG AA checks with axe in light and dark modes. Screenshots and failure
traces go to the ignored `test-results/` folder.

Run `npm run format` to format website source. Deployment requires `npm run build`
and `npm start` (or a platform with Next.js support); no credentials or external
search service are required. Publishing and domain configuration are separate from
local development.
