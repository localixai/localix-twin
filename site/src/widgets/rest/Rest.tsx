import { LANDING, onSite } from '@/shared/config';
import './Rest.css';

/** The rest, a row each, to the page that tells it. */
export function Rest() {
  const { rest } = LANDING;
  if (!rest) return null;
  return (
    <section className="rest wrap" aria-labelledby="rest-title">
      <h2 id="rest-title">{rest.title}</h2>
      <ul>
        {rest.items.map(({ name, text, href }) => (
          <li key={name}>
            <h3><a href={onSite(href)}>{name}</a></h3>
            <p>{text}</p>
          </li>
        ))}
      </ul>
    </section>
  );
}
