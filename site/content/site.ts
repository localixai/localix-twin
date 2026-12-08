import type { SiteConfig } from '@/shared/config';

// What the site knows about itself: the product's name, where the site is to be published, the
// repository, how twin is installed.
const GITHUB = 'https://github.com/localixai/localix-twin';
const URL = 'https://twin.localix.ai';
const DESCRIPTION =
  'A second computer for your agent, or for you: macOS and Linux virtual machines, Android and iPhone on your Mac that an agent can see, click, type into and run commands in, while you keep your own screen. Any other system, Windows included, is driven by its screen.';

const site: SiteConfig = {
  name: 'localix-twin',
  // The family's pattern, "<Product>: <its line>".
  title: 'localix-twin: a second computer for your agent, or for you',
  description: DESCRIPTION,
  url: URL,
  github: GITHUB,
  // The binary first (the engine), then the plugin, its first client.
  install: [
    [
      'Install twin',
      'mkdir -p ~/.local/bin && curl -fsSL \\\n  https://github.com/localixai/localix-twin/releases/latest/download/twin-macos-arm64.tar.gz |\n  tar -xz -C ~/.local/bin',
    ],
    [
      'Claude Code',
      'claude plugin marketplace add localixai/plugins\nclaude plugin install localix-twin@localix-lab',
    ],
  ],
  image: {
    path: '/og.png',
    alt: 'localix-twin: a macOS twin started from a terminal, ready for commands in about 16 seconds',
  },
  bar: {
    links: [
      { label: 'Docs', href: '/docs' },
      { label: 'Changelog', href: `${GITHUB}/blob/main/CHANGELOG.md` },
      { label: 'GitHub', href: GITHUB },
    ],
    action: { label: 'Install', href: '/#start' },
  },
  maker: { label: 'Localix Lab', href: 'https://localix.ai' },
  support: { label: 'Buy us a coffee', href: 'https://buymeacoffee.com/localix' },
  footer: {
    note: 'localix-twin is MIT-licensed.',
    links: [
      { label: 'Docs', href: '/docs' },
      { label: 'GitHub', href: GITHUB },
      { label: 'Changelog', href: `${GITHUB}/blob/main/CHANGELOG.md` },
    ],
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
