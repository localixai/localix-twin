# llx-sitekit

The landing page and documentation site every llx project starts from. A site is a clone of this
repository: it writes its content, keeps the design, and takes each improvement of the template
with one merge.

```sh
git clone https://github.com/rsaryev/llx-sitekit my-site
cd my-site
git remote rename origin template
npm install
npm run dev          # http://localhost:5173
```

Then replace what is in `content/` and `public/`.

## What is whose

| Path | Owner | |
| --- | --- | --- |
| `content/` | the site | `site.ts`, `landing.ts`, `theme.css`, and `docs/` (markdown and its `nav.ts`) |
| `public/` | the site | the favicon, the link preview, a terminal recording, `llms.txt`, `robots.txt` |
| `README.md` | the site | this file |
| `src/`, `scripts/`, the configs | the template | components, styles, the docs engine, the build |

`npm run sync` never overwrites the site's half (`.gitattributes`).

## Commands

| Command | |
| --- | --- |
| `npm run dev` | The site, with the docs rendered as the build writes them. |
| `npm run check` | Lint, types, build, the docs' links. Run it before every push; CI runs the same. |
| `npm run build` | The static site, in `dist/`. |
| `npm run preview` | Serve `dist/`. |
| `npm run sync` | In a site: merge the template's updates, then check. A site in a folder of a larger repository takes them as a patch from `sitekit.synced` ([Updating](content/docs/sync.md)). |

## Layout

`src/` follows Feature-Sliced Design, and `npm run lint` enforces it:

```text
src/
├─ app/        the entries (landing, docs, kit), the <head>, sitemap and llms.txt
├─ pages/      landing, docs, kit
├─ widgets/    nav, hero, loop (the cards), roster (the docs' index), releases, closing, footer
├─ features/   install-command, film (the terminal recording)
├─ entities/   doc: markdown read, checked and rendered at build time
└─ shared/     ui (the kit's primitives), styles (the tokens), lib, config (the content's types)
```

## Documentation

The docs are this site's own content: `content/docs/`, or `/docs` when it runs. Start with
[Getting started](content/docs/getting-started.md). The design system, every token and component
as the pages draw them, is at `/kit`.

## Changing the template

A change here reaches every site at its next `npm run sync`. Keep `content/` an honest example of
every field, add a line to [CHANGELOG.md](CHANGELOG.md), and under **Migration** say what a site
must do when a change asks something of its content.
