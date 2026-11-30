# Deploy the docs to Cloudflare Workers

Checked on November 30, 2026 against this repository's Next.js 16.4.6 site.

This guide uses OpenNext to deploy the existing Next.js build. Cloudflare now
recommends vinext for new Next.js projects; the manual OpenNext setup below keeps
this site's current Next.js and Fumadocs configuration.
See [Cloudflare's OpenNext guide](https://developers.cloudflare.com/workers/framework-guides/web-apps/opennext/).

The repository does not yet contain the deployment configuration described below.
Follow these steps to add it. Publishing a Worker requires your Cloudflare account.

## 1. Prepare the checkout

Use Node.js 24 and a checkout of `feat/docs`. The website is on that branch until
it is merged into `main`. From the repository root:

```sh
cd website
npm ci
npm install --save-exact @opennextjs/cloudflare@1.20.19
npm install --save-dev --save-exact wrangler@4.169.1
```

These adapter and Wrangler versions were checked together against the current
Next.js dependency. Commit the updated `package.json` and `package-lock.json`.
When upgrading, check `npm view @opennextjs/cloudflare@latest peerDependencies`
before selecting versions.

Keep the whole repository checkout: the site reads content from `../guide/`.
Keep `withMDX`, the Turbopack alias, `outputFileTracingRoot`, and the Markdown
rewrites in `next.config.mjs`.

OpenNext documents Next.js 16 `proxy.ts` support as experimental from adapter
1.20.3. This site uses that file for locale routing, so test it in the Workers
preview before publishing. Cloudflare's feature table still marks Node.js
middleware unsupported; the two sources currently differ.
See [OpenNext compatibility](https://opennext.js.org/cloudflare#supported-nextjs-features).

## 2. Configure the Worker

Create `website/wrangler.jsonc`. Paths in this file are relative to `website/`:

```jsonc
{
  "$schema": "./node_modules/wrangler/config-schema.json",
  "name": "nekostream-docs",
  "main": ".open-next/worker.js",
  "compatibility_date": "2026-11-30",
  "compatibility_flags": ["nodejs_compat"],
  "workers_dev": true,
  "assets": {
    "directory": ".open-next/assets",
    "binding": "ASSETS",
  },
  "services": [
    {
      "binding": "WORKER_SELF_REFERENCE",
      "service": "nekostream-docs",
    },
  ],
  "observability": {
    "enabled": true,
  },
}
```

If you choose another Worker name, change both `name` and the self-reference
`service`. Keep `main`, the assets directory, and the `ASSETS` binding as shown.
See [OpenNext setup](https://opennext.js.org/cloudflare/get-started).

## 3. Configure caching

The guides are built from repository files and updated by redeploying. Use the
read-only static-assets cache for these prerendered pages. The search API remains
a dynamic route. This recipe needs no R2 bucket, D1 database, or Durable Object.

Create `website/open-next.config.ts`:

```ts
import { defineCloudflareConfig } from "@opennextjs/cloudflare";
import staticAssetsIncrementalCache from "@opennextjs/cloudflare/overrides/incremental-cache/static-assets-incremental-cache";

export default defineCloudflareConfig({
  incrementalCache: staticAssetsIncrementalCache,
  enableCacheInterception: true,
});
```

Create `website/public/_headers`:

```text
/_next/static/*
  Cache-Control: public,max-age=31536000,immutable
```

If you later add time-based or on-demand revalidation, replace this cache with a
writable configuration. See [OpenNext caching](https://opennext.js.org/cloudflare/caching#ssg-site).

## 4. Add scripts and ignore generated files

Add these entries to `website/package.json` under `scripts`, keeping the existing
scripts:

```json
{
  "cf:build": "opennextjs-cloudflare build",
  "cf:preview": "npm run cf:build && opennextjs-cloudflare preview",
  "cf:deploy": "npm run cf:build && opennextjs-cloudflare deploy"
}
```

Keep `"build": "next build"`: OpenNext invokes that script. Replacing it with the
OpenNext build command would create a build loop.
See the [OpenNext CLI](https://opennext.js.org/cloudflare/cli#build-command).

Append to `website/.gitignore`:

```gitignore
/.open-next/
/.wrangler/
/.dev.vars*
```

Append to `website/.prettierignore`:

```text
.open-next
.wrangler
```

Add `.open-next` and `.wrangler` to `tsconfig.json`'s existing `exclude` array,
alongside `node_modules`, so generated deployment files stay outside source checks.

## 5. Test in the Workers runtime

From `website/`:

```sh
npm run format:check
npm run types:check
npm run cf:preview
```

Fix formatting errors with `npm run format`, then rerun the checks. Open the local
address printed by the preview command. `npm run dev` still runs the regular
Next.js development server; it does not verify Workers compatibility.

Check these routes and interactions:

- `/` redirects to a supported locale.
- `/en`, `/vi`, `/en/docs/installation`, and `/vi/docs/installation` load.
- Language switching preserves the current documentation page.
- Search returns results and opens the selected page.
- Mobile navigation and installation-command copying work.
- `/llms.txt` and `/en/docs/installation.md` return documentation.
- An unknown documentation URL returns a 404.

Resolve any proxy or runtime errors here before deploying.

## 6. Authenticate and deploy

From a local machine with a browser:

```sh
npx wrangler login
```

For Codespaces, SSH, or a container, use the device flow instead:

```sh
npx wrangler login --device
```

Follow the printed verification instructions, then run:

```sh
npx wrangler whoami
npm run cf:deploy
```

Open the deployed URL printed by the command and repeat the route checks above.
The login flow is documented in [Wrangler authentication](https://developers.cloudflare.com/workers/wrangler/commands/general/#login).

## 7. Deploy automatically from GitHub

Commit and push the setup files first. In Cloudflare, open the `nekostream-docs`
Worker, connect the GitHub repository under its build settings, and use:

| Setting           | Value                              |
| ----------------- | ---------------------------------- |
| Repository        | `nekoo-moe/NekoStream-CLI`         |
| Production branch | `feat/docs`                        |
| Root directory    | `website`                          |
| Build command     | `npm ci && npm run cf:build`       |
| Deploy command    | `npx opennextjs-cloudflare deploy` |
| Build variable    | `NODE_VERSION=24`                  |
| Build variable    | `SKIP_DEPENDENCY_INSTALL=1`        |

The skip variable avoids a second dependency installation before the explicit
`npm ci`. The deploy command uses the artifact produced by the build command.

Keep the repository checkout, including `guide/`. If you configure build watch
paths, include changes in both `website/` and `guide/`. After merging the website
into `main`, change the production branch to `main`.

Workers Builds can provision its deployment token. Keep credentials out of the
repository. Leave non-production branch previews disabled until you configure
and test their command and bindings separately.

References: [build configuration](https://developers.cloudflare.com/workers/ci-cd/builds/configuration/),
[build environment](https://developers.cloudflare.com/workers/ci-cd/builds/build-image/),
and [monorepo setup](https://developers.cloudflare.com/workers/ci-cd/builds/advanced-setups/#monorepos).

## 8. Connect a custom domain

With an active domain zone in your Cloudflare account, open the Worker and go to
**Settings → Domains & Routes → Add → Custom Domain**. Enter your hostname and
complete the setup. Cloudflare creates the DNS record and certificate.

See [Custom Domains](https://developers.cloudflare.com/workers/configuration/routing/custom-domains/).

## Troubleshooting

| Symptom                                   | Check                                                                                 |
| ----------------------------------------- | ------------------------------------------------------------------------------------- |
| Missing guide content or MDX imports      | Build from `website/` inside the complete repository, with `../guide/` available.     |
| `.open-next/worker.js` is missing         | Run `npm run cf:build`; a plain Next.js build does not produce the Worker.            |
| Works in Next.js dev but fails in preview | Check adapter compatibility, `nodejs_compat`, and the Workers preview logs.           |
| Locale redirects fail                     | Check the experimental `proxy.ts` support against the installed adapter version.      |
| Worker errors after deployment            | Run `npx wrangler tail` from `website/` and reproduce the request.                    |
| Resource-limit errors                     | Compare the reported failure with Cloudflare's current CPU, startup, and size limits. |

Use [Cloudflare's current limits](https://developers.cloudflare.com/workers/platform/limits/)
when diagnosing resource errors; older Next.js deployment articles may list
different limits.
