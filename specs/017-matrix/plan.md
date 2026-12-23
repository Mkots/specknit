# Implementation Plan: Traceability matrix

**Branch**: `017-matrix` | **Date**: 2026-12-23 | **Spec**: [spec.md](./spec.md)

## Summary

A row combines a requirement of `trace`, the state of its tests from `verify` and the approval of its document.

## Technical Context

**Language/Version**: Rust 1.100 or newer, edition 2024

**Primary Dependencies**: the feature `macros` of MiniJinja

**Testing**: `cargo nextest run`

**Target Platform**: macOS for use, Linux in CI

**Project Type**: command-line tool with a library target

**Constraints**: offline and read-only

## Constitution Check

| Principle | Result |
|-----------|--------|
| I. Stock flashtrace is the authority | Pass. Every link comes from its analysis, and `trace` does not change |
| II. Traced requirements | Pass |
| III. No silent failures | Pass. What cannot be found or resolved is named |
| IV. The user's text is safe | Pass. No document is written |
| V. One binary, no scripts | Pass |
| VI. Small and personal | Pass. Asked for in issue 45 |

## Decisions

### A list of gaps

One state for a row would have to rank a failed test against an outdated implementation, and hide one of them. The row
names every gap instead.

### Exit code 0

The matrix is for reading. `trace` and `verify` are the gates.

### No run summary for GitHub Actions

`verify` writes one already.

## Project Structure

### Source Code (repository root)

```text
src/matrix/                 # the rows and the report
assets/reports/matrix.html
tests/matrix.rs
```

**Structure Decision**: like the other reports.

## Complexity Tracking

No violations.
