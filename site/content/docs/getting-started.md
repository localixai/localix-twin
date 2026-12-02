# Getting started

A site made from llx-sitekit is a clone of it. You write the content, the template supplies the design and the build, and one command later brings in whatever the template improved.

## Make the site

```sh
git clone https://github.com/rsaryev/llx-sitekit my-site
cd my-site
git remote rename origin template
npm install
npm run dev
```

The site is at `http://localhost:5173`. Renaming the remote to `template` is what lets [`npm run sync`](sync.md) find the template later; add your own repository as `origin`:

```sh
git remote add origin git@github.com:you/my-site.git
git push -u origin main
```

On GitHub, **Use this template** does the same without the history; `npm run sync` adds the `template` remote itself the first time it runs.

## Make it yours

Everything a site says is in two folders:

| Path | What to put there |
| --- | --- |
| `content/site.ts` | The name, the address, the repository, the install command. See [The site's config](site-config.md). |
| `content/landing.ts` | The headline, the cards, the sections under them, the steps. See [The landing](landing.md). |
| `content/docs/` | The docs, a markdown file a page. See [Writing docs](writing-docs.md). |
| `content/theme.css` | The colours and shapes this site changes. See [Theming](theming.md). |
| `public/` | The favicon, the link-preview picture, a terminal recording, `llms.txt`, `robots.txt`. |

Replace what is there: the template's own content is an example of every field.

## Before you push

```sh
npm run check
```

It lints the code's layers, checks the types, builds the site and reads every link in the docs. [Checks](checks.md) says what each step catches; CI runs the same command.

## Next

- [What is where](structure.md), if you will change more than content.
- [Deploying](deploy.md), to publish `dist/`.
