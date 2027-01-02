# Implementation Plan: Old tests on new code

**Branch**: `065-replay` | **Date**: 2027-01-02 | **Spec**: [spec.md](./spec.md)

## Summary

`specknit replay plan` takes the pairs of [joint-change](../061-joint-change/spec.md) and adds what the old test needs from the base. `specknit replay evaluate` reads the reports of the three
combinations. [ADR-0020](../../.specify/memory/adr/0020-let-old-tests-judge-new-code-from-the-reports-of-ci.md) has the decision.

## Technical Context

**Language/Version**: Rust, see the [platform](../../.specify/memory/stack.md#platform)

**Primary Dependencies**: none new

**Testing**: `tests/replay.rs` with reports that are written for real checkouts, and `scripts/ci/example-jobs.mjs` with real runs of Vitest

**Constraints**: `specknit gate` does no more work than before

## Constitution Check

| Principle | Result |
|-----------|--------|
| I. Stock flashtrace is the authority | Pass. No tag is new |
| II. Traced requirements | Pass |
| III. No silent failures | Pass. What cannot be answered is inconclusive with the reason, and reports that do not fit end with `2` |
| IV. The user's text is safe | Pass. Nothing is written |
| V. One binary, no scripts | Pass. The script of the example only calls Git, pnpm and specknit |
| VI. Focused and simple | Pass. Asked for in issue 222. No setting, and no format of reports that is new |
| VII. Scope of responsibility | Pass. CI runs the tests |

## Decisions

### A command of its own

`specknit tests` plans for the gate, and nobody should mistake these runs for its evidence. The reports are in another directory as well.

### Everything has to be in a commit

The runs are in checkouts. A plan for uncommitted files would be about other code.

### The files of the old test come from its inputs

What a review of a scenario knows about a test is what it needs. What changed for the new test is added, because the base has no pictures.

### One checkout for all old tests

A checkout for each pair would be exact and slow. If a file that one test needs is a part of the code of another pair, the other one is left out.

### A filter of files is fine, and one of names is not

Vitest lists the tests that a filter of names left out as skipped, so they are inconclusive. It needs no run of everything, unlike the gate.

## Project Structure

```text
src/replay/mod.rs      # the two commands
src/replay/plan.rs     # pairs, files to bring back, and what is left out
src/replay/runs.rs     # the reports, and whether they fit the plan
src/replay/answer.rs   # what the results mean
examples/turborepo/scripts/replay.mjs
scripts/ci/replay.sh   # the npm packages of this repository
tests/replay.rs
```
