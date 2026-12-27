# Implementation Plan: A plan that CI can run

**Branch**: `057-run-plan` | **Date**: 2026-12-27 | **Spec**: [spec.md](./spec.md)

## Summary

`src/test_plan/execution.rs` turns the packages that `specknit tests` selects into units. `src/test_plan/repository.rs` knows the scripts, the tasks of Turborepo and the
expected reports. The gate stays as it is, except for the words in its summaries.

## Technical Context

**Language/Version**: Rust, see the [platform](../../.specify/memory/stack.md#platform)

**Primary Dependencies**: none new

**Testing**: `cargo nextest run`, and `scripts/ci/example-jobs.mjs` with the real pnpm, Turborepo, Vitest and Google Chrome

**Constraints**: The fields of the plan before 0.7 stay, and so does the exit code `0` for a plan

## Constitution Check

| Principle | Result |
|-----------|--------|
| I. Stock flashtrace is the authority | Pass |
| II. Traced requirements | Pass |
| III. No silent failures | Pass. What cannot be mapped is a problem, and never a smaller plan |
| IV. The user's text is safe | Pass. Nothing is written |
| V. One binary, no scripts | Pass. The scripts in the example hand the plan to GitHub Actions, and select nothing |
| VI. Focused and simple | Pass. Asked for in issue 195. One new setting, which only packages with several suites need |
| VII. Scope of responsibility | Pass. specknit starts no tests |

## Decisions

### The setting is at the report

The gate knows reports, and CI knows tasks. `task` in `[[verify.reports]]` is the only link that is missing between them: package, projects and shards are there already.

### An error instead of a wider run when a task is not clear

Running all scripts of the package would be possible. But two suites can then write the same report, and scripts such as `test:watch` never end. One line in the settings is better.

### No units at all if there is a problem

A plan with the other units would look complete to a workflow that does not read the problems.

### The exit code stays `0`

`specknit tests` is also for people, who can use the rest of the plan. A program looks at `state`. If it does not, the gate misses the reports.

### The gate does not read the plan

It would have to distrust it. It selects by itself with the same code, so there is nothing to compare.

### A selected package without any tests does not need the full suite

It did before. A shared package without tests is common, the packages that use it are selected, and a full run would not test it either. The third requirement of
[test-plan](../010-test-plan/spec.md) has a new revision for it.

## Project Structure

```text
src/test_plan/execution.rs    # state, scope, units and problems
src/test_plan/repository.rs   # scripts, tasks and expected reports
src/workspace/turbo.rs        # the tasks in turbo.json
tests/run_plan.rs
examples/turborepo/           # named tasks, a build, and the workflow with jobs
scripts/ci/example-jobs.mjs   # the same jobs in clean checkouts, and the measures
```

**Structure Decision**: the units belong to `test_plan`, because they are another form of its commands.
