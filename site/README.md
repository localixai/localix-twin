# The site

[localix.ai/twin](https://localix.ai/twin): the landing page and the docs of localix-twin, as a
folder of its repository; twin.localix.ai redirects there. It was made from the [llx-sitekit](https://github.com/rsaryev/llx-sitekit)
template (`sitekit.synced` in `package.json` is the commit it was last synced with) and keeps the template's
layout, so [AGENTS.md](AGENTS.md) here holds for every change in this folder.

```sh
cd site
npm install
npm run dev          # http://localhost:5173
npm run check        # the layers, the types, the build, the docs' standard
```

## What is whose

| Path | Owner | |
| --- | --- | --- |
| `content/` | the site | `site.ts` (name, address, install, structured data), `landing.ts` (the landing's words and pictures), `docs/` (the pages and `nav.ts`), `theme.css` |
| `public/` | the site | the icons, the link-preview picture, the film and its poster, the pictures of twins, `llms.txt`, `robots.txt` |
| `scripts/og-card.html`, `og-mac.jpg`, `og.mjs` | the site | the link-preview picture, `public/og.png` |
| `src/`, the other `scripts/`, the configs | the template | change one only where the site cannot say it in `content/` |

## Keep in step

- **The docs are the README's reference**, arranged to be read. A change of a command, a flag or
  a number in the repository's README or `docs/CONTRACT.md` changes its page here too.
- **The numbers** are the measured ones of the repository's CHANGELOG and map: boot, memory,
  `twin sh`, screenshots.
- **The commands page has every command**: a test beside the grammar (`crates/app/src/cli_tests.rs`)
  fails when `docs/commands.md` leaves one out, or one of its flags.
- **The pictures and the film** are real twins, taken with `twin screenshot` and `twin record`.

## The film

`public/film.mp4` is a run in a macOS twin, recorded by `twin` itself: the acts are a list of
steps, and the live camera follows them.

```sh
twin record start <twin> --to <dir> --camera
twin do <twin> steps.json
twin record stop <twin>                      # prints the recording and its film
```

The page has the film scaled to 1600 pixels wide at 30 frames a second, with no sound, and its
first frame as `film-poster.webp`. A new film of another shape also changes `width`, `height` and
`label` in `content/landing.ts`.

## Publishing

A push to `main` that changes `site/` or `CHANGELOG.md` publishes the site:
`.github/workflows/site.yml` runs `npm run check` here and sends `dist/` to Cloudflare Pages.
