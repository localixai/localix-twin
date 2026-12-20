import type { ReactNode } from 'react';
import { DOCS, SITE, onSite } from '@/shared/config';
import { Action, Coffee } from '@/shared/ui';
import './Nav.css';

/** The bar over every page: an optional parent / product breadcrumb on the left, the site's links
 *  and its one action on the right. On the landing it stays over the page as it scrolls; elsewhere
 *  it scrolls away. `tools` is what a page adds before the links (the docs' search). With a tip
 *  page (`support`), a cup after the links goes there, on a phone too. */
export function Nav({ at = 'home', tools }: { at?: 'home' | 'docs' | 'elsewhere'; tools?: ReactNode }) {
  const { brand, links, action } = SITE.bar;
  const { support } = SITE;
  return (
    <>
      <a className="skip" href="#main">
        Skip to the content
      </a>
      <header className={at === 'home' ? 'nav nav-over' : 'nav'}>
        <div className="nav-bar wrap">
          {brand && (
            <div className="nav-brand">
              {brand.parent && (
                <>
                  <a className="nav-parent" href={onSite(brand.parent.href)}>
                    {brand.parent.label}
                  </a>
                  <span className="nav-sep" aria-hidden="true">
                    /
                  </span>
                </>
              )}
              <a className="nav-current" href={at === 'home' ? '#top' : onSite('/')} aria-current={at === 'home' ? 'page' : undefined}>
                {brand.label}
              </a>
            </div>
          )}
          <nav className="nav-links" aria-label="Site">
            {tools}
            {!brand && at !== 'home' && (
              <a className="label" href={onSite('/')}>
                Home
              </a>
            )}
            {links.map((link) => (
              <a key={link.href} className="label" href={onSite(link.href)} aria-current={at === 'docs' && link.href === DOCS ? 'page' : undefined}>
                {link.label}
              </a>
            ))}
            {support && (
              <a className="nav-support" href={onSite(support.href)} aria-label={support.label} title={support.label}>
                <Coffee size={18} />
              </a>
            )}
            {action && (
              <Action href={onSite(action.href)} filled small>
                {action.label}
              </Action>
            )}
          </nav>
        </div>
      </header>
    </>
  );
}
