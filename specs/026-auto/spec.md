# Feature Specification: Implementation loop

**Feature Branch**: `026-auto`

**Created**: 2026-12-24

**Status**: Implemented

**Input**: User description: "Add a resumable Claude Code implementation loop with independent review and bounded retries"
(issue 55)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Implement an agreed feature in one go (Priority: P1)

A developer has a specification, a plan and tasks. They start one workflow, which hands the tasks to workers, has each
change reviewed, checks the result, and follows up on what the convergence finds.

**Why this priority**: This is the purpose of the feature. Today a person starts each step.

**Independent Test**: Run the loop on a list with a common prerequisite, two independent tasks and one that waits for both.

**Acceptance Scenarios**:

1. **Given** two independent tasks after a common prerequisite, **When** the prerequisite is accepted, **Then** both can
   start together, and the task that depends on both is held back.
2. **Given** that all tasks are accepted, **When** the convergence adds one task, **Then** it runs through the same loop,
   and the same gap is not added twice.

---

### User Story 2 - Stop instead of going in circles (Priority: P1)

A change is rejected again and again. The developer gets a report with the evidence, not an endless loop and not a claim of
success.

**Why this priority**: A loop without an end costs money, and a loop that lowers the bar costs trust.

**Independent Test**: Reject the same task until its attempts are used up.

**Acceptance Scenarios**:

1. **Given** a task that is rejected as often as allowed, **When** the next step is asked for, **Then** the task is not
   offered again, unrelated tasks are, and in the end the loop stops with the evidence of each attempt.
2. **Given** an attempt that left the files as the one before, **When** it fails, **Then** no further attempt starts.

---

### User Story 3 - Go on after an interruption (Priority: P1)

The session ends in the middle of the work. A new one goes on where it stopped.

**Why this priority**: Long runs do get interrupted, and repeating accepted work can break it.

**Independent Test**: Accept one of two tasks, reject the other, and resume in a new process.

**Acceptance Scenarios**:

1. **Given** one accepted and one rejected task, **When** a fresh session resumes, **Then** only the rejected one is
   offered, with the reason for the rejection.
2. **Given** a resumed run, **When** the earlier session tries to go on, **Then** it is refused.

### Edge Cases

- The working tree has changes of the user before the start, also in a file that a task has to change.
- A worker changes a file that its task does not name, or that belongs to a task that runs at the same time.
- A worker changes a requirement, an approval or a permission setting.
- A requirement changes while a task is in progress, or after it was accepted.
- A box in `tasks.md` is checked, but the loop did not accept the task.
- The process ends between the acceptance and the check mark.
- The user edits a file while the loop runs.
- The project has no Git repository.
- Other features had defects before the start.

## Requirements *(mandatory)*

### Functional Requirements

#### FR-001: Check before the start

`req:auto/fr-001#1`

`specknit auto start` MUST change nothing and exit with `1` if the feature is not ready. It names each blocker with what has
to be done or decided: a missing document, an open question, an unfinished checklist, a finding of the lint, a broken plan,
a task that refers to an old or unknown requirement, and an approval that is missing or that a check mark in `tasks.md`
would break. An unfinished checklist can be accepted by the user with an option, and nothing else can be skipped.

Needs: impl, test, req:task-graph/fr-003#*

#### FR-002: A local record with one controller

`req:auto/fr-002#1`

The run MUST be recorded in files of the project that Git ignores, so that another process can go on. Each start and
each resumption gives a controller number that no earlier session of the feature had, also if its run was given up.
Every command that changes the run needs the current number, and a former controller MUST be refused.

Needs: impl, test

#### FR-003: The next step

`req:auto/fr-003#1`

`specknit auto status` MUST compute the next step from the record and the files, and write nothing: start tasks, wait
for running ones, look at an outdated acceptance, converge, run the final check, stop, or nothing because the work is
complete. It offers only tasks that are ready, not in conflict with a running one or with a file that was added to its
scope, and within a limit of tasks at a time, by default 3. If a stop is the next step, the exit code is `1`, and the
reasons are named.

Needs: impl, test, req:task-graph/fr-004#*, req:task-graph/fr-005#*

#### FR-004: What an attempt changed

`req:auto/fr-004#1`

The beginning of an attempt MUST record the state of the working tree, uncommitted changes included. From then on,
`specknit auto inspect` tells which files the task changed since its first attempt, and shows the difference without the
changes that were there before. This MUST NOT change the Git repository or its index.

Needs: impl, test

#### FR-005: Scope

`req:auto/fr-005#1`

A change outside of the files that the task names MUST be reported, unless it belongs to a task that ran at the same time,
and MUST prevent the acceptance. A file can be added to the scope with a reason, but not one that a running task has. The
task list and the permission settings are never in the scope, and specifications, project settings and `.specify/` only if
the task names them. A file that the user had changed before is pointed out. An edit that the user makes during the run can
be declared as theirs, and is then no part of the task.

