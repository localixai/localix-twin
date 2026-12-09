import type { LandingContent } from '@/shared/config';

// The landing's words. The design is the template's; this file is the site's. The landing is kept
// short on purpose: what twin is, one picture, and the way in; everything else is in the docs.
// The picture is four twins running at once on one Mac, each pictured by `twin screenshot`.
const DOCS = '/docs';
const GITHUB = 'https://github.com/localixai/localix-twin';

const landing: LandingContent = {
  hero: {
    title: { before: 'A second', chip: 'Mac', rest: 'for your agent' },
    lede: 'A clean, isolated macOS, Linux, Android or iPhone on your Mac that your agent can see, click, type into and run commands in. Your own screen stays yours.',
    links: [
      { label: 'Get started', href: `${DOCS}/getting-started` },
      { label: 'GitHub', href: GITHUB },
    ],
    under: 'Free and open source. One binary, an MCP server and a Claude Code plugin.',
    picture: {
      src: '/oses.jpg',
      alt: 'Four twins running at once on one Mac: Ubuntu with a terminal, macOS with Finder, an Android phone and an iPhone on their home screens.',
      width: 1600,
      height: 1000,
    },
  },
  docs: { title: 'Documentation' },
  closing: {
    title: 'Give your agent its own Mac',
    aside: 'Free · MIT license',
    steps: [
      { title: 'Install twin', text: 'One signed binary for a Mac with Apple silicon.' },
      { title: 'Pick a system', text: 'macOS from Apple, Ubuntu, Android or iPhone.' },
      { title: 'Hand it to your agent', text: 'Through the Claude Code plugin or any MCP client.' },
    ],
    links: [
      { label: 'Get started', href: `${DOCS}/getting-started` },
      { label: 'Source on GitHub', href: GITHUB },
    ],
  },
};

export default landing;
