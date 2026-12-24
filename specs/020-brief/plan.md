# Implementation Plan: Brief of a change

**Branch**: `020-brief` | **Date**: 2026-12-24 | **Spec**: [spec.md](./spec.md)

## Summary

The effect comes from `impact`, the way upstream from the graph behind `query`, and the gaps from `matrix`. The brief joins the
three by requirement, adds the constitution, and is cut to size at the end.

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
| I. Stock flashtrace is the authority | Pass. Every link comes from its analysis |
| II. Traced requirements | Pass |
| III. No silent failures | Pass. What is left out is counted, and what is unknown is named |
| IV. The user's text is safe | Pass. No document is written |
| V. One binary, no scripts | Pass |
| VI. Small and personal | Pass. Asked for in issue 48 |
| VII. Scope of responsibility | Pass. Only artifacts in the project are looked at |

## Decisions

### An option of `context` and not a command

Both answer what an agent needs before it starts. The context is about tasks, the brief about requirements.

### One analysis

`impact` and `matrix` get functions that take requirements which are loaded already, so that all parts describe the same
state and the project is traced only once more, by the inspection of the tests.

### Lists that refer to each other by ID

The text of a requirement is in one list only. Paths, gaps, code and tests name its ID. That removes duplicates without
rules about where a shared dependency belongs.

### Cut by importance

The entries have a fixed order of importance. The longest beginning of it that fits is searched for by rendering the
output, so the limit holds for text and JSON alike. Before that, a long constitution is cut to a third of the limit.

### Quoted text

In Markdown every line of the constitution and of a requirement is part of a block quote, and other values are code spans
or escaped.

## Project Structure

### Source Code (repository root)

```text
src/context/brief/mod.rs      # collecting the parts
src/context/brief/limit.rs    # cutting to size
src/context/brief/report.rs   # Markdown
src/impact/, src/matrix/      # functions for loaded requirements
tests/brief.rs                # also the whole way through an upgrade
```

**Structure Decision**: A directory below `context/`, which has the command.

## Complexity Tracking

No violations.