Needs: impl, test

#### FR-006: Acceptance

`req:auto/fr-006#1`

A task MUST be marked as done only by `specknit auto pass`. It needs a check with its result, a failing test before the
change or the reason why there is none, and the outcome of a review together with whether the reviewer was independent. It
MUST be refused if a change is out of scope, or if a requirement of the task changed since the attempt began. Only the box
of this task changes in `tasks.md`.

Needs: impl, test

#### FR-007: Bounded retries

`req:auto/fr-007#1`

A failed attempt MUST be recorded with its reason and evidence, and leaves the task open and its dependents blocked. After a
limit of attempts, by default 3, or after an attempt that left the changed files as the attempt before did, the task is set
aside, and unrelated tasks go on. Only the user can raise a limit or allow a further try, when the run is resumed.

Needs: impl, test

#### FR-008: Resume

`req:auto/fr-008#1`

`specknit auto resume` MUST repeat the checks before the start, end the attempts that were running as interrupted without
counting them, and complete an acceptance that was cut off. It names the files that changed since an attempt failed and
those that no task explains, and changes no file of the project except the box of such an acceptance.

Needs: impl, test

#### FR-009: Outdated acceptance

`req:auto/fr-009#1`

An accepted task MUST be named for another look if one of its requirements has changed since, or if a file that it
changed was changed outside of another accepted or running task. A further acceptance keeps the files of the one before
under watch. A box that was checked without an acceptance during the run MUST stop the run until it is opened again or
the user confirms it. `specknit auto reopen` opens an accepted task again, with a reason.

Needs: impl, test

#### FR-010: Rounds of convergence

`req:auto/fr-010#1`

`specknit auto converge` MUST record a round when no task is open or running before it, with the tasks that were appended. A
task with the text of another one MUST be refused as a duplicate. A round without new tasks ends the search, and a question
for the user stops the run. The number of rounds is limited, by default to 3. If the last one still found a gap, the run
ends without the claim that the feature is complete.

Needs: impl, test

#### FR-011: The final check

`req:auto/fr-011#1`

A run MUST be complete only after `specknit auto finish`, which takes the result of the full test suite and itself checks the
lint, the trace, the approvals, and, where the project has them, the test reports and scenarios. The trace of the feature has
to be clean. Defects elsewhere that were there before the start are listed apart, and new ones prevent the end.

Needs: impl, test, req:core/fr-001#*

#### FR-012: Report

`req:auto/fr-012#1`

The status MUST list the accepted, running, blocked, remaining and set-aside tasks, the evidence, reviews and failures of
each attempt, whether a review was not independent, the rounds, and the reason for a stop. `--json` has the same content.

Needs: impl, test

#### FR-013: The skill

`req:auto/fr-013#1`

`specknit init` MUST install the skill `/specknit-auto` with `--feature` and `--resume`. One controller owns the task list
and the record. It gives each worker the task, a fresh context, the scope and the checks, and each reviewer a fresh context
with the task, the requirements, the difference and the results, but not the explanation of the worker. If a subagent is
not available, it works serially and says that the review was not independent. It MUST NOT weaken requirements, approvals,
assertions or scopes to pass, and MUST NOT commit, publish, merge, deploy or change permissions.

Needs: impl, test

#### FR-014: Walkthrough

`req:auto/fr-014#1`

The repository MUST have a small project for trying the loop, with a rejected change, an interruption, a resumption, a
gap that the convergence finds, and a task that is rejected until the run stops. A test goes through the same steps
without a model.

Needs: test

#### FR-015: One run for a feature

`req:auto/fr-015#1`

A second start MUST NOT discard an unfinished run of the feature unless that is asked for. A complete run gives way to a new
one, and the record of the last run is kept.

Needs: impl, test

#### FR-016: Commands

`req:auto/fr-016#1`

Every command MUST take `--feature` like `specknit context`, and `--json`. The exit code is `1` if the run cannot start, a task
is not accepted, a round is not recorded, the final check fails, a change is out of scope, or the run stops, and `2` if the
command does not fit the state of the run.

Needs: impl, test

### Key Entities

- **Run**: the work on one feature, from the start to a complete or stopped end.
- **Attempt**: one try at a task, with its beginning, its changes and its outcome.
- **Controller**: the only session that may change the run.
- **Scope**: the files that a task may change.

## Success Criteria *(mandatory)*

### Outcomes Checked by Hand

- An agent that follows the skill in the example project ends with a complete run, after a real review by a subagent.

## Assumptions

- The statements about checks and reviews come from the controller. specknit records them and cannot prove them. What it can
  compute, it checks itself.
- All workers use the same working tree, because uncommitted changes of the user would be missing in another one. Files
  that Git ignores are not watched.
- The limits are per task and per run. Time and cost are not measured.
