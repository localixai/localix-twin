import type { SiteConfig } from '@/shared/config';

// What the site knows about itself. Replace every value: the name, where it is published, the
// repository, how the product is installed.
const GITHUB = 'https://github.com/rsaryev/llx-sitekit';
const DESCRIPTION =
  'llx-sitekit is the landing page and documentation site every llx project starts from: write the content, keep the design, and take each improvement of the template with one merge.';

const site: SiteConfig = {
  name: 'sitekit',
  title: 'llx-sitekit — the landing and docs template',
  description: DESCRIPTION,
  url: 'https://sitekit.llx.sh',
  github: GITHUB,
  install: [
    ['git', 'git clone https://github.com/rsaryev/llx-sitekit my-site'],
    ['GitHub CLI', 'gh repo create my-site --template rsaryev/llx-sitekit --clone'],
  ],
  image: { path: '/og.png', alt: 'llx-sitekit: the landing and docs template, with a site made from it in three commands' },
  bar: {
    links: [
      { label: 'Docs', href: '/docs' },
      { label: 'UI kit', href: '/kit' },
      { label: 'Changelog', href: `${GITHUB}/blob/main/CHANGELOG.md` },
      { label: 'GitHub', href: GITHUB },
    ],
    action: { label: 'Start a site', href: '/#start' },
  },
  footer: {
    note: 'llx-sitekit is MIT-licensed and open source.',
    links: [
      { label: 'Docs', href: '/docs' },
      { label: 'UI kit', href: '/kit' },
      { label: 'GitHub', href: GITHUB },
      { label: 'Changelog', href: `${GITHUB}/blob/main/CHANGELOG.md` },
    ],
  },
  llms: '> llx-sitekit is a template for a product site: a landing page and docs, static, built with Vite and React.',
};

export default site;
