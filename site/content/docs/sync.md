# Updating from the template

A site keeps the template as a git remote and merges it. One command does it:

```sh
npm run sync
```

## What it does

1. Refuses to start with uncommitted changes.
2. Adds the remote `template` if it is not there (its address is `sitekit.template` in `package.json`).
3. Fetches the template and merges its branch.
4. Runs `npm install` and `npm run check`.

`CHANGELOG.md` says what changed, and under **Migration** what a site has to do when a change asks something of its content.

## A site in a folder of a larger repository

A site can live in a folder of its product's repository, such as `site/`. That repository's history is not the template's, so there is nothing to merge. The sync takes the template's changes since the commit the site last took, which `package.json` names:

```json
"sitekit": {
  "template": "https://github.com/rsaryev/llx-sitekit.git",
  "branch": "main",
  "synced": "<the template commit the site was made from or last took>"
}
```

1. Refuses to start with uncommitted changes in the site's folder.
2. Fetches the template, as above.
3. A site's file (`content/`, `public/`, `README.md`) the template added, changed or removed follows it where the site never changed that file, and is left as it is where it did, as the merge does.
4. Every other change of the template is applied as a three-way patch, so the site's own edits to a template file stay. Left out: `CHANGELOG.md` (the folder keeps the product's changelog under that name), the template's workflows (GitHub reads only the repository's own) and a lockfile the site does not use.
5. Moves `sitekit.synced` on, runs the install and `npm run check`, and commits the folder as **site: sync with the template**, the template's commits listed in the message.

When both sides changed the same lines of a template's file, the sync stops with both marked and `sitekit.synced` where it was. Resolve the file, set `sitekit.synced` to the commit the message names, then `git add`, the install, `npm run check` and `git commit`. `sync.yml` is not for such a site: run `npm run sync` in its folder.

## By itself

`.github/workflows/sync.yml` does the same each Monday: it merges the template, runs the checks, and opens a pull request named **Sync with the template**. Nothing reaches `main` until you merge it. Run it sooner from the **Actions** tab.

It needs one setting: in **Settings**, **Actions**, **General**, allow GitHub Actions to create pull requests. The run fails, and says why, when the merge conflicts, when the checks fail after it, or when the template changed a workflow file (a workflow's token may not push those). Run `npm run sync` on your machine then.

## When both sides changed a file

- **A site's file** (`content/`, `public/`, `README.md`): the site's version is kept, without a conflict. `.gitattributes` marks them, and the sync sets up the merge driver that honours it. One the site removed stays removed, however the template changed it.
- **A template's file** you edited: git reports a conflict, as in any merge. Resolve it, then:

```sh
git commit
npm install
npm run check
```

To keep such conflicts rare, change a site's look in `content/theme.css` and add new code as a new slice, rather than editing a file of the template.

## When the template's content format changes

A new required field in `content/site.ts` or `content/landing.ts` fails the type check after a sync, naming the field. The changelog's **Migration** note says what to write.

## Changing the template itself

In the template's own repository, a change reaches every site at its next sync. Keep `content/` an honest example of every field, add a line to `CHANGELOG.md`, and say under **Migration** what a site must do.
