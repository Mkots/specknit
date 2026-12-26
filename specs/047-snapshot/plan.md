# Implementation Plan: One view of the project

**Branch**: `047-snapshot` | **Date**: 2026-12-26 | **Spec**: [spec.md](./spec.md)

## Summary

`verify::Shared`, which only the gate used for all of its checks, becomes `snapshot::Snapshot`. Every command makes one and gives it to the
evaluators, which no longer load anything themselves. Under it, `sources::Sources` has each parsed file.

## Technical Context

**Language/Version**: Rust, see the [platform](../../.specify/memory/stack.md#platform)

**Primary Dependencies**: none new

**Testing**: `cargo nextest run`. A counter in `src/sources/observe.rs` says what a thread parsed

**Constraints**: The output and the exit codes of all commands stay the same

## Constitution Check

| Principle | Result |
|-----------|--------|
| I. Stock flashtrace is the authority | Pass. Only `src/trace/` runs flashtrace, as before |
| II. Traced requirements | Pass |
| III. No silent failures | Pass. A part that cannot be loaded is an error of who asks for it |
| IV. The user's text is safe | Pass. The snapshot only reads |
| V. One binary, no scripts | Pass |
| VI. Focused and simple | Pass. Asked for in issue 109. One view replaces several. There is no cache on disk |
| VII. Scope of responsibility | Pass |

## Decisions

The model itself is a decision about the whole project, see [ADR-0009](../../.specify/memory/adr/0009-ask-one-snapshot-for-everything-about-a-project.md).

### Everything on first use

Each part is a cell that is filled by the first call. The order of the calls in a command stays as it was, so an error is reported at the same
place. The analysis of flashtrace is large, so it is dropped as soon as everything that is made of it is there.

The same holds inside a file: whoever looks for tests needs no fingerprints of its declarations, so these are made on demand.

### A file by its path, then by its name and text

The same path gives the same parsed file. Another path with the same name and text shares it, which is what makes the base of a comparison cheap.
The name matters because it decides about the language. What an import leads to depends on the directory, so it is no part of the parsed file.

### Tokens are positions

Keeping all test files made the text of each token expensive. A token is therefore kept as two numbers into the text, and the memory of the size
Medium grows from 24 to 32 MB instead of more.

### The base lives as long as its snapshot

Its files are in a temporary directory. Parts are loaded late, so the snapshot holds the directory.

### Who writes, looks again

`specknit auto` and `specknit scenarios approve` make a new snapshot after they wrote files. A snapshot never notices a change.

## Project Structure

```text
src/snapshot.rs     # the model
src/sources/        # parsed files: Rust, JavaScript and the configurations of its runners
src/sources/observe.rs  # what was parsed, for the test
tests/snapshot.rs   # counts, and commands that need no report
tests/gate.rs       # commands agree
```

**Structure Decision**: parsers that were in `runners/` and `inputs/` moved below both of them, because both need the same trees.

## Complexity Tracking

No violations.
