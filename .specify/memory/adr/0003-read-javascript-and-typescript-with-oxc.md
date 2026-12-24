# ADR-0003 — Read JavaScript and TypeScript with oxc

**Status** Accepted

**Date** 2026-12-24

**Scope** Test results and review inputs of JavaScript and TypeScript

**Supersedes** [ADR-0001](0001-discover-javascript-tests-with-tree-sitter.md)

## Context

specknit reads the tests of Vitest and Playwright, and what they rely on, without running them. A file that cannot be parsed is
not used, because a test might be missing. So each gap in the grammar makes the tests of a whole file unresolved.

The grammar of tree-sitter for TypeScript had its last release in November 2024. It does not know `using`, `import defer`,
`export type * as` and variance annotations, and it refuses `importOriginal<typeof import('./module')>()`, which is a common way to
mock a part of a module. Among 10,844 files of six open projects, it refused 63 that oxc reads, seven of them with tests.

The reason against oxc in ADR-0001 is gone: oxc 0.164 needs Rust 1.98, and the
[minimum of this project](../stack.md#platform) is newer.

## Decision

Parse JavaScript and TypeScript with oxc, in `src/runners/js_tests/` and `src/inputs/javascript/`. All its crates are pinned to the
same exact version. The tokens behind the fingerprints in `reviews.json` stay what tree-sitter made of them, as far as that is
simple, so that reviews stay valid.

## Alternatives

- **tree-sitter** stays small and its interface is stable, but a new grammar for TypeScript is not in sight.
- **SWC and Biome** bring at least as many dependencies. They were not tried.
- **Forks of the grammar** exist. They were not tried, and each has one maintainer.

## Consequences

- Current syntax is understood, and a file is parsed many times faster.
- The project has about 65 more crates. The C compiler stays necessary, because flashtrace needs it.
- oxc has a release almost every week, and many of them break something. Raise the version on purpose, all crates together.
- A few reviews become stale once: those that rely on code with, for example, template literal types, mapped types with `-?`, or
  character references in JSX, and those where the import of a type had counted as a module that is loaded.

## Related requirements

See [the specification of the runners](../../../specs/006-runners/spec.md) for `req:runners/fr-005` and `req:runners/fr-006`, and
[that of the review inputs](../../../specs/032-review-inputs/spec.md) for `req:review-inputs/fr-003`.

## References

- [oxc](https://docs.rs/oxc_parser)
- [The grammar of tree-sitter for TypeScript](https://github.com/tree-sitter/tree-sitter-typescript)
