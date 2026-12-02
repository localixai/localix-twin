import type { DocsConfig } from '@/shared/config';

// The docs' table of contents. Every markdown file under content/docs is a page listed here, in
// a group, or is named under `unlisted` with why: a file in neither fails the build.
const docs: DocsConfig = {
  index: {
    title: 'llx-sitekit docs',
    description:
      'How to make a site from the template, write its landing and docs, change its look, and keep it current with the template.',
  },
  groups: [
    {
      title: 'Start',
      blurb: 'From nothing to a site running on your machine, and what is where.',
      pages: ['getting-started', 'structure'],
    },
    {
      title: 'Content',
      blurb: 'The files a site owns: its name, its landing, its docs.',
      pages: ['site-config', 'landing', 'writing-docs'],
    },
    {
      title: 'Design',
      blurb: 'The tokens, the UI kit, and how to change the look without touching the template.',
      pages: ['theming', 'ui-kit'],
    },
    {
      title: 'Maintain',
      blurb: 'The checks, updates from the template, publishing, and counting visits.',
      pages: ['checks', 'sync', 'deploy', 'analytics'],
    },
  ],
  unlisted: {},
};

export default docs;
