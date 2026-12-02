import type { Block, Card, LandingContent, Media, Tone } from '@/shared/config';

// The landing's words. The design is the template's; this file is the site's.
const DOCS = '/docs';
const GITHUB = 'https://github.com/rsaryev/llx-sitekit';

const shell = (text: string): Block => ({ lang: 'shell', text });
const out = (text: string, tone: Tone = 'hi'): Block => ({ out: text, tone });
const terminal = (blocks: Block[]): Media => ({ kind: 'terminal', blocks });

const CARDS: Card[] = [
  {
    tag: 'Content',
    title: 'A site is its content folder',
    text: 'The name, the landing and the docs live in `content/`; pictures and recordings in `public/`. Everything else is the template, and a site never has to open it.',
    links: [{ href: `${DOCS}/getting-started`, label: 'Getting started' }],
    media: terminal([
      {
        grid: [
          [['hi', 'content/site.ts'], ['dim', 'the name, the address, the install command']],
          [['hi', 'content/landing.ts'], ['dim', 'the headline, the cards, the steps']],
          [['hi', 'content/docs/*.md'], ['dim', 'a page each, listed in nav.ts']],
          [['hi', 'content/theme.css'], ['dim', 'the tokens this site changes']],
          [['hi', 'public/'], ['dim', 'the favicon, the link preview, recordings']],
        ],
      },
    ]),
  },
  {
    tag: 'Content',
    title: 'Docs from plain markdown',
    text: 'A page is a file. Its title is its first heading, its description its first paragraph. Every page is written as HTML at build time, with a sitemap, `llms.txt` and link previews.',
    links: [{ href: `${DOCS}/writing-docs`, label: 'Writing docs' }],
    media: terminal([
      shell('$ npm run build'),
      out('prerendered dist/index.html and 10 docs pages', 'dim'),
      {
        grid: [
          [['ok', 'dist/index.html'], ['dim', 'the landing, readable before any script runs']],
          [['ok', 'dist/docs/*.html'], ['dim', 'each page whole, no JavaScript framework']],
          [['ok', 'dist/sitemap.xml'], ['dim', 'every page, for crawlers']],
          [['ok', 'dist/llms.txt'], ['dim', 'every page, for models']],
        ],
      },
    ]),
  },
  {
    tag: 'Checks',
    title: 'A broken link fails the build',
    text: 'The build reads every link in the docs: a page that is not there, a heading that was renamed, a file left out of the menu. It names the file and what is wrong.',
    links: [{ href: `${DOCS}/checks`, label: 'What is checked' }],
    media: terminal([
      shell('$ npm run check'),
      out("The docs' markdown has problems:", 'bad'),
      out('  content/docs/deploy.md: sync.md#updating (no such heading)'),
      out('  content/docs/draft.md: neither a page in nav.ts nor unlisted there'),
      shell('$ echo $?\n1'),
    ]),
  },
  {
    tag: 'Updates',
    title: 'One merge brings every improvement',
    text: 'A site keeps the template as a git remote. `npm run sync` merges what changed and runs the checks; where both sides touched a content file, the site’s version is kept.',
    links: [{ href: `${DOCS}/sync`, label: 'How sync works' }],
    media: terminal([
      shell('$ npm run sync'),
      out('From github.com/rsaryev/llx-sitekit', 'dim'),
      out(' * branch            main       -> FETCH_HEAD', 'dim'),
      out("Merge made by the 'ort' strategy.", 'dim'),
      out('layers ok: 51 modules', 'ok'),
      out('prerendered dist/index.html and 10 docs pages', 'ok'),
      out('sync: merged 4f1c2ab; CHANGELOG.md says what changed'),
    ]),
  },
  {
    tag: 'Design',
    title: 'One design system, shown as it is',
    text: 'Colour, type and shape are custom properties; a site changes the ones it needs in `content/theme.css`. The UI kit page draws every token and component with the code the pages use.',
    links: [{ href: '/kit', label: 'The UI kit' }],
    media: terminal([
      {
        lang: 'shell',
        text: '$ cat content/theme.css',
      },
      out(':root {'),
      out('  --black: #0b0d12;', 'acc'),
      out('  --card: #12151c;', 'acc'),
      out('  --radius: 8px;', 'acc'),
      out('}'),
      out('contrast is measured on /kit: --muted 6.0:1 AA', 'dim'),
    ]),
  },
];

const landing: LandingContent = {
  hero: {
    title: { chip: 'One', after: '', rest: 'site template for every llx project' },
    lede: 'A landing page and docs, static and fast. Write the content in `content/`, keep the design, and take each improvement of the template with `npm run sync`.',
    under: 'Built with Vite, React and TypeScript. Read the [docs](/docs) or open the [UI kit](/kit).',
    film: {
      src: '/demo.cast',
      label:
        'A site made from the template at a shell: the repository is cloned, npm run dev serves it, npm run check lints and builds it and prerenders the docs, and npm run sync merges the template’s updates',
    },
  },
  loop: {
    title: 'Yours is the content, the rest is shared',
    aside: 'Five things the template does',
    cards: CARDS,
  },
  docs: { title: 'Documentation' },
  releases: { title: 'Releases', more: { label: 'Full changelog', href: `${GITHUB}/blob/main/CHANGELOG.md` } },
  closing: {
    title: 'Start a site',
    aside: 'Free · MIT license',
    steps: [
      { title: 'Clone the template', text: 'Make a repository from it with `git clone`, or with GitHub’s “Use this template”.' },
      { title: 'Run it', text: '`npm install`, then `npm run dev`: the landing and the docs, served from your machine.' },
      { title: 'Make it yours', text: 'Replace what is in `content/`: the name, the landing’s words, the docs. Take updates with `npm run sync`.' },
    ],
    links: [
      { label: 'Get started', href: `${DOCS}/getting-started` },
      { label: 'Source on GitHub', href: GITHUB },
    ],
  },
};

export default landing;
