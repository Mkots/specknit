# Implementation Plan: Large repositories

**Branch**: `046-scale` | **Date**: 2026-12-26 | **Spec**: [spec.md](./spec.md)

## Summary

`benches/gate.rs` measures a generated workspace or a real project. What it shares with the test of the budget is in `tests/common/`.

## Technical Context

**Language/Version**: Rust, see the [platform](../../.specify/memory/stack.md#platform)

**Primary Dependencies**: none new

**Testing**: `cargo nextest run`, which also holds the size Small against the budget

**Target Platform**: Linux for all columns. Elsewhere, the bytes read, the memory of the process and the cold start are missing

**Constraints**: nothing in `src/` changes, and CI measures no time

## Constitution Check

| Principle | Result |
|-----------|--------|
| I. Stock flashtrace is the authority | Pass. Nothing is generated for users |
| II. Traced requirements | Pass |
| III. No silent failures | Pass. A run that was stopped says so, and the benchmark ends with 1 |
| IV. The user's text is safe | Pass. Real projects are only read |
| V. One binary, no scripts | Pass. The benchmark is not part of the product |
| VI. Small and personal | Pass. Asked for in issue 107 |
| VII. Scope of responsibility | Pass |

## Decisions

### Count from outside

The gate runs once in the process of the benchmark, with an allocator that counts, and Linux says how many bytes were read. Both grow when
something is parsed again, without a counter in the code. Time and memory come from the real command.

A search through a list that allocates nothing is invisible to this. The profile with Callgrind shows it, and a counter would belong to the
change that replaces the search.

### Reviews from small copies

`specknit scenarios approve` traces the whole project for each scenario. A review only depends on the files of its module, so each one is
made in a copy with nothing else. If that were wrong, the reviews would be stale and the gate would fail.

### Small, not all sizes, in CI

It takes about a second. The larger sizes multiply the same work.

## Project Structure

```text
benches/gate.rs           # the command
benches/README.md         # results, profile and budget of time
tests/common/scale.rs     # the workspaces
tests/common/measure.rs   # counts, time and memory
tests/scale.rs            # the budget of the counts
```

**Structure Decision**: next to the other helpers of the tests, because benches and tests use them.

## Complexity Tracking

No violations.
