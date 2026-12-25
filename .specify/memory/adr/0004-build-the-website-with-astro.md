# ADR-0004 — Build the website with Astro

**Status** Accepted

**Date** 2026-12-25

**Scope** The website in `site/`

**Supersedes** None

## Context

specknit gets a landing page on GitHub Pages ([issue 86](https://github.com/Mkots/specknit/issues/86)). GitHub Pages serves static
files. The layout is made for this one page and follows no theme. The repository has a pnpm workspace with Node.js already, for
the [reporters](../stack.md#test-results).

The documentation stays in the README and the wiki.

## Decision

The page is built with Astro in `site/`, a package of the pnpm workspace. GitHub Actions builds, tests and publishes it. The
result is HTML and CSS with little JavaScript, and no framework runs in the browser.

flashtrace reads no `.astro` files. Texts, styles and behaviour that a requirement is about are therefore in `.ts` and `.css` files,
which have the tags. The `.astro` files only arrange them.

## Alternatives

The owner chose Astro in the discussion before issue 86, so this record holds the choice and no new comparison. Jekyll came up
there: it would add Ruby to a repository that does not use it, and its themes do not help with a layout of our own.

## Consequences

- Astro and its dependencies are in the lock file of the workspace, and Dependabot and the scanners look at them.
- Starlight can be added to the same site if the documentation ever moves there.
- Look at this again if the site needs a server, or if a new major version of Astro costs more than the page is worth.

## Related requirements

The page is specified in [specs/038-site](../../../specs/038-site/spec.md). How it is published is `req:site/fr-012`.

## References

- [Stack: website](../stack.md#website)
- [Astro: deploy to GitHub Pages](https://docs.astro.build/en/guides/deploy/github/)
