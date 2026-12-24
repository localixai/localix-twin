import { useEffect, useRef, useState } from 'react';
import { InstallCommand } from '@/features/install-command';
import { LANDING, SITE, onSite } from '@/shared/config';
import './Show.css';

/** The first screen: the line, what it is and how to have it, then the thing itself at work. */
export function Show() {
  const { show } = LANDING;
  if (!show) return null;
  const { title, lede, under, film } = show;
  return (
    <section className="show wrap">
      <h1>{title}</h1>
      <div className="show-row">
        <p className="show-lede">{lede}</p>
        <div className="show-have">
          <InstallCommand tabs={SITE.install} />
          <p>{under}</p>
        </div>
      </div>
      <Film {...film} />
    </section>
  );
}

/** A silent film that plays by itself while it is in sight, unless less motion is asked for, and
 *  stops at the visitor's word. */
function Film({ src, poster, label, caption, width, height }: NonNullable<typeof LANDING.show>['film']) {
  const video = useRef<HTMLVideoElement>(null);
  const stopped = useRef(false);
  const [playing, setPlaying] = useState(false);
  useEffect(() => {
    const node = video.current;
    if (!node) return;
    stopped.current = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
    const seen = new IntersectionObserver(([entry]) => {
      // A browser that refuses to start it leaves the picture and the button.
      if (entry?.isIntersecting && !stopped.current) void node.play().catch(() => undefined);
      else node.pause();
    }, { threshold: 0.25 });
    seen.observe(node);
    return () => seen.disconnect();
  }, []);
  const toggle = () => {
    stopped.current = playing;
    if (playing) video.current?.pause();
    else void video.current?.play();
  };
  return (
    <figure className="show-film">
      <video
        ref={video}
        src={onSite(src)}
        poster={onSite(poster)}
        aria-label={label}
        width={width}
        height={height}
        muted
        loop
        playsInline
        preload="metadata"
        onPlay={() => setPlaying(true)}
        onPause={() => setPlaying(false)}
      />
      <figcaption>
        <span>{caption}</span>
        <button type="button" onClick={toggle}>{playing ? 'Pause' : 'Play'}</button>
      </figcaption>
    </figure>
  );
}
