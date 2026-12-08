import type { DocsConfig } from '@/shared/config';

// The docs' table of contents. Every markdown file under content/docs is a page listed here, in
// a group, or is named under `unlisted` with why: a file in neither fails the build.
const docs: DocsConfig = {
  index: {
    title: 'localix-twin docs',
    description:
      'How to build twin, install macOS from Apple or Ubuntu, make and drive a twin from a terminal or an agent, run Android and iPhone, attach Windows by its screen, and what it cannot do yet.',
  },
  groups: [
    {
      title: 'Start',
      blurb: 'From a clone of the repository to a twin that answers commands.',
      pages: ['getting-started', 'images'],
    },
    {
      title: 'Use',
      blurb: 'Every command, how an agent drives a twin through MCP, Android, iPhone, and Windows by its screen.',
      pages: ['commands', 'agents', 'android', 'ios', 'windows'],
    },
    {
      title: 'Inside',
      blurb: 'How the engine works, and what it needs and does not do.',
      pages: ['how-it-works', 'limits'],
    },
  ],
  unlisted: {},
};

export default docs;
