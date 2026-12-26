# ADR-0005 — Publish the documentation with Starlight

**Status** Accepted

**Date** 2026-12-26

**Scope** The documentation in `docs/` and its pages in `site/`

**Supersedes** None

## Context

The documentation was in the README, in the wiki and on the website, and the three had to be kept in step by hand. The wiki is a Git
repository of its own, so no pull request and no test covers it ([issue 119](https://github.com/Mkots/specknit/issues/119)). The
documentation moves into `docs/`, as Markdown that GitHub shows as well. The website is built with Astro since
[ADR-0004](0004-build-the-website-with-astro.md), which expected this step.

About 30 pages need a navigation, a search and a layout for small screens.

## Decision

Starlight, the documentation theme of Astro, makes the pages below `/specknit/docs/` in the same build. The landing page keeps its own
layout. The files in `docs/` have no front matter and no syntax that GitHub does not know: a small loader in `site/` takes the title from
the heading and turns the links between files into links between pages.

## Alternatives

- **Astro without a theme** needs no new dependency, but the navigation, the search and their accessibility would be code of this project.
- **The wiki, generated from `docs/`** keeps the old addresses, but a workflow would need a token that can write to it, and its pages
  cannot be tested before they are public.
- **Only Markdown on GitHub** needs nothing at all, and has no search over the documentation alone.
- **VitePress or Docusaurus** would be a second framework next to Astro. They were not tried.

## Consequences

- Another 300 packages are in the lock file, and Starlight follows each major version of Astro with a delay.
- The search is a file of the website (Pagefind). It asks no other host.
- The loader depends on an interface of Astro for content. If a new version breaks it, the build fails.
- Look at this again if Starlight holds back an update of Astro for long.

## Related requirements

The documentation is specified in [specs/049-documentation](../../../specs/049-documentation/spec.md), above all in
`req:documentation/fr-001` and `req:documentation/fr-007`.

## References

- [Stack: website](../stack.md#website)
- [Starlight](https://starlight.astro.build/)
