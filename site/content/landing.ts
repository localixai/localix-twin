import type { LandingContent } from '@/shared/config';

// The landing's words. The design is the template's; this file is the site's. The landing is kept
// short on purpose: what twin is, one picture, and the way in; everything else is in the docs.
// The picture is four twins running at once on one Mac, each pictured by `twin screenshot`.
const DOCS = '/docs';
const GITHUB = 'https://github.com/localixai/localix-twin';

const landing: LandingContent = {
  hero: {
    identity: { name: 'localix-twin', logo: '/logo.svg' },
    title: { before: 'Give your AI agent its own', chip: 'screen', rest: '' },
    lede: 'Let an agent test your app and record the run while you keep using your Mac. Run macOS, Linux, Android or iOS locally through one CLI or MCP server.',
    links: [
      { label: 'Install twin', href: `${DOCS}/getting-started` },
      { label: 'Connect an agent', href: `${DOCS}/agents` },
    ],
    under: 'Apple silicon · macOS 15+ · Free and open source',
    picture: {
      src: '/oses.jpg',
      alt: 'Four twins running at once on one Mac: Ubuntu with a terminal, macOS with Finder, an Android phone and an iPhone on their home screens.',
      width: 1600,
      height: 1000,
    },
  },
  loop: {
    title: 'See twin in action',
    cards: [
      {
        tag: 'CLI',
        title: 'Start with a clean Mac',
        text: 'Install macOS once. Clone it for each test, run commands and capture the desktop. Delete the clone when you’re done. The original image stays clean.',
        media: { kind: 'film', src: '/demo.cast', label: 'Create a macOS VM, run commands, take a screenshot and remove the VM' },
        links: [{ label: 'Prepare an image', href: `${DOCS}/images` }],
      },
      {
        tag: 'MCP',
        title: 'Give your agent control',
        text: 'Ask your agent to open Settings and switch to dark mode. It sees the guest screenshot and clicks at the same pixel coordinates. Your pointer stays put.',
        media: {
          kind: 'terminal',
          label: 'MCP client configuration',
          blocks: [{ lang: 'json', text: JSON.stringify({ mcpServers: { twin: { command: 'twin', args: ['mcp'] } } }, null, 2) }],
        },
        links: [{ label: 'Set up Claude Code or MCP', href: `${DOCS}/agents` }],
      },
      {
        tag: 'UI testing',
        title: 'Show how to reproduce a bug',
        text: 'Record a test on a running Android emulator. Save the final screen as a PNG and attach the MP4 to the issue so the next developer can see every step.',
        media: {
          kind: 'terminal',
          blocks: [{ lang: 'shell', text: `twin record start pixel --to ~/Movies
# Reproduce the bug in the app
twin wait pixel
twin screenshot pixel -o bug.png
twin record stop pixel` }],
        },
        links: [{ label: 'Set up Android', href: `${DOCS}/android` }, { label: 'Try iOS', href: `${DOCS}/ios` }],
      },
    ],
  },
  docs: { title: 'Documentation' },
  related: {
    title: 'Part of Localix Lab',
    aside: 'Tools that run on localix-twin',
    items: [
      { name: 'Localix Code', text: 'Run coding agents on your computers and drive them from any device.', href: 'https://localix.ai/code' },
      { name: 'Claude Code plugins', text: 'Includes test-anything and demo-anything for recording and replaying app walks.', href: 'https://localix.ai/plugins' },
      { name: 'Localix CLI', text: 'Lightweight coding agent for terminal scripts and CI pipelines.', href: 'https://localix.ai/cli' },
    ],
  },
  closing: {
    title: 'Run your first twin',
    aside: 'Free · MIT license',
    steps: [
      { title: 'Install twin', text: 'One signed binary for a Mac with Apple silicon.' },
      { title: 'Pick a system', text: 'Try Ubuntu, clone macOS, or use Android Studio or Xcode for mobile tests.' },
      { title: 'Hand it to your agent', text: 'Through the Claude Code plugin or any MCP client.' },
    ],
    links: [
      { label: 'Install twin', href: `${DOCS}/getting-started` },
      { label: 'Source on GitHub', href: GITHUB },
    ],
  },
};

export default landing;
