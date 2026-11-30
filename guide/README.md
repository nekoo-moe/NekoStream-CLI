# User guide content

This folder contains user-facing Fumadocs content for the Rust CLI in Cargo version
`2026.11.6`. The Fumadocs site in `../website/` reads this collection directly.

## Content conventions

- English is the default locale: `index.mdx`, `installation.mdx`, and so on.
- Vietnamese translations use the same slug with `.vi.mdx`.
- `meta.json` and `meta.vi.json` define matching sidebar order and localized titles.
- Every page has YAML `title` and `description` frontmatter. The site should render
  the page title; body headings start at level two.
- Pages use Markdown, tables, and fenced code blocks without custom React imports.
- Internal links use relative content paths, including `.vi.mdx` in Vietnamese
  pages, so the content does not depend on a site's URL prefix.

The file names and metadata follow the official
[Fumadocs page and locale conventions](https://www.fumadocs.dev/docs/headless/page-conventions).

## Preview the website

From the repository root, run `cd website`, `npm ci`, and `npm run dev`. Open
`http://localhost:3000/en/docs` or `http://localhost:3000/vi/docs`. See
[website/README.md](../website/README.md) for builds, browser tests, and editable
Fumadocs layouts.

## Connect another site

1. Point the Fumadocs MDX collection at this folder, or copy the MDX and `meta*.json`
   files into the site's content directory. Restrict document files to `**/*.mdx`
   so this contributor README is not published as a user-guide page.
2. Configure the source loader with the same i18n settings as the site's routes:

   ```ts
   import { defineI18n } from 'fumadocs-core/i18n';

   export const i18n = defineI18n({
     defaultLanguage: 'en',
     languages: ['en', 'vi'],
     parser: 'dot',
   });
   ```

3. Pass that `i18n` object to the Fumadocs source loader. Configure the site's
   locale routes and language selector as described in the
   [Fumadocs i18n guide](https://www.fumadocs.dev/docs/headless/internationalization/config).
4. Resolve file-relative links through the page's MDX anchor component. For a
   server-rendered Fumadocs UI page, use `a: createRelativeLink(source, page)` from
   `fumadocs-ui/mdx`, as documented in
   [Relative Link](https://www.fumadocs.dev/docs/ui/components#relative-link).

The site chooses its own framework, content loader setup, and base URL. No website
runtime or Node build dependency is added to the Rust application by these files.

## Maintain both languages

Update each English page and its Vietnamese counterpart together. Keep command
names, flags, JSON field names, placeholders, and environment variables identical
between languages. Placeholder values such as `ANIME_ID` are explained before use.

Verify user-visible behavior against `src/cli.rs`, `src/main.rs`, provider clients,
`src/playback.rs`, `src/storage.rs`, and the installers. Use `README.md`,
`TEST_INFRA.md`, and `cef-bundle.json` for platform and playback status. Historical
migration reports can describe a different player runtime.

Do not promise a server, subtitle, quality, account capability, or platform merely
because a parser or fixture supports it. Link to release notes for the installed
version's playback coverage. Keep developer acceptance procedures outside the
user-facing pages.
