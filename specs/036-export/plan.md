# Implementation Plan: A specification to hand over

**Branch**: `036-export` | **Date**: 2026-12-24 | **Spec**: [spec.md](./spec.md)

## Summary

The handoff is built in memory, checked, shown to a person, and moved to its place in one step.

## Technical Context

**Language/Version**: Rust, see the [platform](../../.specify/memory/stack.md#platform)

**Primary Dependencies**: none new

**Testing**: `cargo nextest run`

**Target Platform**: macOS for use, Linux in CI

**Constraints**: offline

## Constitution Check

| Principle | Result |
|-----------|--------|
| I. Stock flashtrace is the authority | Pass. The result is an ordinary project for `flashtrace` |
| II. Traced requirements | Pass |
| III. No silent failures | Pass. Everything that is left out is named, and nothing is written after a finding |
| IV. The user's text is safe | Pass. Nothing in the project changes, and only a new or empty directory is written |
| V. One binary, no scripts | Pass |
| VI. Small and personal | Pass. Asked for in issue 80 |
| VII. Scope of responsibility | Pass. Access to the workspaces is up to the people, and the documentation says so |

## Decisions

### New numbers for everything

A gap after FR-002 or a revision 2 tells the reader that there was something else. References are checked while they are rewritten,
because afterwards the number of a removed requirement belongs to another one.

### Tables are generated

`scenarios.md` and `edges.md` hold reviews, names of environments and dismissed cases. Building them from the known columns lets through
only what is known. The columns stay those that `specknit scenarios` and `specknit edges` read.

### Comments block

Removing them would be easier, but a comment in a specification can be an instruction that somebody relies on. The author decides.

### Certain and possible phrases

"The old site" has one meaning. "No longer" is common in requirements about time. The first blocks, and the second is shown to the person
who confirms.

### The confirmation is a question on the terminal

As for the reviews of scenarios, an agent has none. A recorded review would need another file and a check whether it is current.

### `.specify/memory/` as the place for constraints

Links between the documents stay as they are, and `specknit init` in the target finds the constitution and keeps it.

## Project Structure

```text
src/export/mod.rs       # from the documents to the directory
src/export/collect.rs   # what may go along
src/export/clean.rs     # without history
src/export/rewrite.rs   # new numbers
src/export/private.rs   # private names
src/export/form.rs      # only text
src/export/check.rs     # without any other source
src/export/report.rs
tests/export.rs
```

## Complexity Tracking

No violations.
