# Usage statistics

A site can count its visits with Google Analytics 4, loaded only after a visitor says yes on a small card. Off by default: without `analytics` in `content/site.ts` the pages have no card, no footer link and no tag.

## Turning it on

Add `analytics` to `content/site.ts`:

```ts
analytics: {
  ga4: 'G-XXXXXXXXXX',
  notice: 'We count visits with Google Analytics, only with your yes, to see which pages help.',
  privacy: 'https://example.com/privacy',
},
```

| Field | What it is |
| --- | --- |
| `ga4` | The measurement id of a GA4 web data stream. It is public: it goes into the page. A malformed id fails the build. |
| `notice` | The card's one sentence: who counts, and that it is only with a yes. |
| `privacy` | Optional. A page that says what is collected and how to take the yes back; the card links to it. |
| `linker` | Optional. The other domains whose sites share this measurement id, such as `['example.dev']`: a link to one carries the visitor's id, so going between them stays one visitor. Subdomains of the site's own domain need nothing. |

Several sites under one domain (`example.com`, `docs.example.com`) share one answer: it is kept in a cookie on the domain itself, so a visitor is asked once.

## What a visitor sees

- **A card over the page's lower left corner**, across it on a phone: the notice and two buttons, "No thanks" and "Allow", the same size and look. It takes no focus, blocks nothing and moves nothing on the page; it fades in, at once under reduced motion.
- **No card under Global Privacy Control.** A browser that sends it has said no for every site; nothing loads until the visitor says yes from the footer.
- **"Cookie settings" in the footer** opens the card again on every page, its first answer focused. A no after a yes stops measuring at once and removes Google Analytics' cookies (`_ga`, `_ga_<id>`).
- **The answer is kept a year**, then the card asks again.

## What is sent

Nothing of Google's is in a page before a yes: no script, no queue, no cookie, no request (basic consent mode). After it the tag counts page views, and the stream's enhanced measurement adds scrolls, outbound clicks and file downloads. The advertising signals are denied in every consent command, and Google signals and ad personalisation are off.

The site's own events, from `src/shared/analytics/events.ts`:

| Event | Parameters | Sent when |
| --- | --- | --- |
| `install_copied` | `method`: a label of `install` | The landing's install command is copied. |
| `code_copied` | none | A docs code block is copied. |
| `page_copied` | none | A docs page is copied as markdown, from its **Copy page**. |
| `docs_searched` | `found`: `true` or `false` | The docs' search closes, or opens a result on another page, after a query. The query itself is never sent. |

A parameter is a member of a closed set or a boolean; a value outside its set drops the event. To add one: an entry in `AnalyticsEvents`, its set in `SETS` when it is a string, one `track(...)` call where the thing happens, and a row here.

## Setting up Google Analytics

1. **One property for every site of a family.** Admin › Create › Property, then Data streams › Web with the main domain. Every site takes the same measurement id; a report tells them apart by hostname.
2. **Sites on other domains**: list them in each site's `linker`; the code configures cross-domain measurement, so the stream's own Configure your domains can stay empty. Subdomains of one domain need nothing.
3. **Enhanced measurement**: keep page views, scrolls, outbound clicks and file downloads; turn off site search (the docs' search sends no query) and form interactions.
4. **Custom definitions** › Create custom dimension, scope Event: `method`, `found`. A parameter shows in reports only once it is registered.
5. **Key events**: mark `install_copied` as one.
6. **Data collection**: leave Google signals off; link no advertising product. **Data retention**: 14 months.

To check a build: allow statistics on the site, then Admin › DebugView with Tag Assistant connected.

## Counting everyone

Basic consent mode sees only the visitors who said yes. A cookieless counter beside it gives the totals: on Cloudflare Pages, the project's Metrics › Web Analytics, which needs no code and stores nothing on the visitor's device.

## Checks

`npm run lint` fails when Google's tag, its queue or its host is named outside `src/shared/analytics/google-tag.ts`, or in any page's HTML.
