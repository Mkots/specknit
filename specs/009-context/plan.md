# Implementation Plan: Context for agents

**Branch**: `009-context` | **Date**: 2026-12-23 | **Spec**: [spec.md](./spec.md)

## Summary

The commands of the skills get `--feature`. A new command reads `tasks.md`, looks the requirements up like the review
does, and names the sections of the design that mention them.

## Technical Context

**Language/Version**: Rust 1.89 or newer, edition 2024

**Primary Dependencies**: none new

**Testing**: `cargo nextest run`, on a copy of `examples/turborepo`

**Target Platform**: macOS for use, Linux in CI

**Project Type**: command-line tool with a library target

**Constraints**: read-only, no new syntax in `tasks.md`

**Scale/Scope**: one command and one option

## Constitution Check

| Principle | Result |
|-----------|--------|
| I. Stock flashtrace is the authority | Pass |
| II. Traced requirements | Pass |
| III. No silent failures | Pass. Missing metadata is called unknown |
| IV. The user's text is safe | Pass. `context` writes nothing |
| V. One binary, no scripts | Pass |
| VI. Small and personal | Pass. No assignment of tasks and no locks between sessions |

## Decisions

### Places instead of copies

The plan and the contracts are named with their lines. The agent reads the source, and the output stays small.

### Mentions decide what is relevant

A section belongs to a task if it has the ID, the label such as `FR-001`, or a path of the task. Nothing is guessed from
similar words.

## Project Structure

### Source Code (repository root)

```text
src/feature/active.rs        # choice of the feature
src/context/                 # tasks, sections, warnings and the report
assets/skills/               # use of the option and the command
tests/context.rs
tests/skills.rs
```

**Structure Decision**: a module of its own, because it combines `feature/` and `trace/`.

## Complexity Tracking

No violations.
