# Implementation Plan: Dependencies between requirements

**Branch**: `014-dependencies` | **Date**: 2026-12-23 | **Spec**: [spec.md](./spec.md)

## Summary

The lookup of requirements gets a graph of the references between them, made from the items that flashtrace analyzed. The
commands that show code and tests stop at the border of a requirement.

## Technical Context

**Language/Version**: Rust 1.100 or newer, edition 2024

**Primary Dependencies**: none new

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

### Another requirement, or the design of another feature

flashtrace has one kind of need. The kind of the ID and its group say whether it is a part of the requirement or something
that it relies on. A design item without a group, or of the same feature, stays a part, as it was.

### Forwardings as flashtrace applies them

`review` also follows a forwarding for an older revision, to find where the evidence was. For dependencies only the
effective one counts, because the needs of the requirement apply again otherwise.

### The line of a reference

flashtrace keeps the line of the item only. The line of the reference is looked up in the text with its own parser for
references. If it is not found, the line of the item is shown.

## Project Structure

### Source Code (repository root)

```text
src/trace/graph.rs           # links, both directions, walks
src/trace/requirements.rs    # requirements with their own evidence
tests/dependencies.rs
tests/fixtures/conformance/  # the cases, compared with flashtrace
```

**Structure Decision**: the graph is in `trace/`, because it uses flashtrace and other commands need it.

## Complexity Tracking

No violations.
