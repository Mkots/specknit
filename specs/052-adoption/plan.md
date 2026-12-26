# Implementation Plan: Start in an existing project

**Branch**: `052-adoption` | **Date**: 2026-12-26 | **Spec**: [spec.md](./spec.md)

## Summary

`src/adoption/` owns the record and compares it with the files that `untraced` finds. The gate excuses what is recorded, and turns the rest into findings.

## Technical Context

**Language/Version**: Rust, see the [platform](../../.specify/memory/stack.md#platform)

**Primary Dependencies**: none new

**Storage**: `.specify/adoption.json`, committed

**Testing**: `cargo nextest run`

**Target Platform**: macOS for use, Linux in CI

**Constraints**: offline, and the same record on each computer

## Constitution Check

| Principle | Result |
|-----------|--------|
| I. Stock flashtrace is the authority | Pass. Defects of the trace are never excused |
| II. Traced requirements | Pass |
| III. No silent failures | Pass. A missing record is an error, and the record cannot grow without a word |
| IV. The user's text is safe | Pass. Only the record is written, and no gap enters an existing one without `--accept-new` |
| V. One binary, no scripts | Pass |
| VI. Focused and simple | Pass. Nothing changes without the table `[adoption]` |
| VII. Scope of responsibility | Pass |

## Decisions

### `adoption record`, not `baseline`

`specknit baseline` freezes requirements for a rewrite. A second meaning of the word would send people to the wrong command.

### A record in the repository, not a comparison with a base

`untraced --base` forgets a gap as soon as it is merged. A file with one line for each gap is the same everywhere, needs no history, and shows in the review of a
pull request that somebody added one.

### A closed gap fails the gate

If it stayed in the record, the file could lose its link again and nobody would hear of it. The price is one more command after an old file got its
requirement.

### No option to allow a regression

Issue 115 proposed `prevent_regression`. Set to false, it would make the record pointless, and `--accept-new` does the same for one change, visibly.

### The policy is excused by revision

A requirement that gets a new revision is a changed one, so what the policy demands is due from then on.

## Project Structure

```text
src/adoption/mod.rs     # the numbers, and how the record is written
src/adoption/record.rs  # the file, and the files that it excuses
src/adoption/report.rs  # text and JSON
src/gate/adoption.rs    # findings of the gate
src/scaffold/setup.rs   # the setting for `init --existing`
.specify/adoption.json  # the record of this repository
docs/guides/existing-project.md
tests/adoption.rs
```

**Structure Decision**: a module of its own, because the gate, `init` and the status need it.

## Complexity Tracking

No violations.
