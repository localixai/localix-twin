import { LANDING, onSite } from '@/shared/config';
import './Verbs.css';

/** What one does with it, each by the command that does it. */
export function Verbs() {
  const { verbs } = LANDING;
  if (!verbs) return null;
  return (
    <section className="verbs wrap" aria-label={verbs.label}>
      {verbs.items.map(({ title, runs, text, link }) => (
        <article key={runs}>
          <h2>{title}</h2>
          <code>{runs}</code>
          <p>
            {text} <a href={onSite(link.href)}>{link.label}</a>
          </p>
        </article>
      ))}
    </section>
  );
}
