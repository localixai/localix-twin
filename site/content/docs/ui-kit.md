# The UI kit

`/kit` is the design system as it is in force on the site: every token and every component, drawn by the code the pages use, with the site's theme applied. It is for the people who build the site, so it is kept out of search results and the sitemap.

## What it shows

- **Colour**: surfaces, text and code colours, each with its value and, for text, its measured contrast.
- **Type**: the three families and the scale, each step set in itself.
- **Shape and motion**: the radius, the gutter, the easing.
- **Components**: the headline, the install command, the panel and its blocks, the card, links and icons, the docs' cards and pager, and prose.

Because the specimens are the components themselves, the page cannot drift from the site: a change to a stylesheet shows there at once.

## The primitives

`src/shared/ui` holds what any layer may use:

| Export | What it is |
| --- | --- |
| `Panel` | What a program printed, from blocks: `shell`, `json`, `out`, `grid`, `ui`. |
| `Tokens` | One highlighted line of code. |
| `GitHubIcon`, `Copy`, `Check` | Icons, in the text's colour. |

Larger pieces live in their own layer: `InstallCommand` in `features/`, the bar, the hero, the cards, the docs' index, the releases, the closing and the footer in `widgets/`.

## What the kit holds to

- **Keyboard.** Everything pressable is a link or a button, reachable by Tab, with one visible focus ring. The install command's tabs are one stop, moved through with the arrows, Home and End. A panel that scrolls sideways can be focused and scrolled.
- **Screen readers.** A panel and a recording say what they show; an icon alone has a label; "Copied" is announced.
- **Touch.** Targets are at least 44 px in the bar and 36 px elsewhere.
- **Motion.** One entrance, once. With `prefers-reduced-motion` nothing moves and the recording shows its last frame.
- **Small screens.** Every page is one column at 390 px with no sideways scroll; tables and panels scroll inside their own frame.
- **No script.** The landing and the docs read the same with JavaScript off.

## Adding a component

Put it in its layer, style it with tokens only, export it from its slice's `index.ts`, and add a specimen to `src/pages/kit/Components.tsx`. Then look at `/kit` at a phone's width.
