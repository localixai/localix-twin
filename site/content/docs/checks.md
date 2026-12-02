# Checks

One command says whether the site is fit to publish, and CI runs the same one.

```sh
npm run check
```

## What it runs

| Step | Command | What it catches |
| --- | --- | --- |
| Layers | `npm run lint` | An import that breaks the layers of `src/`, reaches inside another slice, or would load the markdown engine in a browser; a file over 300 lines; a hex colour in a stylesheet that should be a token. |
| Types | `tsc --noEmit` | A field of `content/site.ts` or `content/landing.ts` that is missing, misspelled or of the wrong shape. |
| Build | `vite build` | Anything that does not compile. |
| Docs | the prerender | A page that breaks [the docs' standard](writing-docs.md#the-standard): no title, no opening paragraph, a skipped heading level, a name that is no address. A broken link between docs, a heading that is not there, a file missing from `nav.ts`, a link to a repository file that does not exist. |

A failure names the file and what is wrong:

```text
The docs' markdown has problems:
  content/docs/deploy.md: sync.md#updating (no such heading)
```

## In CI

Three workflows come with the template, in `.github/workflows/`:

| Workflow | When | What it does |
| --- | --- | --- |
| `check.yml` | Every push to `main` and every pull request. | `npm ci` and `npm run check`. |
| `deploy.yml` | Every push to `main`, once GitHub Pages is on. | Checks, builds and publishes `dist/`. See [Deploying](deploy.md#github-pages). |
| `sync.yml` | Each Monday, and by hand. | Merges the template's updates and opens a pull request. See [Updating from the template](sync.md#by-itself). |

## By eye

The checks do not look at the page. After a change to anything visible, open the landing, a docs page and [`/kit`](ui-kit.md) at a phone's width and a laptop's, and tab through what you changed.
