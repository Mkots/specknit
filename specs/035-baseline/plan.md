# Implementation Plan: A baseline and what became of it

**Branch**: `035-baseline` | **Date**: 2026-12-24 | **Spec**: [spec.md](./spec.md)

## Summary

A baseline is one file with the text of the documents. The comparison restores them into a temporary directory and matches
requirements by ID.

## Technical Context

**Language/Version**: Rust, see the [platform](../../.specify/memory/stack.md#platform)

**Primary Dependencies**: none new

**Testing**: `cargo nextest run`

**Target Platform**: macOS for use, Linux in CI

**Constraints**: offline

## Constitution Check

| Principle | Result |
|-----------|--------|
| I. Stock flashtrace is the authority | Pass. The documents are stored as JSON, which flashtrace does not read |
| II. Traced requirements | Pass |
| III. No silent failures | Pass. A loss without a decision has exit code 1, and a damaged file 2 |
| IV. The user's text is safe | Pass. A baseline is never replaced |
| V. One binary, no scripts | Pass |
| VI. Small and personal | Pass. Asked for in issue 80 |
| VII. Scope of responsibility | Pass |

## Decisions

### A file instead of a Git revision

A squashed or rebased branch leaves a commit that nobody can fetch, and a project need not use Git. The file has everything, and its
checksum finds an edit by accident. It does not protect against a person who wants to forge one.

### Decisions in a table of their own

A mapping in the specifications would be handed over. Next to the baseline it is private, and it can change after the baseline was made.

### Same text, other revision

Whoever raises a revision says that the meaning changed. So the requirement is modified, even with the same text. A new text at the same
revision is modified, too, and marked.

### Scenarios of preserved requirements only

The outcomes of a modified requirement are expected to change, and naming each of them as a loss would hide the real ones.

## Project Structure

```text
src/baseline/mod.rs        # create and compare
src/baseline/snapshot.rs   # the file
src/baseline/decisions.rs  # the private table
src/baseline/report.rs
tests/baseline.rs
```

## Complexity Tracking

No violations.
