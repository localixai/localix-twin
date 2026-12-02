# What is where

The repository has two halves: the site's own files, which the template never overwrites, and the template's, which every site shares.

## Whose file it is

| Path | Owner | What it holds |
| --- | --- | --- |
| `content/` | the site | `site.ts`, `landing.ts`, `theme.css`, `docs/` with its `nav.ts`, and `pages/` (pages outside the docs) |
| `public/` | the site | static files, served as they are |
| `README.md` | the site | the repository's own readme |
| `src/` | the template | components, styles, the docs engine |
| `scripts/`, `*.html`, the configs | the template | the build, the checks, the sync |

`.gitattributes` records the first three: when [`npm run sync`](sync.md) merges the template and both sides changed one of them, the site's version is kept.

## The layers of `src/`

`src/` follows Feature-Sliced Design. A layer imports only from the layers under it, never from a neighbour in its own layer, and only through a slice's `index.ts`; `npm run lint` fails on anything else.

```text
src/
├─ app/        the entries: the landing's, the docs', the kit's; the <head>; sitemap and llms.txt
├─ pages/      landing, docs, kit
├─ widgets/    nav, hero, loop (the cards), roster (the docs' index), releases, closing, footer
├─ features/   install-command, film (the terminal recording)
├─ entities/   doc: markdown read, checked and rendered at build time
└─ shared/     ui (the kit's primitives), styles (the tokens), lib, config (the content's types)
```

## How a page is made

- **The landing** is React, rendered to HTML at build time and hydrated in the browser, so its text is there before any script runs.
- **A docs page** is whole HTML from the build with no React in the browser: one small script adds the code blocks' Copy, switches tabs and marks the section being read. The markdown is drawn by [flowdown](https://github.com/localixai/flowdown) when the site is built.
- **The UI kit** at `/kit` is static HTML too, with the install command mounted over it.

Nothing a browser loads may import `entities/doc`, the markdown engine; the lint checks that as well.

## Adding to the template

A new landing section is a field of `LandingContent` in `src/shared/config/types.ts`, a widget under `src/widgets/`, and a line in `src/pages/landing/LandingPage.tsx`. Copy never lives in a component: it comes from `content/`. A new primitive goes in `src/shared/ui`, is exported from its `index.ts`, and gets a specimen on [the kit page](ui-kit.md).

In a site, prefer `content/theme.css` or a new slice over editing a template file: a file both sides changed is a merge conflict at the next sync.
