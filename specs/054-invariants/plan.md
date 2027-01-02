# Implementation Plan: Invariants that hold for every command

**Branch**: `054-invariants` | **Date**: 2026-12-26 | **Spec**: [spec.md](./spec.md)

## Summary

The invariants are requirements without code of their own. Each has a module of tests that attack a project which passes. Property
tests compare the evaluation of a part with that of everything.

## Technical Context

**Language/Version**: Rust, see the [platform](../../.specify/memory/stack.md#platform)

**Primary Dependencies**: [proptest](../../.specify/memory/stack.md#development-and-delivery), for the tests only

**Testing**: `cargo nextest run`

**Target Platform**: Linux in CI

**Constraints**: offline, and only the command line is used, so that the tests survive changes of the library

## Constitution Check

| Principle | Result |
|-----------|--------|
| I. Stock flashtrace is the authority | Pass. The invariants use ordinary references |
| II. Traced requirements | Pass. A known violation is in the assumptions, and no tag claims that it is repaired |
| III. No silent failures | Pass. This feature tests the principle |
| IV. The user's text is safe | Pass |
| V. One binary, no scripts | Pass. The scripts are for the CI of specknit only |
| VI. Focused and simple | Pass. Asked for in issue 124, and it concerns the core |
| VII. Scope of responsibility | Pass. Forged results of CI are out of scope |

## Decisions

### The invariant relies on the feature

`specknit impact` follows references to what relies on a change. So the invariants need the requirements that keep them, at any
revision. The other direction would name every feature when an invariant changes, and no invariant when a feature does.

### The model is written again

The property tests compute the expected selection with a few lines of their own from the generated links. A comparison with the graph of
specknit would repeat its mistakes.

### Other cases in each run

A fixed seed would check the same few cases for ever. The number of cases is fixed, so the time is too, and a failure prints the
seed. No file with old seeds is kept: a case that was a defect becomes a test with a name.

### The second runner works at night

The job `independent run` runs all tests on another machine and without instrumentation. It evaluates the project as well, and the job `ci`
compares. Until issue 258, the job `execution evidence` was the second runner, on `main` and for releases. Now the evidence comes from the
only run of the tests, and repeating all of them after each merge costs more than it finds.

### Recorded fields

A list of fields for each version is easier to review than a schema, and new fields do not break it.

## Project Structure

```text
tests/invariants/             # one module for each invariant
tests/common/workspace.rs     # generated workspaces, shared with tests/affected.rs
tests/fixtures/invariants/    # the fields of each format by version
scripts/ci/evaluation.sh      # what the gate says on a runner
scripts/ci/same-evaluation.sh # the comparison
src/git.rs                    # files of the base are named without the temporary directory
```

## Complexity Tracking

No violations.
