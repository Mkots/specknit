# Implementation Plan: Focused test runs

**Branch**: `010-test-plan` | **Date**: 2026-12-23 | **Spec**: [spec.md](./spec.md)

## Summary

The review gives changed files and requirements. Trace links and manifests turn them into packages, and the code of
`verify` says what is known about each test.

## Technical Context

**Language/Version**: Rust 1.89 or newer, edition 2024

**Primary Dependencies**: none new

**Testing**: `cargo nextest run`, on a copy of `examples/turborepo` with reports as Vitest and Playwright write them

**Target Platform**: macOS for use, Linux in CI

**Project Type**: command-line tool with a library target

**Constraints**: offline, runs no tests

**Scale/Scope**: one command

## Constitution Check

| Principle | Result |
|-----------|--------|
| I. Stock flashtrace is the authority | Pass |
| II. Traced requirements | Pass |
| III. No silent failures | Pass. Missing reports and uncertain scope are named |
| IV. The user's text is safe | Pass. Nothing is written |
| V. One binary, no scripts | Pass. The commands are only suggested |
| VI. Small and personal | Pass. pnpm only |

## Decisions

### A small reader for the list of packages

`pnpm-workspace.yaml` needs one list of strings. Reading its two usual forms and refusing the rest avoids a dependency
on a YAML parser.

### Look without a verdict

`verify` stops at the first report that is missing or too old, and has to. The plan uses the same loading, matching and
age check, and records the state instead. So the two cannot disagree about a result.

### A changed test selects only its own package

The other tests of its requirement say nothing about it. A changed implementation selects all tests of its requirement.

### Follow the patterns instead of searching everywhere

The search visited every directory of the project, also build output with thousands of them. `packages/*` says where to look, so only these
directories are read. `**` says it only in part. There, what Git ignores is left out, as everywhere else in specknit. pnpm would find a package in
an ignored directory in both cases, but one behind `**` is a copy in some build output far more often than a package.

## Project Structure

### Source Code (repository root)

```text
src/workspace.rs             # packages of a pnpm workspace
src/test_plan/               # selection, commands and report
src/verify/inspection.rs     # state of each tag
tests/test_plan.rs
```

**Structure Decision**: the state of a tag belongs to `verify/`, because the matching is private there.

## Complexity Tracking

No violations.
