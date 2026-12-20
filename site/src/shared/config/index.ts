// The site's content, typed: what content/ says, for every layer to read.
import docs from '@content/docs/nav';
import landing from '@content/landing';
import site from '@content/site';

export type { Block, Cell, Line, Tone } from '@/shared/ui';
export type { Card, DocsConfig, LandingContent, Media, NavLink, Place, RelatedItem, SiteConfig } from './types';
export { DOC_TITLES, RELEASES } from 'virtual:site-data';

export const SITE = site;
export const LANDING = landing;
export const DOCS_NAV = docs;
/** Where the docs live on the site. */
export const DOCS = '/docs';

/** The path the site is published under, read from its address: '' for a site at a domain's root
 *  (`https://example.com`), '/code' for one under a path (`https://example.com/code`). The build's
 *  files keep their places in dist/; only the addresses the pages give carry it. */
export const BASE = new URL(SITE.url).pathname.replace(/\/+$/, '');

/** A link or a picture as a page gives it: a route of this site (`/docs`, `/shots/a.jpg`,
 *  `/#start`) under the site's path; an address, an anchor (`#main`) or a relative one as it is.
 *  Routes stay without the path in content and code; a full address (`${SITE.url}${route}`)
 *  already has it. So a site moves under a path by its `url` alone. */
export function onSite(href: string): string {
  return href.startsWith('/') && !href.startsWith('//') ? `${BASE}${href}` : href;
}
