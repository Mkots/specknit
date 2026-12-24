# Implementation Plan: Implementation loop

**Branch**: `026-auto` | **Date**: 2026-12-24 | **Spec**: [spec.md](./spec.md)

## Summary

The skill starts workers and reviewers. The commands below `specknit auto` keep the record and decide what a model should not
decide: what may start, what was changed, when a task counts as done, and when to stop.

## Technical Context

**Language/Version**: Rust 1.100 or newer, edition 2024

**Primary Dependencies**: none new

**Storage**: JSON and copies of files in `.specify/auto/<feature>/`, ignored by Git

**Testing**: `cargo nextest run`

**Target Platform**: macOS for use, Linux in CI

**Project Type**: command-line tool with a library target

**Constraints**: offline, no model call, no new ID or tag syntax, no change of the Git repository

**Scale/Scope**: hundreds of tasks, a few of them at a time

## Constitution Check

| Principle | Result |
|-----------|--------|
| I. Stock flashtrace is the authority | Pass. The final check uses the same trace |
| II. Traced requirements | Pass |
| III. No silent failures | Pass. A stop has reasons and exits with 1. Statements that specknit cannot prove are shown as such |
| IV. The user's text is safe | Pass. In `tasks.md` only the box of an accepted or reopened task changes |
| V. One binary, no scripts | Pass. The skill calls `specknit` commands |
| VI. Small and personal | Pass. Asked for in issue 55 |

## Decisions

### Commands for the state, a skill for the work

A controller that counts attempts in its head loses the count with its context. So the counting, the comparison of files and
the check mark are commands. Starting agents, judging a failure and talking to the user stay in the skill.

### One working tree

A worktree for each worker would start at a commit and miss uncommitted changes of the user, and the loop makes no commits.
In a shared tree, a change is attributed by the files that the tasks name. What nobody names is out of scope for everyone who
was running, until the controller has decided about it.

### The state before an attempt is a commit and copies

`HEAD` and the content of all files that differ from it describe the tree. Only those files are copied, by their hash, into
the directory of the run. A comparison looks at files that differ from the commit now or did then, so commits of the user in
between do no harm. The feature needs Git for this.

### Retries compare with the first attempt

A second attempt goes on from what the first one left. The review has to see the change of the whole task, so an attempt
takes over the beginning of the first attempt since the last acceptance.

### The acceptance is written first

The record says "accepted" before the box is checked, and "marked" after it. An interruption in between is completed by the
resumption. A box that the record does not explain is never taken as an acceptance.

### The trace is compared with the start

Unfinished tasks leave gaps in the trace, so it is no check for a single task. At the end, the feature has to be clean.
Defects elsewhere are held against a list from the start, without line numbers, because lines move.

## Project Structure

### Source Code (repository root)

```text
src/auto/mod.rs         # start, and what the commands share
src/auto/preflight.rs   # what stands in the way of a start
src/auto/record.rs      # the files of a run, its lock and its controller
src/auto/snapshot.rs    # the state of the tree, and differences to it
src/auto/scope.rs       # what a task changed, and whether it may
src/auto/attempts.rs    # begin, pass, fail, widen, keep, reopen
src/auto/resume.rs      # reconciling the record with the files
src/auto/stale.rs       # accepted tasks that need another look
src/auto/closing.rs     # rounds of convergence and the final check
src/auto/status.rs      # the next step
src/auto/report.rs      # text
src/task_graph/         # groups next to running tasks
assets/skills/specknit-auto/SKILL.md
tests/auto.rs
tests/fixtures/auto/
```

**Structure Decision**: a module of its own on top of `task_graph`, `context`, `lint`, `trace` and `verify`.

## Complexity Tracking

No violations.
