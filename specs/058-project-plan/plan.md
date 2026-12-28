# Implementation Plan: One plan for all features

**Branch**: `058-project-plan` | **Date**: 2026-12-28 | **Spec**: [spec.md](./spec.md)

## Summary

`src/task_graph/joint.rs` puts the tasks of several features into one list, and the existing order, schedule and reports work on it. The
plan of one feature is the same list, with only its own tasks scheduled.

## Technical Context

**Language/Version**: Rust, see the [platform](../../.specify/memory/stack.md#platform)

**Primary Dependencies**: none new

**Testing**: `cargo nextest run`

**Constraints**: Lists without names of other features give the same output as before

## Constitution Check

| Principle | Result |
|-----------|--------|
| I. Stock flashtrace is the authority | Pass. Names of tasks are no IDs of flashtrace, and it ignores them |
| II. Traced requirements | Pass |
| III. No silent failures | Pass. A feature that is left out is named, and a broken one gives the exit code `1` |
| IV. The user's text is safe | Pass. Nothing is written |
| V. One binary, no scripts | Pass |
| VI. Focused and simple | Pass. Asked for in issue 203. Whoever works on one feature sees no difference |
| VII. Scope of responsibility | Pass. specknit starts no tasks |

## Decisions

How a task is named, and that there is no second graph, is [ADR-0013](../../.specify/memory/adr/0013-name-a-task-by-the-id-group-of-its-feature.md).

### A broken feature does not stop the others

With `--all`, one unfinished list would otherwise stop every developer. The exit code is `1`, so that a script notices it. A feature without
`tasks.md` is no problem, because it is not planned yet.

### `[P]` counts only inside its feature

The author of a list knows the neighbours of a task there, and not the tasks of other features. If a missing `[P]` stopped the others, most projects
could work on one feature at a time. The files decide instead.

### A task without files stops all others

Nobody can tell what it changes. The claims of issue 202 follow the same rule. The guide says to name the files.

### The waves of one feature end where another feature is needed

The plan of that other feature may never be carried out, so a number of a wave would be a guess.

### No `graph --all`

Nobody has asked for it, and a diagram of all tasks is hard to read.

### It stays fast

With 200 features of 50 tasks, half of them open, `ready --all` takes 0.4 seconds and `waves --all` 0.5 seconds on 4 cores. Other features are not read for a plan that does not name them.

## Project Structure

```text
src/task_graph/joint.rs       # the common list, its problems, and which tasks are scheduled
src/task_graph/order.rs       # the place in a document counts only inside a feature
src/task_graph/schedule.rs    # conflicts across features
src/task_graph/report.rs      # both kinds of answers
src/context/tasks.rs          # names with an ID group
tests/project_plan.rs
```

**Structure Decision**: a part of `task_graph`, because it is the same plan with more tasks.
