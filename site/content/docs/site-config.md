# The site's config

`content/site.ts` is what the whole site knows about itself. Every page reads it: the bar, the footer, the `<head>`, the sitemap.

```ts
import type { SiteConfig } from '@/shared/config';

const site: SiteConfig = {
  name: 'example',
  title: 'example — what it is, in a line',
  description: 'One or two sentences: the meta description and the link preview.',
  url: 'https://example.com',
  github: 'https://github.com/you/example',
  install: [['curl', 'curl -fsSL https://example.com/install | sh']],
  image: { path: '/og.png', alt: 'What the picture shows' },
  footer: { note: 'example is MIT-licensed.', links: [{ label: 'Docs', href: '/docs' }] },
  llms: '> example is … in a sentence.',
};

export default site;
```

## Fields

| Field | Used for |
| --- | --- |
| `name` | The suffix of every docs page's title, and what a screen reader is told. It is not drawn in the bar. |
| `title` | The landing's `<title>` and its link preview. |
| `description` | The meta description and the link preview's text. |
| `url` | Where the site is published, with no trailing slash: canonical URLs, the sitemap, `llms.txt`. |
| `github` | The product's repository: where "Edit this page" and a docs link to a repository file go. |
| `source` | Optional. The repository of the site's sources when it is not the product's: where "Edit this page" goes. |
| `install` | The install command, a `[label, command]` pair for each way in. One pair shows a plain block; several show tabs. |
| `bar` | The bar over every page: `links`, on the right, and an optional `action`, the one filled pill after them (the closing's address is `/#start`). On a phone only the first link and the action show. |
| `image` | The 1200×630 picture link previews show, under `public/`, and its text alternative. |
| `footer` | The footer's note and links. |
| `maker` | Optional. Who makes the product, `{ label, href }`: signed first in the footer, before its note, and linking to the page of everything they make. |
| `support` | Optional. A tip page, `{ label, href }`: a cup in the bar after its links (on a phone too) and the last of the footer's links, with the cup. `label` is the footer's words and what a screen reader is told of the cup. |
| `analytics` | Optional. Usage statistics: Google Analytics 4 behind a visitor's yes, `{ ga4, notice, privacy? }` (see [Usage statistics](analytics.md)). |
| `jsonLd` | Optional. More schema.org fields for the landing's structured data. |
| `indexnow` | Optional. An IndexNow key (8 to 128 letters, digits and dashes). The build serves it at `/<key>.txt`; a ping to `api.indexnow.org` naming the site's pages and that key then tells Bing, Yandex and the other IndexNow engines they changed. Google does not take IndexNow: its sitemap is read from Search Console. |
| `llms` | The opening line of `llms.txt`. |

The fields are typed (`src/shared/config/types.ts`): a missing or misspelled one fails `npm run check`.

## Static files

`public/` is served as it is. A site replaces `favicon.png` (64×64), `apple-touch-icon.png` (512×512, opaque: a phone scales it down, and a service that takes it as the site's picture keeps it sharp) and `og.png` (1200×630, drawn from `og-card.html` with a headless browser), and keeps `robots.txt` pointing at its own sitemap. `public/llms.txt` is the site's own introduction for models; the build appends the list of docs pages to it.
