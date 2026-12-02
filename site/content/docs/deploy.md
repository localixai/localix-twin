# Deploying

`npm run build` writes a static site to `dist/`. Any static host serves it; nothing runs on a server.

## What is in `dist/`

| File | What it is |
| --- | --- |
| `index.html` | The landing, with its styles inlined. |
| `docs.html`, `docs/<page>.html` | The docs index and each page. A host that serves `/docs/deploy` from `docs/deploy.html` needs no redirect. |
| `kit.html` | The UI kit, marked `noindex`. |
| `404.html` | What any other address shows. |
| `sitemap.xml`, `llms.txt`, `llms-full.txt` | The pages, for crawlers and for models. |
| `_headers` | Cache rules: hashed assets for a year, fonts for a week. |
| `assets/` | Scripts and styles, named by their content's hash. |

## Cloudflare Pages

Connect the repository and set:

| Setting | Value |
| --- | --- |
| Build command | `npm run build` |
| Output directory | `dist` |
| Node version | the one in `.nvmrc` |

Pages serves `docs/deploy.html` at `/docs/deploy`, `404.html` with a 404 status, and reads `_headers`. A site's own rules in `public/_headers` are kept first.

## GitHub Pages

`.github/workflows/deploy.yml` publishes the site on every push to `main`. It waits until Pages is on:

1. In the repository's **Settings**, **Pages**, set **Source** to **GitHub Actions**.
2. Set the **Custom domain** to the site's address. The site is built for a domain's root, so it does not work under `you.github.io/repository/`.
3. Push to `main`, or run the workflow by hand from the **Actions** tab.

Pages serves `docs/deploy.html` at `/docs/deploy` and `404.html` with a 404 status. It ignores `_headers`, and caches every file for ten minutes.

## Other hosts

On a host without clean URLs, turn them on (Netlify and Vercel do it by default; for nginx, `try_files $uri $uri.html $uri/ =404`). On a host that ignores `_headers`, set the same cache rules in its own config.

## Before the first deploy

- `url` in [the site's config](site-config.md) is the address the site will have: canonical URLs and the sitemap are built from it.
- `public/robots.txt` points at that address's `sitemap.xml`.
- `public/og.png` is the site's own picture.
- [`npm run check`](checks.md) passes.
