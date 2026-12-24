import type { SiteConfig } from '@/shared/config';

// What the site knows about itself: the product's name, where the site is to be published, the
// repository, how twin is installed.
const GITHUB = 'https://github.com/localixai/localix-twin';
const URL = 'https://localix.ai/twin';
const DESCRIPTION =
  'Give your AI agent its own screen: macOS and Linux VMs, Android emulators and iOS simulators on your own Mac, driven by commands or MCP. Free, MIT.';

const site: SiteConfig = {
  name: 'localix-twin',
  // The family's pattern, "<Product>: …", here in the words people search for; the line is the page's own.
  title: 'localix-twin: virtual machines and phones for AI agents',
  description: DESCRIPTION,
  url: URL,
  github: GITHUB,
  // The binary first (the engine), then the plugin, its first client.
  install: [
    [
      'Install twin',
      'curl -fsSL https://raw.githubusercontent.com/localixai/localix-twin/main/install.sh | sh',
    ],
    [
      'Claude Code',
      'claude plugin marketplace add localixai/localix-twin\nclaude plugin install localix-twin@localix-twin',
    ],
  ],
  image: {
    path: '/og.png',
    alt: 'localix-twin: a macOS twin started from a terminal, ready for commands in about 16 seconds',
  },
  bar: {
    brand: { parent: { label: 'Localix', href: 'https://localix.ai' }, label: 'Twin' },
    links: [
      { label: 'Docs', href: '/docs' },
      { label: 'Changelog', href: `${GITHUB}/blob/main/CHANGELOG.md` },
      { label: 'GitHub', href: GITHUB },
    ],
    action: { label: 'Install', href: '/docs/getting-started#install-twin' },
  },
  maker: { label: 'Localix Lab', href: 'https://localix.ai' },
  support: { label: 'Buy us a coffee', href: 'https://buymeacoffee.com/localix' },
  footer: {
    note: 'MIT-licensed',
    links: [
      { label: 'Docs', href: '/docs' },
      { label: 'GitHub', href: GITHUB },
      { label: 'Changelog', href: `${GITHUB}/blob/main/CHANGELOG.md` },
    ],
    ecosystem: {
      links: [
        { label: 'Code', href: 'https://localix.ai/code' },
        { label: 'CLI', href: 'https://localix.ai/cli' },
        { label: 'Plugins', href: 'https://github.com/localixai/plugins' },
        { label: 'flowdown', href: 'https://localix.ai/flowdown' },
        { label: 'flowschema', href: 'https://github.com/localixai/flowschema' },
        { label: 'flowapi', href: 'https://github.com/localixai/flowapi' },
        { label: 'Grammar', href: 'https://github.com/localixai/localix-grammar' },
        { label: 'Privacy', href: 'https://localix.ai/privacy' },
        { label: 'X', href: 'https://x.com/localixai' },
      ],
    },
  },
  // The landing's WebSite gets these: what it is, beyond a page about it.
  jsonLd: {
    mainEntity: {
      '@type': 'SoftwareApplication',
      '@id': `${URL}/#app`,
      name: 'localix-twin',
      applicationCategory: 'DeveloperApplication',
      applicationSubCategory: 'Virtual machines for agents',
      operatingSystem: 'macOS on Apple silicon',
      url: `${URL}/`,
      description: DESCRIPTION,
      image: `${URL}/og.png`,
      license: 'https://opensource.org/licenses/MIT',
      isAccessibleForFree: true,
      offers: { '@type': 'Offer', price: '0', priceCurrency: 'USD' },
      codeRepository: GITHUB,
      sameAs: [GITHUB],
      author: { '@type': 'Organization', name: 'Localix Lab', url: 'https://localix.ai' },
    },
    inLanguage: 'en',
  },
  // Usage statistics: Google Analytics 4, only after a visitor's yes (the lab's one property).
  analytics: {
    ga4: 'G-Q8WCW7ZLDD',
    notice: 'We count visits with Google Analytics, only with your yes, to see which pages help.',
    privacy: 'https://localix.ai/privacy',
  },
  // IndexNow: the lab's one key, on every site (lab-seo indexnow announces their pages).
  indexnow: '11254c49281269eef603b4537b75fb4c',
  llms: `> ${DESCRIPTION}`,
};

export default site;
