import { OPEN } from '@/features/consent';
import { measurementId } from '@/shared/analytics';
import { SITE, onSite } from '@/shared/config';
import { Coffee } from '@/shared/ui';
import './Footer.css';

const clean = (url: string) => url.replace(/\/+$/, '');

/** Under every page, a strip with who makes the product, its links, and an optional ecosystem
 *  bar linking sibling sites. With usage statistics on, the last link opens their card again, so
 *  a visitor can change their answer from any page. */
export function Footer() {
  const { maker, support } = SITE;
  const { ecosystem } = SITE.footer;
  const here = clean(SITE.url);
  return (
    <footer className="foot wrap">
      <div className="foot-row">
        <p>
          {maker && (
            <a className="foot-maker" href={onSite(maker.href)}>
              {maker.label}
            </a>
          )}
          {SITE.footer.note}
        </p>
        <nav aria-label="Footer">
          {SITE.footer.links.map((link) => (
            <a key={link.href} className="label" href={onSite(link.href)}>
              {link.label}
            </a>
          ))}
          {support && (
            <a className="label foot-support" href={onSite(support.href)}>
              <Coffee />
              {support.label}
            </a>
          )}
          {measurementId() && (
            <button type="button" className="label foot-consent" {...{ [OPEN]: '' }}>
              Cookie settings
            </button>
          )}
        </nav>
      </div>
      {ecosystem && (
        <div className="foot-eco">
          {ecosystem.label && <span className="foot-eco-label">{ecosystem.label}</span>}
          <nav aria-label={ecosystem.label ?? 'Ecosystem'}>
            {ecosystem.links.map((link) => (
              <a
                key={link.href}
                className="label"
                href={onSite(link.href)}
                aria-current={clean(link.href) === here ? 'page' : undefined}
              >
                {link.label}
              </a>
            ))}
          </nav>
        </div>
      )}
    </footer>
  );
}
