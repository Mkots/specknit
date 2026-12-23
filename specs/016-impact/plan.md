# Implementation Plan: Impact of a change

**Branch**: `016-impact` | **Date**: 2026-12-23 | **Spec**: [spec.md](./spec.md)

## Summary

The graph of the working tree is joined with that of the base. A walk downstream from the changed items gives the effect,
once for those with a changed definition and once for all.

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

### One graph for both sides

A removed requirement still has consumers, and a consumer can have lost its reference. Items are matched by their ID
without the revision, as in `review`. What only the base has is marked.

### Two degrees

A changed definition is a fact. A changed file with a tag is a hint, because the change may be in another part of it. More
degrees would only look precise.

### The same answer in other commands

`review` names the consumers of a changed requirement. `tests` adds the packages with tests of requirements that rely on a
changed one, to those that might be affected. `context` shows the dependencies of a task's requirements.

## Project Structure

### Source Code (repository root)

```text
src/impact/             # the command, also used by test_plan
src/review/mod.rs       # the comparison with the joined graph
src/trace/graph.rs      # joining two graphs
tests/impact.rs
```

**Structure Decision**: like the other commands.

## Complexity Tracking

No violations.
