# Implementation Plan: Documentation

**Branch**: `049-documentation` | **Date**: 2026-12-26 | **Spec**: [spec.md](./spec.md)

## Summary

The long sections of the README and the pages of the wiki become Markdown files in `docs/`. The Astro site in `site/` shows them with
Starlight. A test in Rust holds links, commands, settings and shown output against the repository and the program, and Playwright tests the
pages.

## Technical Context

**Language/Version**: Markdown, and TypeScript for the site, built with the Node.js of `mise.toml`

**Primary Dependencies**: Starlight, with Pagefind for the search

**Testing**: `tests/documentation.rs`, and Playwright with axe in `site/tests/docs.spec.ts`

**Target Platform**: GitHub, and GitHub Pages at `/specknit/docs/`

**Project Type**: documentation

**Performance Goals**: none

**Constraints**: no request to another host, readable on GitHub and without JavaScript

**Stack and decisions**: [ADR-0004](../../.specify/memory/adr/0004-build-the-website-with-astro.md),
[ADR-0005](../../.specify/memory/adr/0005-publish-the-documentation-with-starlight.md), [website](../../.specify/memory/stack.md#website)

## Constitution Check

| Principle | Result |
|-----------|--------|
| I. Stock flashtrace is the authority | Pass. `.ignore` hides `docs/` from flashtrace and specknit alike |
| II. Traced requirements | Pass. `fr-003`, `fr-004`, `fr-005` and `fr-009` have nothing to implement and say so |
| III. No silent failures | Pass. An output that no test knows fails the test instead of being skipped |
| IV. The user's text is safe | Pass. No document of a user is written |
| V. One binary, no scripts | Pass. The site is no part of the binary |
| VI. Small and personal | Pass. Asked for in issue 119 |
| VII. Scope of responsibility | Pass. The wiki is outside of the repository and no requirement |

## Decisions

### Files without front matter

The files have to read well on GitHub, which shows front matter as a table. The loader in `site/src/content.config.ts` takes the title
from the heading and the description from the first sentence.

### `docs/` is hidden from the trace

flashtrace reads IDs in blocks of code, too. A line in `.ignore` hides the directory from flashtrace, specknit and the comparison of ages,
so the samples can be written as users write them.

### Output is made again in the test

`tests/documentation.rs` has a small project for each output. It compares the shown lines with what specknit prints, in the same order, as
`tests/site.rs` does for the landing page.

### One version of the pages

A mark in the text tells what is not released. The version in `Cargo.toml` decides, so a release removes the marks without an edit.

### The README keeps its addresses

Other places link to sections of the README. An empty heading for each of them would be half of the file, so the links to the pages carry
the old names as anchors (issue 120).

## Project Structure

### Source Code (repository root)

```text
docs/                         # the pages
site/src/content.config.ts    # makes them pages of the site
site/src/docs/                # links, marks, navigation
site/src/components/docs/     # the line about the release
site/src/styles/docs.css
site/tests/docs.spec.ts
tests/documentation.rs
```

**Structure Decision**: `docs/` in the root, where `docs/migrations/` is already.

## Complexity Tracking

No violations.
