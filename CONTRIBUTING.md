# Contributing to localix-twin

Thank you for helping. A change that fits the project's rules goes in fastest, so here is how the
repository works.

## Before you start

- A bug: open an issue with the bug form, or send the fix with a test that failed before it.
- Anything larger than a fix: open an issue first and say the problem and the outcome you want.
  A change agreed on before it is written is not written twice.
- A security problem: never in a public issue. [SECURITY.md](SECURITY.md) says where.

## Build and check

```sh
scripts/setup          # once per clone: the git hooks
scripts/check          # fmt, clippy, the repository's rules and every unit test
```

`scripts/check --fast` takes seconds (fmt, clippy, the rules in `tests/`); `scripts/check --all`
adds the wasm build of the core, cargo-deny and the bench: what CI runs. `node scripts/score.mjs`
builds the release binary and runs the acceptance exam against [docs/CONTRACT.md](docs/CONTRACT.md);
it ends with `score: <passed> / <total>`, and one run at a time is enough on a laptop. A `twin`
that runs virtual machines needs `scripts/sign target/release/twin` after each build.

## The rules

[AGENTS.md](AGENTS.md) is the guide: the layers, what each part owns, and the rules, each with an
id and the check that holds it. [docs/CONTRACT.md](docs/CONTRACT.md) is binding: every observable
behaviour has an id (`T<n>`), and a change of behaviour changes the contract first. A change that
does not fit a rule is redesigned, never excepted in code. Name the rule ids your change touches
in the pull request.

## Sending a change

- One change a pull request, with its tests, and its line in [CHANGELOG.md](CHANGELOG.md) when a
  person would notice it.
- Commits in plain sentences, English only.
- The checks pass before review; a hook is never skipped.

By contributing you agree that your work is licensed under the project's licence
([LICENSE](LICENSE)).
