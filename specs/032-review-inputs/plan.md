# Implementation Plan: Reviews that know what a test relies on

**Branch**: `032-review-inputs` | **Date**: 2026-12-24 | **Spec**: [spec.md](./spec.md)

## Summary

`src/inputs/` follows from a test what it relies on and returns a set of declarations and files with fingerprints. A
review stores this set, and later both sets are compared.

## Technical Context

**Language/Version**: Rust, see the [platform](../../.specify/memory/stack.md#platform)

**Primary Dependencies**: none new. tree-sitter reads JavaScript, `syn` and `proc-macro2` read Rust

**Testing**: `cargo nextest run`

**Target Platform**: macOS for use, Linux in CI

**Constraints**: offline, and no file of the project is written

## Constitution Check

| Principle | Result |
|-----------|--------|
| I. Stock flashtrace is the authority | Pass. Nothing here is syntax for it |
| II. Traced requirements | Pass |
| III. No silent failures | Pass. What cannot be followed makes a review unverifiable |
| IV. The user's text is safe | Pass. Only `scenarios approve` writes, after a confirmation |
| V. One binary, no scripts | Pass |
| VI. Small and personal | Pass. Asked for in issue 68 |
| VII. Scope of responsibility | Pass. Runners stay responsible for running tests |

## Decisions

### Names instead of a type checker

In a module, a declaration relies on every top-level declaration whose name occurs in it. A local variable with the same name leads to
too many inputs and never to too few. Real scopes would need a compiler for each language.

### The tag marks the code under test

A test imports the code that it tests, and a review is not about that. The trace already says which files these are. The limit is
shown in the preview, so a helper in such a file is not lost silently.

### Data by its name

A string that names an existing file, from the file with the string, its package or the root, is an input. That finds fixtures
without knowing the functions that read them.

### Paths that leave the project

The paths of a manifest are resolved by name from its directory, and one that leaves the project ends the search with the name of the
manifest. `Files` refuses such a path once more when it looks for a file or reads one. For `exports` and `imports`, one condition that
leaves is enough, because which one counts is up to who imports. `extends`, `references` and `baseUrl` of a `tsconfig.json` say nothing
about a single import, so they are only a reason for doubt if nothing else is found: a project below the root of a repository often extends a
configuration above it.

### Whole files for Rust

Macros and globs hide names in Rust. Inside of the test's file single items are told apart, and beyond it a module counts as a
whole.

### A new version of the record

Version 2 holds the inputs. Version 1 is still read, so other reviews are not lost, but a review without inputs cannot be compared. It is
unverifiable: calling it stale would claim a change that nobody saw.

## Project Structure

```text
src/inputs/mod.rs          # the set, and the walk
src/inputs/files.rs        # files that were read, declared inputs, fingerprints
src/inputs/javascript/     # modules (module), what an import leads to (resolve), configuration of runners (settings)
src/inputs/rust.rs         # items and modules
src/scenarios/             # record, comparison and preview
src/config/                # scenarios.inputs
tests/review_inputs.rs
```

**Structure Decision**: below `scenarios/` and the selection of affected requirements, which both use it.

## Complexity Tracking

No violations.
