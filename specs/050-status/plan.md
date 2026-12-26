# Implementation Plan: Where the project stands

**Branch**: `050-status` | **Date**: 2026-12-26 | **Spec**: [spec.md](./spec.md)

## Summary

`src/status/` asks the gate, the matrix and the review, and shows their answers in one place. It has no rule of its own for what
is implemented, verified or reviewed.

## Technical Context

**Language/Version**: Rust, see the [platform](../../.specify/memory/stack.md#platform)

**Primary Dependencies**: none new

**Testing**: `cargo nextest run`

**Target Platform**: macOS for use, Linux in CI

**Constraints**: offline, and no file of the project is written

## Constitution Check

| Principle | Result |
|-----------|--------|
| I. Stock flashtrace is the authority | Pass. The links are those of the trace |
| II. Traced requirements | Pass |
| III. No silent failures | Pass. What is unknown is shown as unknown, and exit code `2` stays for no answer at all |
| IV. The user's text is safe | Pass. Nothing is written |
| V. One binary, no scripts | Pass |
| VI. Small and personal | Pass. Asked for in issue 117 |
| VII. Scope of responsibility | Pass |

## Decisions

### Built on the reports, not on the evaluators

`status` counts what is in `GateReport`, and `explain` picks one requirement from it. So a new check or a new code of the gate shows up here by
itself: a code without a label of its own is counted under its code, with `specknit gate` as the command.

### Links by the gaps of the matrix

flashtrace says `uncovered-need` for missing code and for a missing test. The matrix already tells them apart, so a finding about links
is counted under the gaps of its requirement.

### `explain` next to `query`

`query` can start from a feature or a file, follows links and draws them. `explain` evaluates one requirement. It takes the first part of its output
from `query`, so both say the same, and neither replaces the other.

### The project is read several times

The gate, the matrix and the query each trace the project. That costs time and no correctness. One snapshot for all of them is issue 109.

## Project Structure

```text
src/status/mod.rs       # the numbers, and what both commands need
src/status/problems.rs  # from findings to problems and next steps
src/status/explain.rs   # one requirement with its reasons
src/status/report.rs    # text and JSON of both
assets/claude-md.md     # names `specknit status` as the first command
tests/status.rs
```

**Structure Decision**: a command like the others, on top of `gate/`, `matrix/`, `review/` and `query/`.

## Complexity Tracking

No violations.
