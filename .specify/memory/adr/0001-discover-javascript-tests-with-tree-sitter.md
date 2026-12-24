# ADR-0001 — Discover JavaScript tests with tree-sitter

**Status** Superseded

**Date** 2026-12-23

**Scope** Test results of JavaScript and TypeScript

**Supersedes** None

**Superseded by** [ADR-0003](0003-read-javascript-and-typescript-with-oxc.md)

## Context

`specknit verify` matches the tags in the source to the tests in a report. It has to work offline and must not execute the
JavaScript of the project.

This record was written afterwards, on 2026-12-24, from the [plan of the runners](../../../specs/006-runners/plan.md#tree-sitter-as-the-parser).
At the time of the decision, the minimum Rust version was 1.89.

## Decision

Parse the declarations of tests with tree-sitter and its grammars for TypeScript and TSX. A file with a syntax error is not used,
because a test might be missing.

## Alternatives

- **oxc** needed a newer Rust compiler than the project supported.
- **SWC** brought a very large tree of dependencies.

## Consequences

- Verification works without Node.js. A test whose title is not a constant remains unresolved and is reported.
- The build needs a C compiler, which flashtrace needs already for the static binaries.
- The reason against oxc depends on the compiler. Compare it with the [current minimum](../stack.md#platform) before you rely on
  it.

## Related requirements

See [the specification of the runners](../../../specs/006-runners/spec.md) for `req:runners/fr-005` and `req:runners/fr-006`.

## References

- [Issue 66](https://github.com/Mkots/specknit/issues/66), which describes this decision
