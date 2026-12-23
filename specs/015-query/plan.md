# Implementation Plan: Queries over requirements

**Branch**: `015-query` | **Date**: 2026-12-23 | **Spec**: [spec.md](./spec.md)

## Summary

`trace/lookup` turns names and paths into items, and the graph has the walks. The command only puts them together.

## Technical Context

**Language/Version**: Rust 1.100 or newer, edition 2024

**Primary Dependencies**: `strsim`, which clap uses already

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

### Distance in dependencies

A reader counts requirements. The way from a requirement to its design item is no step, so that a forwarding does not
change what depth 1 shows. A walk goes breadth first and expands each item once.

### All links between the items

A tree would repeat items that are reached in two ways. A list of items and a list of links explain every path and stay
small.

### Without a limit by default

A direction without `--depth` shows everything, because each item is listed once. Without a direction, the direct
dependencies are shown anyway.

### Similar names

`strsim` was in the dependency tree already, through clap.

### Labels as entity codes

Everything in a label that is no letter, digit or harmless sign is written as an entity code, and the names of the nodes
are numbers.

## Project Structure

### Source Code (repository root)

```text
src/trace/lookup.rs     # from names and paths to items
src/query/              # the command, its report and the diagram
tests/query.rs
```

**Structure Decision**: like the other commands.

## Complexity Tracking

No violations.
