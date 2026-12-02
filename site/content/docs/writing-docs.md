# Writing docs

A docs page is a markdown file in `content/docs/`. Its name is its address: `content/docs/deploy.md` is `/docs/deploy`.

## A page

```md
# The page's title

Its first paragraph is its description: the card on the docs index, the meta description, the link preview.

## A section

Text.
```

## The standard

Every page has the same shape, and the build refuses one that does not: the menu, the index, the search, the link previews, `llms.txt` and the landing's list of docs are all made from it, with nothing written twice.

| Rule | What is made from it |
| --- | --- |
| The file's name is lower-case words joined by hyphens: `getting-started.md`. | The page's address, `/docs/getting-started`. |
| The page starts with one `#` heading, and has no other. | Its title: in the menu, the browser's tab, the search, the landing. |
| A paragraph follows the title, before the first section. | Its description: the index's card, the meta description, the link preview, `llms.txt`. |
| Sections are `##`, their parts `###`; no level is skipped. | The list of sections beside the page, and the search's results. |
| No section is named as the page is. | Each heading's own anchor. |
| The file is in a group of `nav.ts`, once. | Its place in the menu and the order of previous and next. |

A page that breaks a rule fails `npm run check` with its file and the rule:

```text
The docs' markdown has problems:
  content/docs/deploy.md: a doc opens with a paragraph after its title: its description
```

## The menu

`content/docs/nav.ts` is the docs' one table of contents:

```ts
groups: [
  { title: 'Start', blurb: 'A line about the group.', pages: ['getting-started', 'structure'] },
],
unlisted: { 'notes.md': 'a draft, not ready' },
```

The order of `groups` and `pages` is the order of the menu, the index and the previous and next links. A markdown file that is in no group must be named under `unlisted` with why; one that is in neither fails the build, so a page is never left off the site unnoticed.

## Links

Link to another page by its file, as it works on GitHub too:

```md
See [Deploying](deploy.md) and [how a merge is resolved](sync.md#when-both-sides-changed-a-file).
```

The build rewrites these to the site's addresses and checks each one: a page that does not exist or a heading that was renamed fails the build with the file and the link. A link to a file elsewhere in the repository, such as `../../CHANGELOG.md`, goes to it on GitHub, and the file must exist.

## What markdown is read

GitHub-flavoured markdown: headings, emphasis, lists, links, pictures, tables and fenced code.

- **Code** takes a language after the fence, and every common one is highlighted at build time (`ts`, `css`, `sh`, `json`, `yaml`, `md`, `rust`, `python` and the rest of highlight.js's common set). Each block gets its language and a Copy button; `title="file.ts"` after the language names the file in its bar.
- **Callouts** are GitHub's: a quote that starts with `[!NOTE]`, `[!TIP]`, `[!IMPORTANT]`, `[!WARNING]` or `[!CAUTION]`.
- **Tables** scroll inside their own frame on a phone, so the page never does.
- **Inline code** breaks at its spaces, and never in the middle of a short `--flag`.
- **Pictures** live in `content/docs/assets/` and are copied into the build:

```md
![What the picture shows](assets/screen.png)
```

## What the build writes

Adding a page is two steps: the file, and its name in `nav.ts`. Everything else is made by the build.

For every page: its HTML, with a title, a description, a canonical URL, a link preview and structured data, and its markdown beside it (`/docs/ci.md`), which the page's **Copy page** copies and its menu opens in an assistant. For all of them: `sitemap.xml`, the list of pages appended to `llms.txt`, and `llms-full.txt`, the whole docs as one markdown file for a model to read; `search.json`, what the docs' search reads; and on the landing, the docs' index.

## A page outside the docs

A markdown file in `content/pages/` is a page at the site's root: `content/pages/privacy.md` is `/privacy`. It has the bar and the footer, the text alone in the docs' column, and none of the docs' menu, search or `llms.txt`; the sitemap lists it. It keeps a page's shape (one `#` title, a paragraph, then `##` sections), and its links are written as addresses (`/docs`, `https://…`), not as files. A name the site already uses (`docs`, `kit`) fails the build.
