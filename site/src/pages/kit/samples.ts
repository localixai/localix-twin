import type { Block, Card, Place, RelatedItem } from '@/shared/config';

/** The kit's specimens. They are the template's, not a site's content: a site's copy never
 *  changes what the kit shows, only its theme does. */
export const ONE_WAY: [string, string][] = [['npm', 'npm create example@latest']];
export const THREE_WAYS: [string, string][] = [
  ['curl', 'curl -fsSL https://example.com/install | sh'],
  ['brew', 'brew install example'],
  ['npm', 'npm install -g example'],
];

export const BLOCKS: { name: string; text: string; blocks: Block[] }[] = [
  {
    name: 'shell',
    text: 'A session: lines that start with `$` are commands and are highlighted, the rest is output.',
    blocks: [{ lang: 'shell', text: '$ example build --target web "src/**/*.ts" > build.log\n$ echo $?\n0' }],
  },
  {
    name: 'json',
    text: 'Data, highlighted.',
    blocks: [{ lang: 'json', text: '{\n  "status": "done",\n  "files": 12,\n  "cached": true\n}' }],
  },
  {
    name: 'grid',
    text: 'A table in real columns, aligned per column (`align: "rll"`), each cell with a tone of its own.',
    blocks: [
      {
        grid: [
          [['dim', '0'], ['ok', 'done'], ['dim', 'everything passed']],
          [['dim', '1'], ['bad', 'failed'], ['dim', 'a check did not pass']],
          [['dim', '130'], 'interrupted', ['dim', 'stopped by a signal']],
        ],
        align: 'rll',
      },
    ],
  },
  {
    name: 'ui and out',
    text: 'A drawn screen, part by part, and single lines of output. The tones: plain, `dim`, `hi`, `ok`, `bad`, `acc`, `sel`.',
    blocks: [
      { ui: [[['sel', '❯ '], ['hi', 'Deploy to production'], ['dim', '  enter']], [['', '  '], ['', 'Deploy a preview']], [['', '  '], ['dim', 'Cancel']]] },
      { out: '3 checks passed', tone: 'ok' },
      { out: '1 warning: the bundle grew by 4 kB', tone: 'acc' },
      { out: 'took 1.8 s', tone: 'dim' },
    ],
  },
];

export const CARD: Card = {
  tag: 'For whom',
  title: 'A card says one thing',
  text: 'Words on the left, what shows them on the right: a drawn terminal, a picture, a clip or a recording. Code in the text is marked with backticks, like `--flag`.',
  links: [{ label: 'A link to more', href: '#card' }],
  media: { kind: 'terminal', blocks: [{ lang: 'shell', text: '$ example check\n' }, { out: 'ok  12 files, 0 problems', tone: 'ok' }] },
};

/** The usage statistics card's words on a site that has not set its own. */
export const CONSENT = {
  notice: 'We count visits with Google Analytics, only with your yes, to see which pages help.',
  privacy: '#consent',
};

export const PROSE = `## A second-level heading

A paragraph of a docs page, with **strong words**, a [link](#prose), and \`inline code\` such as
\`--dry-run\`. It keeps to a measure a line is easy to follow in.

### A third-level heading

- A list item.
- Another, with \`code\`.

1. A numbered step.
2. The next one.

\`\`\`sh
# a code block, with its language and a Copy
npm run build -- --mode production
\`\`\`

\`\`\`ts title="content/site.ts"
// any common language is highlighted at build time
const site: SiteConfig = { name: 'sitekit', url: 'https://example.com' };
\`\`\`

> [!NOTE]
> A callout, written as GitHub writes it.

| Option | Default | What it does |
| --- | --- | --- |
| \`--port\` | \`5173\` | Where the dev server listens. |
| \`--open\` | off | Opens the browser once it is up. |
`;

const PICTURE = { src: '/og.png', alt: 'The site\'s card, standing in for a picture of the product', width: 1200, height: 630 };
/** Four places, as a product that runs in an app, an editor, a browser and a phone lists them. */
export const PLACES: { title: string; aside: string; items: Place[] } = {
  title: 'Wherever you work',
  aside: 'Four places, one product',
  items: [
    { name: 'The app', text: 'The whole product in a window of its own.', label: 'Download', href: '#places', image: PICTURE },
    { name: 'The editor', text: 'The same thing beside your code.', label: 'Install', href: '#places', image: PICTURE },
    { name: 'The browser', text: 'Beside any page, in the side panel.', label: 'Add it', href: '#places', image: PICTURE },
    { name: 'The phone', text: 'In your pocket, on your own machine.', label: 'Get it', href: '#places', image: PICTURE },
  ],
};

/** Contextual links to sibling products, shown above the closing steps. */
export const RELATED: RelatedItem[] = [
  { name: 'Sibling CLI', text: 'Run the same workflows from your terminal and CI.', href: '#related', label: 'Explore' },
  { name: 'Shared library', text: 'The streaming parser behind the desktop and web apps.', href: '#related', label: 'Read docs' },
  { name: 'Plugins hub', text: 'Extensions that share settings and session history.', href: '#related', label: 'Browse' },
];
