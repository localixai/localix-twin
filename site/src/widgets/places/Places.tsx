import { LANDING, onSite, type Place } from '@/shared/config';
import { SectionHead } from '@/shared/ui';
import './Places.css';

/** Where the product runs, side by side under the hero: each place is one link, a picture of
 *  the product there, its name, one line, and the way in. Drawn when the landing has `places`. */
export function Places() {
  const places = LANDING.places;
  return places ? <PlacesRow {...places} /> : null;
}

/** The row itself, given its heading and places: the landing's, or the kit page's sample. */
export function PlacesRow(places: { title: string; aside?: string; items: Place[] }) {
  return (
    <section className="places wrap" aria-labelledby="places-title">
      <SectionHead id="places-title" title={places.title} aside={places.aside && <span className="label">{places.aside}</span>} />
      <ul className="places-row">
        {places.items.map((place) => (
          <li key={place.name} className="reveal">
            <a className="place" href={onSite(place.href)}>
              <span className="place-shot">
                <img src={onSite(place.image.src)} alt={place.image.alt} width={place.image.width} height={place.image.height} loading="lazy" decoding="async" />
              </span>
              <span className="place-name">{place.name}</span>
              <span className="place-text">{place.text}</span>
              <span className="place-way label">{place.label} →</span>
            </a>
          </li>
        ))}
      </ul>
    </section>
  );
}
