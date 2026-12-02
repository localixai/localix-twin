# The site

twin.localix.ai (not published yet): the landing page and the docs of localix-twin, as a folder
of its repository. It was made from the [llx-sitekit](https://github.com/rsaryev/llx-sitekit)
template (its commit `87286d2`, `sitekit.synced` in `package.json`) and keeps the template's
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
| `content/` | the site | `site.ts` (name, address, install, structured data), `landing.ts` (the landing's words and its terminals), `docs/` (the pages and `nav.ts`), `theme.css` |
| `public/` | the site | the icons, the link-preview picture, the demo recording, the twin's screenshot, `llms.txt`, `robots.txt` |
| `scripts/record-demo.exp`, `polish-cast.py` | the site | how the demo is recorded: a real terminal session with `twin`, never a staged one |
| `scripts/og-card.html`, `og.mjs` | the site | the link-preview picture, `public/og.png` |
| `src/`, the other `scripts/`, the configs | the template | change one only where the site cannot say it in `content/` |

## Keep in step

- **The docs are the README's reference**, arranged to be read. A change of a command, a flag or
  a number in the repository's README or `docs/CONTRACT.md` changes its page here too.
- **The numbers** are the measured ones of the repository's CHANGELOG and map: boot, memory,
  `twin sh`, screenshots.
- **The terminals** show what `twin` printed when it ran (the comment at the top of
  `landing.ts` says which run); `public/screen.jpg` is a real `twin screenshot`.

## Recording the demo

```sh
cp ../target/release/twin /tmp/twin-demo/bin/twin    # a signed release build
asciinema rec --headless --window-size 96x26 -c "expect scripts/record-demo.exp /tmp/twin-demo/bin" raw.cast
node scripts/cast-pace.mjs raw.cast public/demo.cast content/demo.pace.json
```

The run needs the `tahoe-dev` image and no twin named `work`. The template's `cast-pace.mjs`
keeps every line and every time `twin` printed and sets the pace: keys typed one by one, a beat
before Enter, a pause to read each result, the boot and the shutdown as short waits.
`content/demo.pace.json` names the four chapters and the command whose lines arrive a second
apart. It ends by naming the frame's shape; `--film-aspect` in `content/theme.css` is that value.

## Publishing

Not published yet. To publish: a Cloudflare Pages project, the DNS name, and a workflow at the
repository's root (`.github/workflows/site.yml`, as tokendoctor's) that runs `npm run check` in
`site/` and deploys `dist/`.
