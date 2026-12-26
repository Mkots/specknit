# Implementation Plan: Website

**Branch**: `038-site` | **Date**: 2026-12-25 | **Spec**: [spec.md](./spec.md)

## Summary

A static page, built with Astro in `site/`. Playwright tests the built page, and its results count in `specknit verify`. A workflow
publishes the build that passed.

## Technical Context

**Language/Version**: TypeScript and CSS, built with the Node.js of `mise.toml`

**Primary Dependencies**: Astro. Fonts from Fontsource, which are part of the build

**Testing**: Playwright with Chromium and axe in `site/tests/`, reported through `@mkots/specknit-playwright`. `tests/site.rs` holds the
page against specknit itself

**Target Platform**: GitHub Pages at `/specknit/`, current browsers

**Project Type**: static website

**Performance Goals**: below 300 KB in total

**Constraints**: no request to another host without consent, usable without JavaScript

**Stack and decisions**: [ADR-0004](../../.specify/memory/adr/0004-build-the-website-with-astro.md),
[ADR-0012](../../.specify/memory/adr/0012-keep-the-code-of-the-website-in-its-components.md),
[ADR-0002](../../.specify/memory/adr/0002-own-the-format-of-test-reports-and-write-it-with-official.md) for the reporter,
[website](../../.specify/memory/stack.md#website) and [delivery](../../.specify/memory/stack.md#development-and-delivery)

## Constitution Check

| Principle | Result |
|-----------|--------|
| I. Stock flashtrace is the authority | Pass. Tags are only in files that flashtrace reads |
| II. Traced requirements | Pass. `req:site/fr-012` has no test and `req:site/fr-013` no code, each with the reason |
| III. No silent failures | Pass. A missing report of the page makes `specknit verify` fail in CI |
| IV. The user's text is safe | Pass. No document of a user is written |
| V. One binary, no scripts | Pass. The site is no part of the binary, and no project needs it |
| VI. Small and personal | Pass. Asked for in issue 86, one page without a documentation framework |
| VII. Scope of responsibility | Pass. The settings of GitHub Pages belong to GitHub and are no requirement |

## Decisions

### Texts, styles and scripts in the components

Each section has its texts, styles, scripts and tags in its component, see [ADR-0012](../../.specify/memory/adr/0012-keep-the-code-of-the-website-in-its-components.md).
Until flashtrace 0.16 they were in files of their own, because it did not read `.astro`. These stay in `src/content/`: `hero.ts` and `preview.ts`, which
`astro.config.ts` needs, and `links.ts`, which most components share. The styles in `src/styles/` are for the documentation as well, and `src/docs/` is its
loader.

### Samples outside of comments

The output in the terminal is `src/content/trace-linked.txt` and `src/content/trace.txt`, and the sample code is in the markup of the components, where only comments can have tags. So the IDs in them are no items of this
repository, without a rule that hides `site/` from the trace.

### The terminal is held against specknit

`tests/site.rs` copies `examples/turborepo` and runs `specknit trace` before and after it raises the revision. Each line of
`trace-linked.txt` and `trace.txt` has to be in the output of its run, in the same order. The test needs no browser and no Node.js, so it also runs with `cargo test`.

### The terminal instead of a recording

A recording of the terminal would weigh more than the page, and nothing would notice when it is out of date. The two runs in the terminal
tell the same story, as text.

### The example comes with the way to the first trace

Only the example project is sure to give a result within minutes, because in a repository of the visitor the time depends on the feature. So
the page shows both ways side by side.

### The revision is switched without JavaScript

Two radio buttons and the CSS selector `:has()`. The keyboard works as in any form. The stale state is text that is shown, not only
a color.

### The text of the terminal is in the page from the start

An animation in CSS makes the lines appear one after another. It needs no JavaScript, and with reduced motion there is none. The lines
take up their space from the start, so nothing moves.

### Google Analytics loads only after consent

Nothing of Google is in the page before the visitor allows it, not even its consent mode, which would send requests without cookies. The
script in `Consent.astro` keeps the answer in the local storage, which needs no consent itself, and adds the tag. The cookies get the
path `/specknit/`, because other projects have their pages on the same host. The tests answer for Google, so they count nothing.

### The site is a package of the workspace

It has one lock file with the reporters and uses the reporter of this commit. The tests run in the jobs `test` and `execution evidence`,
which need all results.

### A workflow of its own for the publication

`site.yml` runs on `main` when the page changes. It builds, runs the same task `mise run site` as CI and `tests/site.rs`, and publishes that build. Only its last job
may write to GitHub Pages, and it checks out no code.

## Project Structure

### Source Code (repository root)

```text
site/
  astro.config.ts           # address and base path
  playwright.config.ts
  src/content/              # shared texts, links and recorded output
  src/components/           # the sections, with their texts, styles and scripts
  src/styles/               # shared with the documentation
  src/pages/index.astro
  tests/                    # Playwright
tests/site.rs               # the page against specknit
scripts/tasks/site.sh       # mise run site
.github/workflows/site.yml  # publication
```

**Structure Decision**: next to `packages/`, because it is not published to npm.

## Complexity Tracking

No violations.
