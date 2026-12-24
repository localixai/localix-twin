import { useRef } from 'react';
import { LANDING } from '@/shared/config';
import { useReveal } from '@/shared/lib/reveal';
import { Closing } from '@/widgets/closing';
import { Footer } from '@/widgets/footer';
import { Hero } from '@/widgets/hero';
import { Loop } from '@/widgets/loop';
import { Nav } from '@/widgets/nav';
import { Places } from '@/widgets/places';
import { Related } from '@/widgets/related';
import { Releases } from '@/widgets/releases';
import { Rest } from '@/widgets/rest';
import { Roster } from '@/widgets/roster';
import { Show } from '@/widgets/show';
import { Systems } from '@/widgets/systems';
import { Verbs } from '@/widgets/verbs';

/** The landing: the hero, where the product runs, the cards as a stack, the docs as an index, the
 *  releases, related projects, and how to start. What is under the window's edge comes in as it is
 *  reached. */
export function LandingPage() {
  const main = useRef<HTMLElement>(null);
  useReveal(main);
  return (
    <>
      <Nav />
      <main id="main" ref={main}>
        {LANDING.show ? <Show /> : <Hero />}
        <Verbs />
        <Systems />
        <Rest />
        <Places />
        <Loop />
        <Roster />
        <Releases />
        <Related />
        {!LANDING.show && <Closing />}
      </main>
      <Footer />
    </>
  );
}
