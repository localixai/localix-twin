import { DOCS, SITE } from '@/shared/config';
import { escapeHtml } from '@/shared/lib/html';

export type Meta = {
  title: string;
  /** What the structured data calls the page. */
  headline: string;
  description: string;
  route: string;
  /** The landing is a website; a docs page, an article. */
  kind: 'website' | 'article';
  /** A docs page's markdown, for a reader that would rather have it (an assistant, a crawler). */
  markdown?: string;
};

const IMAGE = `${SITE.url}${SITE.image.path}`;
const clean = (url: string) => url.replace(/\/+$/, '');

function imageType(path: string): string {
  if (/\.jpe?g$/i.test(path)) return 'image/jpeg';
  if (/\.webp$/i.test(path)) return 'image/webp';
  return 'image/png';
}

/** Attach the maker's canonical `@id` to matching Organization nodes so every site shares one entity graph. */
function attachOrgId(value: unknown, makerUrl: string, orgId: string): unknown {
  if (Array.isArray(value)) return value.map((item) => attachOrgId(item, makerUrl, orgId));
  if (!value || typeof value !== 'object') return value;
  const node = value as Record<string, unknown>;
  const out: Record<string, unknown> = {};
  for (const [key, item] of Object.entries(node)) out[key] = attachOrgId(item, makerUrl, orgId);
  if (out['@type'] === 'Organization' && typeof out.url === 'string' && clean(out.url) === makerUrl && !out['@id']) {
    out['@id'] = orgId;
  }
  return out;
}

/** BreadcrumbList for the current page, starting from the maker when the site belongs to a hub. */
function breadcrumbs(route: string, headline: string, url: string): Record<string, unknown> | undefined {
  const items: Array<{ name: string; item: string }> = [];
  if (SITE.maker) items.push({ name: SITE.maker.label, item: `${clean(SITE.maker.href)}/` });
  items.push({ name: SITE.name, item: `${SITE.url}/` });
  if (route === DOCS) {
    items.push({ name: 'Docs', item: `${SITE.url}${DOCS}` });
  } else if (route.startsWith(`${DOCS}/`)) {
    items.push({ name: 'Docs', item: `${SITE.url}${DOCS}` });
    items.push({ name: headline, item: url });
  } else if (route !== '/') {
    items.push({ name: headline, item: url });
  }
  if (items.length < 2) return undefined;
  return {
    '@type': 'BreadcrumbList',
    itemListElement: items.map((entry, index) => ({
      '@type': 'ListItem',
      position: index + 1,
      name: entry.name,
      item: entry.item,
    })),
  };
}

function structuredData({ headline, description, route, kind, markdown }: Meta, url: string): Record<string, unknown> {
  const makerUrl = SITE.maker ? clean(SITE.maker.href) : undefined;
  const orgId = makerUrl ? `${makerUrl}/#organization` : undefined;
  const orgRef = SITE.maker && orgId ? { '@type': 'Organization', '@id': orgId, name: SITE.maker.label, url: SITE.maker.href } : undefined;
  const trail = breadcrumbs(route, headline, url);

  if (kind === 'website') {
    const graph = SITE.jsonLd?.['@graph'];
    if (Array.isArray(graph)) {
      const nodes = graph as Record<string, unknown>[];
      const org = nodes.find((node) => node['@type'] === 'Organization');
      const list = nodes.find((node) => node['@type'] === 'ItemList');
      const website: Record<string, unknown> = {
        '@type': 'WebSite',
        '@id': `${SITE.url}/#website`,
        name: SITE.name,
        description,
        url,
        inLanguage: 'en',
        ...(org?.['@id'] ? { publisher: { '@id': org['@id'] } } : {}),
        ...(list?.['@id'] ? { mainEntity: { '@id': list['@id'] } } : {}),
      };
      return { '@context': 'https://schema.org', '@graph': [website, ...nodes, ...(trail ? [trail] : [])] };
    }
    const base = {
      '@type': 'WebSite',
      '@id': `${SITE.url}/#website`,
      name: SITE.name,
      description,
      url,
      ...SITE.jsonLd,
    } as Record<string, unknown>;
    const enriched = (makerUrl && orgId ? attachOrgId(base, makerUrl, orgId) : base) as Record<string, unknown>;
    if (orgRef && !enriched.publisher && !enriched.author) enriched.publisher = orgRef;
    if (trail) return { '@context': 'https://schema.org', '@graph': [enriched, trail] };
    return { '@context': 'https://schema.org', ...enriched };
  }

  const article: Record<string, unknown> = {
    '@type': markdown ? 'TechArticle' : 'WebPage',
    headline,
    description,
    url,
    isPartOf: { '@type': 'WebSite', name: SITE.name, url: `${SITE.url}/` },
    ...(orgRef ? { publisher: orgRef } : {}),
  };
  return trail ? { '@context': 'https://schema.org', '@graph': [article, trail] } : { '@context': 'https://schema.org', ...article };
}

/** A page's own head: its title, description, canonical URL, link previews and what it is. */
export function head(meta: Meta): string {
  const { title, description, route, kind, markdown } = meta;
  const url = `${SITE.url}${route}`;
  const [t, d, alt] = [escapeHtml(title), escapeHtml(description), escapeHtml(SITE.image.alt)];
  const data = structuredData(meta, url);
  return [
    `<title>${t}</title>`,
    `<meta name="description" content="${d}">`,
    `<link rel="canonical" href="${url}">`,
    ...(markdown ? [`<link rel="alternate" type="text/markdown" href="${SITE.url}${markdown}">`] : []),
    `<meta property="og:type" content="${kind}">`,
    `<meta property="og:site_name" content="${escapeHtml(SITE.name)}">`,
    '<meta property="og:locale" content="en_US">',
    `<meta property="og:url" content="${url}">`,
    `<meta property="og:title" content="${t}">`,
    `<meta property="og:description" content="${d}">`,
    `<meta property="og:image" content="${IMAGE}">`,
    `<meta property="og:image:type" content="${imageType(SITE.image.path)}">`,
    `<meta property="og:image:width" content="${SITE.image.width ?? 1200}">`,
    `<meta property="og:image:height" content="${SITE.image.height ?? 630}">`,
    `<meta property="og:image:alt" content="${alt}">`,
    '<meta name="twitter:card" content="summary_large_image">',
    `<meta name="twitter:title" content="${t}">`,
    `<meta name="twitter:description" content="${d}">`,
    `<meta name="twitter:image" content="${IMAGE}">`,
    `<meta name="twitter:image:alt" content="${alt}">`,
    `<script type="application/ld+json">${JSON.stringify(data).replace(/</g, '\\u003c')}</script>`,
  ].join('\n  ');
}

/** The landing's head. */
export const landingHead = () =>
  head({ title: SITE.title, headline: SITE.title, description: SITE.description, route: '/', kind: 'website' });
