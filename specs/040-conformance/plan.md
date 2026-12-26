# Implementation Plan: Reporters for other test runners

**Branch**: `040-conformance` | **Date**: 2026-12-26 | **Spec**: [spec.md](./spec.md)

## Summary

`src/reporter/` reads reports with the code of `specknit verify`, and compares them with a fixed list of cases. The package
`packages/reporter-core` is published as `@mkots/specknit-reporter-sdk`.

## Technical Context

**Language/Version**: Rust and TypeScript, see the [platform](../../.specify/memory/stack.md#platform)

**Primary Dependencies**: none new

**Testing**: `cargo nextest run`, and Vitest for what real runners report

**Constraints**: offline, no plugins

## Constitution Check

| Principle | Result |
|-----------|--------|
| I. Stock flashtrace is the authority | Pass. Tags and the trace do not change |
| II. Traced requirements | Pass |
| III. No silent failures | Pass. A case without reports is a defect, and what is left out is shown |
| IV. The user's text is safe | Pass. The commands only read |
| V. One binary, no scripts | Pass. The cases are in the binary |
| VI. Focused and Simple | Pass. Asked for in issue 113, and nobody needs it to use specknit |
| VII. Scope of responsibility | Pass. The author runs the runner |

## Decisions

### The author runs the tests

specknit cannot start an unknown runner. It prescribes tests by their titles and what has to happen in them, and the author keeps the
reports. So the suite works for any language, and the command stays a reader.

### One reader

The commands use the parser and the joining of `specknit verify`. A second implementation of the rules could accept what `verify`
refuses.

### No file has to exist

`verify` refuses a report whose files do not exist, because it is about another project. The author of a reporter has only the reports, so
this check is left to `verify`.

### Reports of the official reporters

The tests of the packages run the real runners and keep the reports in `.specknit/conformance/`. `scripts/tasks/dogfood.sh` gives
them to the command, in the same job of CI.

### The package keeps its directory

Only the name on npm is new. The official reporters still bundle it, so nobody has to install two versions that fit.

### The example

The test runner of Node.js has reporters, tells positions as V8 does, and needs no installation. That makes it a complete example that
is also of use.

## Project Structure

```text
src/reporter/mod.rs                     # both commands
src/reporter/cases.rs                   # the cases
schemas/conformance/                    # an example of each, valid and broken
packages/reporter-core/                 # the package, with examples/node-test.mjs
packages/*/test/conformance.test.ts     # reports of real runs
docs/guides/writing-a-reporter.md
tests/reporter.rs
```

**Structure Decision**: a module of its own, on top of `runners/` and `verify/`.

## Complexity Tracking

No violations.
