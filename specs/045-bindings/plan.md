# Implementation Plan: Files that belong to a requirement

**Branch**: `045-bindings` | **Date**: 2026-12-26 | **Spec**: [spec.md](./spec.md)

## Summary

`src/bindings/` reads the `bindings.toml` of all features. The comparison with a base looks up the changed files on both sides, and everything
that uses the comparison gets a reason of its own kind.

## Technical Context

**Language/Version**: Rust, see the [platform](../../.specify/memory/stack.md#platform)

**Primary Dependencies**: none new

**Testing**: `cargo nextest run`

**Target Platform**: macOS for use, Linux in CI

**Constraints**: offline

## Constitution Check

| Principle | Result |
|-----------|--------|
| I. Stock flashtrace is the authority | Pass. The file has no tag syntax, and a test compares the verdicts |
| II. Traced requirements | Pass |
| III. No silent failures | Pass. Broken bindings are errors, and dead patterns are findings |
| IV. The user's text is safe | Pass. No command writes the file |
| V. One binary, no scripts | Pass |
| VI. Scope of the product | Pass. Asked for in issue 112 |
| VII. Scope of responsibility | Pass. Only files of the project are bound |

## Decisions

### A file for each feature

See the decision [Bind files to requirements in a file of each feature](../../.specify/memory/adr/0007-bind-files-to-requirements-in-a-file-of-each-feature.md), which also
compares it with named implementation items and with the two settings for files that exist.

### The lookup is a part of the comparison

`review::compare` has both sides already, and `impact`, `affected` and `test_plan` start from it. So each of them has the same answer.

### A broken base

A change that repairs the bindings must be able to pass. So the gate evaluates everything, and commands that give advice use the
bindings of the working tree.

### A changed binding is a reason of its own (issue 169)

The comparison has the bindings of both sides, so it also knows which of them only one side has. That is a reason apart from a changed file, because
the file may not have changed at all. `specknit policy diff` lists the same as weaker, since it is about what later changes will not find.

## Project Structure

```text
src/bindings/mod.rs     # the file, and which requirements have a path
src/review/mod.rs       # the changed files that are bound, on both sides
src/impact/, src/affected/, src/context/brief/   # reasons and the list in the brief
src/lint/bindings.rs    # what leads nowhere
tests/bindings.rs
```

**Structure Decision**: below `review`, which every user of a comparison shares.

## Complexity Tracking

No violations.
