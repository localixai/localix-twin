import { LANDING, onSite, type RelatedItem } from '@/shared/config';
import { SectionHead } from '@/shared/ui';
import './Related.css';

/** Contextual links to sibling products or libraries, as one quiet row of hairline cards. */
export function RelatedRow({ items }: { items: RelatedItem[] }) {
  return (
    <ul className="related-grid">
      {items.map((item) => (
        <li key={item.href}>
          <a className="related-card" href={onSite(item.href)}>
            <span className="related-name">{item.name}</span>
            <span className="related-text">{item.text}</span>
            <span className="related-go label">
              {item.label ?? 'Explore'} <span aria-hidden="true">→</span>
            </span>
          </a>
        </li>
      ))}
    </ul>
  );
}

/** Related products section on the landing, omitted when content/landing.ts has no `related`. */
export function Related() {
  const related = LANDING.related;
  if (!related || related.items.length === 0) return null;
  return (
    <section className="section wrap reveal" aria-labelledby="related-title">
      <SectionHead id="related-title" title={related.title} aside={related.aside && <p className="label">{related.aside}</p>} />
      <RelatedRow items={related.items} />
    </section>
  );
}
