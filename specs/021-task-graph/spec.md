# Feature Specification: Task graph

**Feature Branch**: `021-task-graph`

**Created**: 2026-12-24

**Status**: Implemented

**Input**: User description: "Build a task dependency graph and plan parallel execution waves" (issue 54)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Know what to start next (Priority: P1)

An agent, or whoever controls several of them, wants to know which tasks can start together now, and why the others have
to wait. Today each one works that out from the text of `tasks.md`.

**Why this priority**: Two controllers with different answers edit the same file, or start a task too early.

**Independent Test**: Ask for the ready tasks of a small list, check tasks off, and ask again.

**Acceptance Scenarios**:

1. **Given** T001, then T002 and T003 with `[P]` that depend on it and edit separate files, then T004 that depends on
   both, **When** T001 and T002 are done, **Then** only T003 is ready, and T004 waits for it.
2. **Given** two `[P]` tasks that name the same file, **When** both could start, **Then** only the first is ready, and the
   output names the file and the other task.
3. **Given** a list where everything is done, **When** the ready tasks are asked for, **Then** there are none, and the
   exit code is `0`.

---

### User Story 2 - See the whole plan (Priority: P1)

A person looks at the order of the work before it starts, as waves or as a diagram.

**Why this priority**: A list that is accidentally sequential is cheap to correct before the work.

**Independent Test**: Ask for the waves and the graph of the same list.

**Acceptance Scenarios**:

1. **Given** the list above with nothing done, **When** the waves are asked for, **Then** they are T001, then T002 with
   T003, then T004.

---

### User Story 3 - Notice a broken plan (Priority: P1)

A list was edited and does not add up anymore.

**Why this priority**: A broken plan that looks like "nothing to do" stops the work without a reason.

**Independent Test**: Break the list in each way and ask for the ready tasks.

**Acceptance Scenarios**:

1. **Given** the list above, **When** T001 also depends on T004, **Then** the output names the cycle with the lines of its
   tasks, and the exit code is `1`.

### Edge Cases

- `tasks.md` does not exist, has no tasks, or still has the samples of the template.
- A list from before this feature, without prerequisites or without phases.
- A task is done although one that it needs is open.
- A `[P]` task names no file.
- One task names a directory and another one a file in it.
- Prerequisites are written in another form, such as a range.

## Requirements *(mandatory)*

### Functional Requirements

#### FR-001: Prerequisites in the text

`req:task-graph/fr-001#2`

A task MUST be able to name its prerequisites as `(depends on T001, T002)` in its text. They MUST be read by the parser of
`specknit context`, which shows them, and everything else about a task keeps its meaning. A task of another feature is named
as [project-plan](../058-project-plan/spec.md) says, and no other syntax is added. A
requirement that two tasks share MUST NOT make one depend on the other.

Needs: impl, test

#### FR-002: Order

`req:task-graph/fr-002#1`

A task MUST wait for its prerequisites and for all tasks of earlier phases. Phases of different user stories do not wait
for each other. Inside a phase, a task without `[P]` MUST wait for all tasks before it, and a task with `[P]` for those up
to the last one without. A prerequisite in words counts as a missing `[P]`. The output tells these reasons apart. A task that is done satisfies whoever waits for it.

Needs: impl, test

#### FR-003: Broken plans

`req:task-graph/fr-003#1`

These MUST be reported with the task IDs and lines, and with the exit code `1`: an ID that is used twice, a prerequisite
that does not exist or cannot be read, a task that depends on itself, a cycle with its path, a prerequisite that
contradicts the order of the phases or of the tasks without `[P]`, a list without tasks, and samples left from the
template. Such a plan MUST NOT come with ready tasks or waves, and the output MUST say that there are none for this reason.
A missing `tasks.md` is an error, exit code `2`.

Needs: impl, test

#### FR-004: Ready tasks

`req:task-graph/fr-004#1`

`specknit tasks ready` MUST give the tasks that can start together now, and list the others apart: **waiting** if only
another task that could start now is in the way, **blocked** if something that it needs is open, and **completed**. Each
waiting or blocked task has its reasons.

Needs: impl, test

#### FR-005: Groups

`req:task-graph/fr-005#1`

Only tasks with `[P]` that name files, and no file or directory in common, MUST be in one group. Of tasks that could start
and are in conflict, the first in the document goes first, and the reason names the shared path. A task that names no file,
or has a prerequisite in words, runs alone.

Needs: impl, test

#### FR-006: Waves

`req:task-graph/fr-006#1`

`specknit tasks waves` MUST give the groups in the order in which they run if every task succeeds, starting with the ready
one, with the conflicts that made a task wait for a later wave.

Needs: impl, test

#### FR-007: Graph

`req:task-graph/fr-007#1`

`specknit tasks graph` MUST give all tasks with their state, what each waits for and why, and which tasks without an order
have a file in common. Prerequisites are always shown, other reasons only if they do not follow from the rest. A broken
plan is shown too, with its problems.

Needs: impl, test

#### FR-008: Points to review

`req:task-graph/fr-008#1`

The output MUST point out a task that is done although one that it waits for is open, a reference to a requirement that is
unknown or has another revision, a prerequisite in words, and a checkbox without a task ID. These do not change the exit
code.

Needs: impl, test

#### FR-009: The same answer for everyone

`req:task-graph/fr-009#1`

The commands MUST compute their answer from the files each time and write nothing. The answer MUST be the same in every
directory of the project, with paths from its root, and `--json` has the same content as the text. They take `--feature`
like `specknit context`.

Needs: impl, test

#### FR-010: Template and skills

`req:task-graph/fr-010#1`

The template and the skill for tasks MUST explain the prerequisites and what `[P]` means for the order. The skills for the
tasks and the convergence MUST check the plan, and the one for the implementation MUST take its next tasks from
`specknit tasks ready`.

Needs: test

#### FR-011: Diagram

`req:task-graph/fr-011#1`

With `--mermaid`, `specknit tasks graph` MUST print a Mermaid flowchart instead, by phase, that tells apart the states,
prerequisites, the order of the document and shared paths. The text of a task MUST NOT break it. Problems and points to
review go to the error stream, and the exit code stays the same.

Needs: impl, test

### Key Entities

- **Dependency**: a task needs the result of another one. Either a prerequisite, or the order of phases or tasks.
- **Conflict**: two tasks have no order, but cannot run at the same time.
- **Wave**: tasks that run together.

## Success Criteria *(mandatory)*

### Outcomes Checked by Hand

- The task lists of this repository, written before this feature, are valid plans.

## Assumptions

- The files in the text of a task are a planning aid. They are no lock, and nobody checks that a task stays within them.
- Whoever uses the plan starts the work and marks tasks as done.
