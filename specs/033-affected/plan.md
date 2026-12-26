# Implementation Plan: Check only what a change affects

**Branch**: `033-affected` | **Date**: 2026-12-24 | **Spec**: [spec.md](./spec.md)

## Summary

`src/affected/` turns a comparison with the base into the requirements to evaluate, with reasons. The gate evaluates
them, and `specknit tests` plans their tests.

## Technical Context

**Language/Version**: Rust, see the [platform](../../.specify/memory/stack.md#platform)

**Primary Dependencies**: none new

**Testing**: `cargo nextest run`

**Target Platform**: macOS for use, Linux in CI

**Constraints**: offline, and no file of the project is written

## Constitution Check

| Principle | Result |
|-----------|--------|
| I. Stock flashtrace is the authority | Pass. The trace is always that of the whole project |
| II. Traced requirements | Pass |
| III. No silent failures | Pass. Each reason to evaluate more is in the report |
| IV. The user's text is safe | Pass. The base is unpacked into a temporary directory |
| V. One binary, no scripts | Pass |
| VI. Small and personal | Pass. Asked for in issue 68 |
| VII. Scope of responsibility | Pass. Runners stay responsible for running tests |

## Decisions

### The package is the smallest unit

A test can start a server or read a directory without an import that says so. Inside of a package nobody can prove that a change does not
reach a test, but reports are made for each package anyway. So a changed file selects its package and those that depend on it.
Imports add what the manifests do not say.

### Both sides

The links between requirements and the imports are followed in the base, too. Otherwise a deleted file would have no consumers.

### A missing base is no error

The gate can do more than it was asked for, so it evaluates everything and says why. The plan cannot name a change without a base and
stays an error, which recommends the full suite.

### No index on disk

Every file is parsed at most once for each side. A cache would have to be right about every setting, and the reports, not the
sources, are what takes time in CI.

### An empty evaluation is no verdict of its own

`verdict` keeps `pass`, `fail` and `error`, so that nobody who reads it breaks. The field `evaluation` next to it says whether the verdict is
about any requirement. For people, the first word changes, because the line below it is easy to miss.

### Refusing it is a rule about files

A repository has files that affect nothing and should not, so a general switch would fail for each corrected README. Which files need a
requirement is known to the project, not to specknit.

## Project Structure

```text
src/affected/mod.rs     # the selection
src/affected/reach.rs   # which files code and tests rely on
src/verify/reports.rs   # reports of other packages are left out
src/test_plan/          # uses the selection
benches/gate.rs         # the benchmark
tests/affected.rs
```

**Structure Decision**: between `impact/` and the commands that use the selection.

## Complexity Tracking

No violations.
