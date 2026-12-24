import { LANDING, onSite } from '@/shared/config';
import './Systems.css';

/** What it can be, by name, over one picture of all of them at once. */
export function Systems() {
  const { systems } = LANDING;
  if (!systems) return null;
  const { title, lede, names, picture } = systems;
  return (
    <section className="systems wrap" aria-labelledby="systems-title">
      <header>
        <h2 id="systems-title">{title}</h2>
        <p>{lede}</p>
      </header>
      <ul>
        {names.map(({ label, href }) => (
          <li key={label}><a href={onSite(href)}>{label}</a></li>
        ))}
      </ul>
      <img src={onSite(picture.src)} alt={picture.alt} width={picture.width} height={picture.height} loading="lazy" decoding="async" />
    </section>
  );
}
