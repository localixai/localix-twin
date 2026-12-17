import { Film } from '@/features/film';
import { InstallCommand } from '@/features/install-command';
import { LANDING, SITE, onSite } from '@/shared/config';
import { rich } from '@/shared/lib/rich';
import { Action } from '@/shared/ui';
import './Hero.css';

/** The landing, one screen: what the product is on the left, a real run of it on the right. */
export function Hero() {
  const { identity, title, lede, proof, links, under, film, picture } = LANDING.hero;
  return (
    <section className="hero wrap">
      <div className="hero-copy">
        <div className="hero-heading">
          {identity && (
            <p className="hero-identity">
              <img src={onSite(identity.logo)} width="36" height="36" alt="" />
              {identity.name}
            </p>
          )}
          <h1>
            {title.before && <>{title.before} </>}
            {title.chip && (
              <>
                <span className="hero-lead">
                  <span className="hero-chip">{title.chip}</span>
                  {title.after}
                </span>{' '}
              </>
            )}
            {title.rest}
          </h1>
        </div>
        <div className="hero-details">
          <p className="lede">{rich(lede)}</p>
          {proof?.length ? (
            <ul className="hero-proof">
              {proof.map((fact) => <li key={fact}>{fact}</li>)}
            </ul>
          ) : null}
          {links?.length ? (
            <p className="hero-links">
              {links.map((link, at) => (
                <Action key={link.href} href={onSite(link.href)} filled={at === 0}>
                  {link.label}
                </Action>
              ))}
            </p>
          ) : (
            SITE.install.length > 0 && <InstallCommand tabs={SITE.install} />
          )}
          {under && <p className="hero-under">{rich(under)}</p>}
        </div>
      </div>
      {picture ? (
        <figure className="hero-demo hero-picture">
          <img src={onSite(picture.src)} alt={picture.alt} width={picture.width} height={picture.height} decoding="async" fetchPriority="high" />
        </figure>
      ) : film && (
        <figure className="hero-demo">
          <Film src={onSite(film.src)} label={film.label} />
        </figure>
      )}
    </section>
  );
}
