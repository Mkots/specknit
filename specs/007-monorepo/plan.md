# Implementation Plan: Monorepos

**Branch**: `007-monorepo` | **Date**: 2026-12-23 | **Spec**: [spec.md](./spec.md)

## Summary

specknit already finds the root from any directory and traces the whole tree. This feature fixes that behaviour with
tests, adds a check for generated files that are traced, and adds an example that CI runs with the real tools.

## Technical Context

**Language/Version**: Rust 1.89 or newer, edition 2024. The example needs Node.js 22.18 or newer

**Primary Dependencies**: none new. The example uses pnpm, Turborepo, Vitest and Playwright

**Testing**: `cargo nextest run`, and the CI job `monorepo example`

**Target Platform**: macOS for use, Linux in CI

**Project Type**: command-line tool with a library target

**Constraints**: `trace` keeps flashtrace's verdict

**Scale/Scope**: one check, one example

## Constitution Check

| Principle | Result |
|-----------|--------|
| I. Stock flashtrace is the authority | Pass. Files are excluded by ignore rules only, which flashtrace follows too |
| II. Traced requirements | Pass |
| III. No silent failures | Pass. Generated files that are traced are named |
| IV. The user's text is safe | Pass. Nothing is written |
| V. One binary, no scripts | Pass. The example is not part of the binary |
| VI. Small and personal | Pass. No plugin for Turborepo and no nested projects |

## Decisions

### Ignore rules instead of a list in specknit

If specknit skipped `.turbo/` or the report directories by itself, `flashtrace` could find a defect where
`specknit trace` finds none. The project ignores them, and `specknit check` says when it does not.

### One test tag for each package

An ID can be defined once. A requirement that needs tests in several packages names the others in `Needs:`, such as
`test:greeting/fr-001-page`. This is stock flashtrace.

### Tests on the example

The integration tests copy the example and run specknit in it, so the example cannot fall behind.

## Project Structure

### Source Code (repository root)

```text
src/check.rs                 # generated files
src/trace.rs                 # list of traced files
examples/turborepo/          # the example
tests/monorepo.rs
.github/workflows/ci.yml     # job "monorepo example"
```

**Structure Decision**: no new module.

## Complexity Tracking

No violations.
