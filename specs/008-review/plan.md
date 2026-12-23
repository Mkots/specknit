# Implementation Plan: Review of requirement changes

**Branch**: `008-review` | **Date**: 2026-12-23 | **Spec**: [spec.md](./spec.md)

## Summary

The files of the merge base are written to a temporary directory and read by the same code as the working tree. Two lists
of requirements are compared, and the evidence of both sides is put next to each other.

## Technical Context

**Language/Version**: Rust 1.89 or newer, edition 2024

**Primary Dependencies**: none new. Runs `git`

**Testing**: `cargo nextest run`, on a copy of `examples/turborepo` in a repository of its own

**Target Platform**: macOS for use, Linux in CI

**Project Type**: command-line tool with a library target

**Constraints**: offline and read-only

**Scale/Scope**: one command

## Constitution Check

| Principle | Result |
|-----------|--------|
| I. Stock flashtrace is the authority | Pass. Items come from flashtrace, and `trace` does not change |
| II. Traced requirements | Pass |
| III. No silent failures | Pass. Without a base there is no result but an error |
| IV. The user's text is safe | Pass. Nothing in the project is written |
| V. One binary, no scripts | Pass. `git` is needed for this comparison only |
| VI. Small and personal | Pass. No HTML report and no GitHub Actions output yet |

## Decisions

### A copy of the base instead of a parser for diffs

A diff of lines does not say which requirement a line belongs to. With both trees on disk, flashtrace reads both.
`git cat-file` writes the copy, not `git worktree`, which changes the repository, and not `git checkout-index`, which
runs filters.

### The whole text of a requirement

flashtrace keeps the first paragraph. Later paragraphs and lists also say what has to be done, so the review compares
everything up to the next heading or ID.

### Exit code 0

A changed text is a question. `trace` stays the gate for links.

## Project Structure

### Source Code (repository root)

```text
src/git.rs                   # merge base, changed files, copy of the base
src/trace/requirements.rs    # requirements with their text and evidence
src/review/                  # the comparison and its report
tests/review.rs
tests/common/example.rs      # the example in a repository
```

**Structure Decision**: the lookup of requirements is in `trace/`, because it uses flashtrace and other commands need it.

## Complexity Tracking

No violations.
