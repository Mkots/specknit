# Implementation Plan: Areas of the product

**Branch**: `055-areas` | **Date**: 2026-12-26 | **Spec**: [spec.md](./spec.md)

## Summary

One table in `src/cli/areas.rs` says which commands an area has. The help of specknit is written from it and from the
descriptions that clap has.

## Technical Context

**Language/Version**: Rust 1.100 or newer, edition 2024

**Primary Dependencies**: clap, no new ones

**Testing**: `cargo nextest run`

**Target Platform**: macOS for use, Linux in CI

**Project Type**: command-line tool with a library target

**Constraints**: offline

## Constitution Check

| Principle | Result |
|-----------|--------|
| I. Stock flashtrace is the authority | Pass. Nothing about tracing changes |
| II. Traced requirements | Pass |
| III. No silent failures | Pass. A command without an area is still shown |
| IV. The user's text is safe | Pass. Nothing is written |
| V. One binary, no scripts | Pass |
| VI. Focused and simple | Pass. The feature amends this principle to version 2.0.0, as the owner decided in issue 123 |
| VII. Scope of responsibility | Pass |

## Decisions

### A template for the help

clap cannot group subcommands. Its template takes a finished text for them, and keeps the usage, the options and the help of
each command as they are.

### Commands that check are Core

`scenarios`, `edges`, `untraced`, `lint` and `approve` decide or protect what the gate says. `query`, `matrix` and `tests` show
the same data. `init` and `check` come before everything else. `context`, `stack` and `adr` prepare work, so they are Delivery.

### A table and no attribute of each command

The whole division can be read in one place, and its order is the order of the help.

## Project Structure

### Source Code (repository root)

```text
src/cli/areas.rs     # the table and the help
src/cli/mod.rs       # parses with it
tests/cli.rs         # help, completeness, documentation
```

**Structure Decision**: Next to the arguments that it groups.

## Complexity Tracking

No violations.
