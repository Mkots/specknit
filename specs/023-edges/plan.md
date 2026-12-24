# Implementation Plan: Missing edge cases

**Branch**: `023-edges` | **Date**: 2026-12-24 | **Spec**: [spec.md](./spec.md)

## Summary

The skill finds candidates and talks to the user. The command joins two tables of the feature with the trace and says where
each case stands. Decisions that are no scenarios, and the text they were made for, are in an optional `edges.md`.

## Technical Context

**Language/Version**: Rust 1.100 or newer, edition 2024

**Primary Dependencies**: none new

**Testing**: `cargo nextest run`, on the withdrawals of issue 57

**Target Platform**: macOS for use, Linux in CI

**Project Type**: command-line tool with a library target

**Constraints**: offline, no new syntax for flashtrace, `scenarios.md` stays as it is

## Constitution Check

| Principle | Result |
|-----------|--------|
| I. Stock flashtrace is the authority | Pass. The table has names of requirements and no items |
| II. Traced requirements | Pass. Two requirements are about the texts of skills and have a test only |
| III. No silent failures | Pass. An entry that lacks something is unresolved, never clean |
| IV. The user's text is safe | Pass. An existing document is kept, and the command only reads |
| V. One binary, no scripts | Pass. The template and the skill are embedded |
| VI. Small and personal | Pass. Asked for in issue 57. The document is optional |

## Decisions

### A document of its own

`scenarios.md` has no place for a question, a reason or a dismissal, and its tables must not change. An accepted case has a line
in both: `edges.md` says why, `scenarios.md` says which tests. The name and the requirement connect them. A scenario without a
line in `edges.md` is a case too, so what exists is not proposed again.

### A fingerprint next to the revision

`/specknit-clarify` changes a requirement without code at the same revision. That is the time when edge cases are decided, so
the revision alone would miss the change. The needs do not count, because accepting a case adds one.

### Covered does not mean passed

The state answers whether somebody thought of the case and linked a test. Whether the test passes is for `scenarios` and
`verify`, and shown next to it.

### Tasks are found by the quoted name

The ID of a requirement is in many tasks. The name of the case in double quotes is in those that are for it.

## Project Structure

### Source Code (repository root)

```text
assets/skills/specknit-edges/       # the analysis
assets/skills/                      # the other skills carry it on
assets/templates/edges-template.md
src/edges/                          # table, states and report
src/scenarios/                      # shares the table and the view
src/feature/                        # edges setup
tests/edges.rs
tests/skills.rs
```

**Structure Decision**: a module of its own, on top of `scenarios/`, `trace/` and `context/`.

## Complexity Tracking

No violations.
