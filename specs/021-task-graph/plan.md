# Implementation Plan: Task graph

**Branch**: `021-task-graph` | **Date**: 2026-12-24 | **Spec**: [spec.md](./spec.md)

## Summary

The parser of `context` also reads prerequisites. A new module turns the tasks into a graph, checks it, and picks groups
from it. Three commands below `specknit tasks` show the result.

## Technical Context

**Language/Version**: Rust 1.100 or newer, edition 2024

**Primary Dependencies**: none new

**Testing**: `cargo nextest run`

**Target Platform**: macOS for use, Linux in CI

**Project Type**: command-line tool with a library target

**Constraints**: offline and read-only, no new ID or tag syntax

**Scale/Scope**: hundreds of tasks in one list

## Constitution Check

| Principle | Result |
|-----------|--------|
| I. Stock flashtrace is the authority | Pass. Prerequisites are plain text to flashtrace |
| II. Traced requirements | Pass |
| III. No silent failures | Pass. What cannot be read or scheduled is named, and a broken plan exits with 1 |
| IV. The user's text is safe | Pass. Nothing is written |
| V. One binary, no scripts | Pass |
| VI. Small and personal | Pass. Asked for in issue 54. Starting the work is left to issue 55 |

## Decisions

### Order comes from the document, except between stories

`context` already lets stories run side by side, and the template promises it. So a task without `[P]` is a barrier in its
own phase only. It still never shares a group, so two stories run together only where both have `[P]` tasks ready.

### Full order for the schedule, reduced order for people

A task waits for everything that the rules name, not only for its direct neighbour. Otherwise a box that was checked too
early would release tasks behind it. The output leaves out what follows from the rest.

### A cycle needs a prerequisite that points forward

Phases and barriers only point backwards in the document. A cycle of prerequisites alone is reported as a cycle. A
prerequisite that points forward and closes one with the help of the order is reported as a contradiction, also with the
path.

### Paths overlap by their parts

`src/auth/` and `src/auth/login.rs` overlap, whether or not they exist. Upper and lower case count as the same, because
they are on macOS. A path with a wildcard counts as the directory before it. This can only separate too much.

### Waiting is not blocked

Blocked tasks need a result. Waiting ones only need a free place. A controller that cannot start a waiting task can pick it
up right after the group.

### Exit codes

`0` for a valid plan, whatever is left to do, `1` for a broken one, `2` without a task list.

## Project Structure

### Source Code (repository root)

```text
src/context/tasks.rs        # prerequisites, the order of phases
src/task_graph/mod.rs       # loading, and the reports of the commands
src/task_graph/order.rs     # who waits for whom
src/task_graph/problems.rs  # broken plans and points to review
src/task_graph/schedule.rs  # states, groups and waves
src/task_graph/report.rs    # text and JSON
src/task_graph/mermaid.rs   # the diagram
tests/task_graph.rs
```

**Structure Decision**: a module of its own next to `context`, which keeps the parser.

## Complexity Tracking

No violations.
