# Implementation Plan: Two systems compared

**Branch**: `037-parity` | **Date**: 2026-12-24 | **Spec**: [spec.md](./spec.md)

## Summary

The environments are projects of the test runner. The comparison with the baseline says what each side has to show.

## Technical Context

**Language/Version**: Rust, see the [platform](../../.specify/memory/stack.md#platform)

**Primary Dependencies**: none new

**Testing**: `cargo nextest run`

**Target Platform**: macOS for use, Linux in CI

**Constraints**: offline

## Constitution Check

| Principle | Result |
|-----------|--------|
| I. Stock flashtrace is the authority | Pass. Tags are ordinary ones, and an old expectation has the old revision |
| II. Traced requirements | Pass |
| III. No silent failures | Pass. Missing evidence is never a pass, and an unusable report is exit code 2 |
| IV. The user's text is safe | Pass. Nothing is written |
| V. One binary, no scripts | Pass |
| VI. Small and personal | Pass. Asked for in issue 80 |
| VII. Scope of responsibility | Pass. Running the tests and the systems is up to QA |

## Decisions

### Projects instead of two sets of reports

Playwright runs one suite against several addresses as projects, and the reports have their names. So the reader of the reports needs no
change.

### The old expectation is a tag with the old revision

The baseline needs `test:registration/fr-002#1`, and the target `#2`. No new syntax is necessary. The trace of this workspace
calls the old one unwanted, which is right for the target.

### Every named project needs a result

With one browser of two, nobody would notice that the other one never ran.

## Project Structure

```text
src/parity/mod.rs      # expectations and evidence
src/parity/report.rs
tests/parity.rs
```

## Complexity Tracking

No violations.
