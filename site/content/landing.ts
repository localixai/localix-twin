import type { LandingContent } from '@/shared/config';

// The landing's words. The design is the template's; this file is the site's. The landing is kept
// short on purpose: what twin is, one picture, and the way in; everything else is in the docs.
// The picture is one demo app in a Mac twin and an Android twin, each taken with `twin screenshot`.
const DOCS = '/docs';
const GITHUB = 'https://github.com/localixai/localix-twin';

const landing: LandingContent = {
  show: {
    title: 'Give your AI agent its own screen',
    lede: 'A virtual Mac, Linux machine or phone on your own Mac. The agent sees it, clicks and types there, and your screen stays yours.',
    under: 'For Macs with Apple silicon, macOS 15 or later. Free, MIT.',
    // Made with `twin record` and its live camera, then scaled for the page: 11 s, silent.
    film: {
      src: '/film.mp4',
      poster: '/film-poster.webp',
      label: 'A demo expense tracker in a macOS twin: Add expense is clicked, Concert tickets and 56.00 are typed, and the week’s total grows from $248.60 to $304.60',
      caption: 'Safari in a virtual Mac. twin clicked, typed and filmed it.',
      width: 1600,
      height: 1038,
    },
  },
  verbs: {
    label: 'What an agent does with it',
    items: [
      { title: 'Start one', runs: 'twin up', text: 'A clean machine from a saved image, ready in seconds. Throw it away after.', link: { label: 'Getting started', href: `${DOCS}/getting-started` } },
      { title: 'Use it', runs: 'twin click', text: 'Take a picture, click what is in it, type, run commands. The same as tools over MCP.', link: { label: 'Set up an agent', href: `${DOCS}/agents` } },
      { title: 'Show it', runs: 'twin record', text: 'A film of the run that zooms in on each step, to put in the pull request.', link: { label: 'Recording', href: `${DOCS}/commands#recording` } },
    ],
  },
  systems: {
    title: 'Four systems, one Mac',
    lede: 'Try your app where your users have it, side by side if you like. An agent sees and presses each of them the same way.',
    names: [
      { label: 'macOS', href: `${DOCS}/images` },
      { label: 'Linux', href: `${DOCS}/images#linux` },
      { label: 'Android', href: `${DOCS}/android` },
      { label: 'iPhone', href: `${DOCS}/ios` },
    ],
    picture: { src: '/systems.webp', alt: 'Ubuntu, macOS, Android and iPhone running side by side on one Mac', width: 1600, height: 1000 },
  },
  rest: {
    title: 'Also in it',
    items: [
      { name: 'Any agent', text: 'A plugin for Claude Code, an MCP server for the others, plain commands for scripts', href: `${DOCS}/agents` },
      { name: 'Clean each time', text: 'Install macOS once, then copy it in a moment. The original never changes', href: `${DOCS}/images` },
      { name: 'Commands inside', text: 'Run a shell command in the machine, put files in and take them out', href: `${DOCS}/commands#commands-in-the-twin` },
      { name: 'Windows', text: 'A Windows machine you run yourself can be driven by its screen', href: `${DOCS}/windows` },
      { name: 'What it needs', text: 'Disk, memory, Android Studio or Xcode for phones, and what twin does not do yet', href: `${DOCS}/limits` },
    ],
  },
  hero: {
    identity: { name: 'localix-twin', logo: '/logo.svg' },
    title: { before: 'Give your AI agent its own', chip: 'screen', rest: '' },
    lede: 'Let an agent test your app and record the run while you keep using your Mac. Run macOS, Linux, Android or iOS locally through one CLI or MCP server.',
    // No links here: the hero then shows the install command (content/site.ts).
    under: 'Apple silicon · macOS 15+ · Free and open source',
    picture: {
      src: '/tested.jpg',
      alt: 'The same expense tracker open in two twins on one Mac: in Safari on a macOS desktop and in Chrome on an Android phone.',
      width: 1600,
      height: 880,
    },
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
