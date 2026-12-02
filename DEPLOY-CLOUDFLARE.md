# Deploy the docs to Cloudflare Workers

The website on `main` is configured for Cloudflare Workers using OpenNext.
The repository setup is included; the steps below install, test, and deploy it.

## 1. Install

Use Node.js 24. From the repository root:

```sh
cd website
npm ci
```

Keep the complete checkout, including `guide/`: the website reads its MDX content
from `../guide/`. Run all remaining commands from `website/`.

## 2. Test locally

```sh
npm run format:check
npm run types:check
npm run cf:preview
```

`cf:preview` builds the website and starts it in the local Workers runtime. Open
the address it prints. The regular `npm run dev` command still uses Next.js.

Before publishing, check:

- `/` redirects to a supported locale.
- `/en`, `/vi`, `/en/docs/installation`, and `/vi/docs/installation` load.
- Language switching preserves the current documentation page.
- Search finds and opens a result in each language.
- Mobile navigation and installation-command copying work.
- `/llms.txt` and `/en/docs/installation.md` return documentation.
- An unknown documentation URL returns a 404.

Stop the preview with Ctrl+C when finished.

## 3. Authenticate and deploy

On a local machine with a browser:

```sh
npx wrangler login
```

In Codespaces, SSH, or a container, use the device flow instead:

```sh
npx wrangler login --device
```

Follow the printed verification instructions, then run:

```sh
npx wrangler whoami
npm run cf:deploy
```

The configured Worker name is `nekostream-website`. Open the deployed URL printed by
the command and repeat the checks above.

See [Wrangler authentication](https://developers.cloudflare.com/workers/wrangler/commands/general/#login).

## 4. Set up GitHub deployments

Commit and push the setup files to `main` first. In Cloudflare, open the
`nekostream-website` Worker and connect the GitHub repository under its build settings:

| Setting           | Value                              |
| ----------------- | ---------------------------------- |
| Repository        | `nekoo-moe/NekoStream-CLI`         |
| Production branch | `main`                             |
| Root directory    | `website`                          |
| Build command     | `npm ci && npm run cf:build`       |
| Deploy command    | `npx opennextjs-cloudflare deploy` |
| Build variable    | `NODE_VERSION=24`                  |
| Build variable    | `SKIP_DEPENDENCY_INSTALL=1`        |

The skip variable avoids a second dependency installation before the explicit
`npm ci`. The deploy command uses the artifact produced by the build command.

Keep the full repository checkout. If you configure build watch paths, include
both `website/` and `guide/`. Leave non-production branch previews disabled until
you configure and test their command and bindings separately.

Workers Builds can provision its deployment token. Keep credentials out of the
repository.

References: [build configuration](https://developers.cloudflare.com/workers/ci-cd/builds/configuration/),
[build environment](https://developers.cloudflare.com/workers/ci-cd/builds/build-image/),
and [monorepo setup](https://developers.cloudflare.com/workers/ci-cd/builds/advanced-setups/#monorepos).

## 5. Connect a custom domain

With an active domain zone in your Cloudflare account, open the Worker and go to
**Settings → Domains & Routes → Add → Custom Domain**. Enter your hostname and
complete the setup. Cloudflare creates the DNS record and certificate.

See [Custom Domains](https://developers.cloudflare.com/workers/configuration/routing/custom-domains/).

## Included configuration

| File                                                   | Purpose                                                                                                 |
| ------------------------------------------------------ | ------------------------------------------------------------------------------------------------------- |
| `website/wrangler.jsonc`                               | Worker name, compatibility settings, assets, and self-reference binding.                                |
| `website/open-next.config.ts`                          | Read-only static-assets cache for prerendered pages.                                                    |
| `website/public/_headers`                              | Immutable caching for versioned Next.js assets.                                                         |
| `website/next.config.mjs`                              | Turbopack development and Webpack production builds with the appropriate compilation and tracing roots. |
| `website/package.json` and `website/package-lock.json` | Pinned OpenNext/Wrangler dependencies and `cf:build`, `cf:preview`, `cf:deploy` scripts.                |
| `website/.gitignore` and `website/.prettierignore`     | Exclude generated Worker files and local Wrangler state.                                                |
| `website/tsconfig.json`                                | Exclude generated Worker files from source type checks.                                                 |
| `.github/workflows/website.yml`                        | Build the Worker artifact during website CI.                                                            |

The `name` and self-reference `service` in `website/wrangler.jsonc` must match the
existing Worker name in Cloudflare. Keep both set to `nekostream-website` when
updating this deployment; changing only one of them causes a missing service
binding error. Keep the `main` entry, assets directory, and `ASSETS` binding as
configured.

The guides update on redeployment. This cache configuration needs no R2 bucket,
D1 database, or Durable Object. If you add time-based or on-demand revalidation,
replace the read-only cache with a writable one. The search API stays dynamic.
See [OpenNext caching](https://opennext.js.org/cloudflare/caching#ssg-site).

Keep `"build": "next build --webpack"`: OpenNext invokes it internally. Replacing it with
`cf:build` would create a build loop. Keep the MDX configuration, repository-wide
Turbopack root and alias, and Markdown rewrites for the shared guide content.
Production builds use Webpack and trace from `website/` to match OpenNext's
package root. Development keeps Turbopack's repository-wide root for `guide/`.
See [OpenNext setup](https://opennext.js.org/cloudflare/get-started).

## Troubleshooting

| Symptom                                   | Check                                                                             |
| ----------------------------------------- | --------------------------------------------------------------------------------- |
| Missing guide content or MDX imports      | Build from `website/` inside the complete repository, with `../guide/` available. |
| `.open-next/worker.js` is missing         | Run `npm run cf:build`; a plain Next.js build does not produce the Worker.        |
| Works in Next.js dev but fails in preview | Check the Workers preview logs and adapter compatibility.                         |
| Locale redirects fail                     | Check `proxy.ts`: OpenNext's Node.js middleware support is experimental.          |
| Worker errors after deployment            | Run `npx wrangler tail` from `website/` and reproduce the request.                |
| Worker name or service binding not found  | Make `name` and `services[].service` match the existing Worker in Cloudflare.     |
| Resource-limit errors                     | Compare the failure with Cloudflare's current CPU, startup, and size limits.      |

References: [OpenNext compatibility](https://opennext.js.org/cloudflare#supported-nextjs-features)
and [Cloudflare limits](https://developers.cloudflare.com/workers/platform/limits/).
