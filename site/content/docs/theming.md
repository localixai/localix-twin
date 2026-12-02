# Theming

The design is a set of custom properties. A site changes its look in one file of its own, `content/theme.css`, which is loaded last on every page and never touched by a sync.

## Change a token

```css
/* content/theme.css */
:root {
  --black: #0b0d12;
  --card: #12151c;
  --radius: 8px;
}
```

Open [`/kit`](ui-kit.md) while you do: it lists every token with its value in force, and measures each text colour's contrast on the ground it is used on.

## The tokens

| Token | What it is |
| --- | --- |
| `--black` | The page. |
| `--card`, `--raised` | A raised surface, and inline code on one. |
| `--panel`, `--panel-text`, `--bright` | A terminal's screen, its text, and what it marks bold. |
| `--ansi-0` … `--ansi-15` | A terminal's sixteen colours, as a recording uses them: black, red, green, yellow, blue, magenta, cyan, white, then the bright eight. |
| `--code` | A code block in the docs. |
| `--white`, `--soft`, `--muted` | Text in three steps: headings and body, secondary, labels. |
| `--faint`, `--line`, `--line-strong` | Borders and hairlines. Never text. |
| `--radius` | The corner of cards, menus and code blocks. |
| `--gutter` | The page's side margin. |
| `--display`, `--text`, `--mono` | The three font families. |
| `--step-s`, `--step-1`, `--step-3` | The type scale around the body's 1rem. |
| `--ease-out` | The curve of every entrance. |
| `--tk-*` | Code colours, and `--tk-ok` and `--tk-bad` for a status. |

They are defined in `src/shared/styles/global.css` and `syntax.css`.

## Rules worth keeping

- **Contrast.** Text is at least 4.5:1 on its ground (WCAG AA). The kit page says `fails AA` beside a colour that is not.
- **Colour means something.** Green and red are for done and wrong. A brand colour belongs on `--white`'s role or in a picture, not on status tokens.
- **The meta colour.** `index.html`, `docs.html` and `kit.html` carry `theme-color`; change it with `--black`.

## Fonts

The fonts are variable WOFF2 files in `public/fonts/`, preloaded by each page. To change one, replace its file and keep the name, or add a `@font-face` to `content/theme.css` and point `--display`, `--text` or `--mono` at it.

## More than tokens

`content/theme.css` is ordinary CSS and may restyle a class. That couples the site to the template's markup, so prefer a token; where a component needs to change for every site, change the template.
