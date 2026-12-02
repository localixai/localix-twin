# The landing

`content/landing.ts` holds the landing's words, a field a section: the hero, the cards, the docs' index, the releases, and the closing. The layout, the type and the motion are the template's.

## The hero

```ts
hero: {
  title: { chip: 'Fast', after: ',', rest: 'and everything after it' },
  lede: 'What it is and who it is for. `code` between backticks is drawn as code.',
  under: 'macOS and Linux · MIT · [Docs](/docs)',
  film: { src: '/demo.cast', label: 'What the recording shows, in words' },
},
```

- `title.chip` is the first word, on a white chip; `after` is what follows it unbroken, such as a comma. Leave `chip` out for a plain headline.
- `lede` and `under` take backticks for code and `[links](/docs)`; nothing else is read, so the content stays plain text.
- `film` is optional: a terminal recording in asciinema's v3 format under `public/`. It plays when it comes into view, and its markers become chapters under it. `label` is what a screen reader is told it shows. Record one with `asciinema rec --format asciicast-v3 demo.cast`. It is played by xterm.js, loaded after the page; its colours are the `--ansi-*` tokens.

The install command under the lede is `install` from [the site's config](site-config.md). Give the hero `links` (`[{ label, href }]`) to show them as actions in its place instead, the first one filled; the install steps then stay in the closing.

## The cards

```ts
loop: {
  title: 'One heading for all of them',
  aside: 'A short line at its right',
  cards: [
    {
      tag: 'In CI',
      title: 'A card says one thing',
      text: 'Words on the left, with `code` where it helps.',
      links: [{ label: 'The guide', href: '/docs/ci' }],
      media: { kind: 'terminal', blocks: [{ lang: 'shell', text: '$ example check\nok' }] },
    },
  ],
},
```

A card is a claim and what shows it. `tag`, `links` and `media` are optional; a card with no `media` is words alone, across its whole width. `media` is one of four kinds:

| `kind` | What it draws | Fields |
| --- | --- | --- |
| `terminal` | What a program printed, drawn from blocks. | `blocks`, and `label` for a screen reader |
| `image` | A screenshot or a diagram from `public/`; a click opens the picture whole. | `src`, `alt`, `width`, `height` |
| `video` | A short silent clip, played while it is in view; with reduced motion it waits for its controls. | `src`, `label`, `width`, `height`, `poster` |
| `film` | A terminal recording (asciinema v3), as the hero's. | `src`, `label` |

`width` and `height` are the file's size in pixels: they hold the picture's room before it loads, so the page does not jump.

A terminal's blocks, one after another:

| Block | What it draws |
| --- | --- |
| `{ lang: 'shell', text }` | A session: lines that start with `$` are commands, highlighted; the rest is output. |
| `{ lang: 'json', text }` | Data, highlighted. |
| `{ out, tone }` | One line of output in a tone. |
| `{ grid, align }` | A table in real columns. A cell is a string or `[tone, text]`; `align` is `l` or `r` for each column. |
| `{ ui }` | A drawn screen: lines of `[tone, text]` parts. |

The tones are `dim`, `hi`, `ok`, `bad`, `acc` and `sel`; `''` is plain. Green and red (`ok`, `bad`) are for a status, never for decoration. [The UI kit](ui-kit.md) shows each block and tone.

The cards stack: each sticks under the bar while the next slides over it. Keep a terminal to about a dozen lines so a whole card fits.

## The docs and the releases

```ts
docs: { title: 'Documentation' },
releases: { title: 'Releases', more: { label: 'Full changelog', href: 'https://github.com/you/product/blob/main/CHANGELOG.md' } },
```

Both are optional, and both are filled from the repository's files as the site is built.

- `docs` draws the docs as an index: a column for each group of `content/docs/nav.ts`, a row for each page, by its title.
- `releases` draws the five latest releases of `CHANGELOG.md` at the repository's root. A release is a `## 1.2.0` heading (`## [1.2.0] - 2026-01-31` gives it a date); its first paragraph is what the row says, and its list items are counted. With no changelog, or none of its headings a version, the section is not drawn.

## The closing

```ts
closing: {
  title: 'Start in three steps',
  aside: 'Free · MIT license',
  steps: [
    { title: 'Install', text: 'One line, with `code` where it helps.' },
    { title: 'Sign in', text: 'What to do next.' },
  ],
  links: [{ label: 'Read the docs', href: '/docs' }],
},
```

The steps are numbered and stand side by side; the links under them are pills, the first one filled. The section's address is `/#start`, where the bar's action goes.
