# ADR-0012 — Keep the code of the website in its components

**Status** Proposed

**Date** 2026-12-26

**Scope** The website in `site/`

**Supersedes** None

## Context

[ADR-0004](0004-build-the-website-with-astro.md) chose Astro and noted that flashtrace reads no `.astro` files. So everything that a
requirement is about went into `.ts` and `.css` files, only to have a tag there. A section of the page was spread over up to three files, and the
components themselves were invisible to the trace.

flashtrace reads `.astro` files since 0.16.0, and specknit is [pinned](../stack.md#requirements) to 0.16.1.

## Decision

The texts, styles and scripts of a section are in its component, together with their tags. A file of its own is only for what something else
than a component needs: the settings of Astro, the loader of the documentation, Starlight or several components. Recorded output of specknit stays in `.txt`
files, which `tests/site.rs` compares with the program.

The page is still built with Astro, so ADR-0004 stays accepted. Only its rule about `.ts` and `.css` files no longer holds.

## Alternatives

- **Change nothing.** It works, and the pin alone would have needed 17 components in `.specknitignore`. The rule would have lost its
  reason, though.
- **Move only the tags** into the components and leave the texts and styles where they are. Then the tag would be on code that shows a
  text, and not on the text that the requirement is about.

## Consequences

- A section is read and changed in one place, and the trace leads to it.
- `tsc` does not read `.astro` files, so `astro check` checks them as well. It needs TypeScript 6, while the rest of the workspace has
  version 7. Look at this again when `@astrojs/check` supports it.
- flashtrace misses some comments in `.astro` files, and a `/*` in a string of the frontmatter, such as the pattern of a glob, makes it read the
  markup as a comment. `CONTRIBUTING.md` says what to avoid.

## Related requirements

The page is specified in [specs/038-site](../../../specs/038-site/spec.md). That samples on it are no items of the trace is `req:site/fr-013`.

## References

- [Stack: website](../stack.md#website)
- [Issue 192](https://github.com/Mkots/specknit/issues/192)
- [flashtrace: tags in Astro files](https://github.com/flashtrace/flashtrace/blob/v0.16.1/docs/code-tags.md#astro)
- [flashtrace: known limitations](https://github.com/flashtrace/flashtrace/blob/v0.16.1/docs/known-limitations.md)
