# Implementation Plan: Layers of the code

**Branch**: `056-layers` | **Date**: 2026-12-26 | **Spec**: [spec.md](./spec.md)

## Summary

The modules in `src/lib.rs` become private and are grouped by layer. A test reads the groups and every `crate::` path in `src/`.

## Technical Context

**Language/Version**: Rust, see the [platform](../../.specify/memory/stack.md#platform)

**Primary Dependencies**: none new

**Testing**: `cargo nextest run`

**Constraints**: The output and the exit codes of all commands stay the same

## Constitution Check

| Principle | Result |
|-----------|--------|
| I. Stock flashtrace is the authority | Pass. Only `src/trace/` and `src/lint/` use it, as before |
| II. Traced requirements | Pass |
| III. No silent failures | Pass. A module without a layer fails the test |
| IV. The user's text is safe | Pass |
| V. One binary, no scripts | Pass. The check is a test of this repository |
| VI. Focused and simple | Pass. Asked for in issue 111. No new crates, and directories stay where they are |
| VII. Scope of responsibility | Pass |

## Decisions

The layers are a decision about the whole project, see [ADR-0010](../../.specify/memory/adr/0010-order-the-modules-in-layers-and-keep-them-private.md).

### What had to move

Five places used a higher layer:

| Before | Now |
|---|---|
| `verify`, `memory` and others took the table of scenarios from `scenarios`, and hidden lines from `lint` | `documents.rs`, which only knows how documents are written |
| `approval` read the settings of a trusted revision with `config` | `config` gives it a function for that, `config::trusted` |
| `status` and `auto` took from `cli` what the settings mean for `verify` and `scenarios` | `config/evaluators.rs` |

### Tests keep their level

A test that went through the library still does, with `specknit::testing`. Moving these tests into `src/` or behind the command line would
change what they show, for no gain.

## Project Structure

```text
src/lib.rs         # the modules in their layers
src/testing.rs     # what tests and benchmarks use besides
src/documents.rs   # Markdown, tables and the table of scenarios
tests/layers.rs    # the interface and the direction
```

**Structure Decision**: a layer is a heading in `src/lib.rs` and no directory, so that no file moves and the tags and links stay.

## Complexity Tracking

No violations.
