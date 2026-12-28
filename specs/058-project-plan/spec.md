# Feature Specification: One plan for all features

**Feature Branch**: `058-project-plan`

**Created**: 2026-12-28

**Status**: Implemented

**Input**: User description: "Plan the tasks of all features together" (issue 203, step A of issue 202)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - See what can start in the whole project (Priority: P1)

Several developers work on several features at once, each with their agents. They want to know which tasks can start now without
getting in each other's way.

**Why this priority**: Until now each feature has a plan of its own. Two of them offer tasks that edit the same file, without a warning.

**Independent Test**: Let two features name the same file, and ask for the ready tasks of all features.

**Acceptance Scenarios**:

1. **Given** two features whose first tasks name the same file, **When** the ready tasks of all features are asked for, **Then** only one
   of them is ready, and the other one names the file and the task.
2. **Given** one feature with a broken plan, **When** the ready tasks of all features are asked for, **Then** its problems are shown, the
   tasks of the others are offered, and the exit code is `1`.

---

### User Story 2 - Wait for another feature (Priority: P1)

A shop needs the login. The author of its tasks writes down which task of the login has to be done first.

**Why this priority**: Without it, the order is known only to people, and an agent starts too early.

**Independent Test**: Let a task depend on one of another feature, and check that one off.

**Acceptance Scenarios**:

1. **Given** a task with `(depends on login/T001)`, **When** T001 of the login is open, **Then** the task is blocked and names it, and
   **When** it is done, **Then** the task is ready.
2. **Given** two features that wait for each other, **When** any of their plans is asked for, **Then** the cycle is named with its path.

### Edge Cases

- A feature has no `tasks.md`, an empty one, or the samples of the template.
- The directory of a feature gives no ID group, or two directories give the same one.
- A cycle goes through the order of a document, and not only through prerequisites.
- A task waits for one in a feature whose plan is broken.
- A project has hundreds of features, most of them completed.

## Requirements *(mandatory)*

### Functional Requirements

#### FR-001: Tasks of other features

`req:project-plan/fr-001#1`

In `(depends on login/T001, T002)`, a task MUST be able to name a task of another feature by the ID group of that feature. A
name without a group means the own feature, so existing lists keep their meaning. Upper and lower case do not matter, and the
group of the own feature changes nothing. `specknit context` shows these names.

Needs: impl, test, req:task-graph/fr-001#*

#### FR-002: Order across features

`req:project-plan/fr-002#1`

A task MUST wait for the tasks of other features that it names until they are done, and for no other task there. Phases, user
stories and a missing `[P]` say nothing about other features. The commands for one feature MUST follow this too, and read
other features only if a prerequisite leads there. In the waves of one feature, a task that needs an open one of another
feature is listed apart, together with those behind it. `specknit tasks graph` shows the task that it needs.

Needs: impl, test, req:task-graph/fr-002#*

#### FR-003: Broken plans

`req:project-plan/fr-003#1`

A prerequisite in another feature MUST be reported with the exit code `1` if there is no such feature, if it has no
`tasks.md`, or if that has no such task. The message says which of these it is. A cycle through several features MUST be
reported with its path, also if the order of a document is a part of it, and breaks the plan of each feature that it goes
through. So does a name that two features with the same ID group give to different tasks.

Needs: impl, test, req:task-graph/fr-003#*

#### FR-004: Ready tasks of all features

`req:project-plan/fr-004#1`

`specknit tasks ready --all` MUST give the tasks of all features that can start together now, and why the others cannot. Each
task is named with its ID group. A feature with a broken plan MUST NOT come with ready tasks. The other features are planned
anyway, and the exit code is `1`. The answer MUST list each feature with whether it has a `tasks.md` and whether its plan is
valid, and the text names those that are left out. An open task that waits for one in a broken plan is pointed out, like the
other points to review, except for old references and prerequisites in words of completed tasks. If no feature has a
`tasks.md`, the exit code is `2`.

Needs: impl, test, req:task-graph/fr-004#*

#### FR-005: Conflicts across features

`req:project-plan/fr-005#1`

Two tasks of different features MUST NOT be offered together or be in one wave if they name the same file, or if one of them
names a directory and the other one a file in it. A task that names no file, or has a prerequisite in words, runs alone. A
missing `[P]` does not keep tasks of other features from running. The feature whose directory comes first goes first, and the
reason names the shared path or the other task.

Needs: impl, test, req:task-graph/fr-005#*

#### FR-006: Waves of all features

`req:project-plan/fr-006#1`

`specknit tasks waves --all` MUST give the waves of all features together, under the rules for the ready tasks. A task that
needs one of a feature with a broken plan is in no wave, and is listed with this reason.

Needs: impl, test, req:task-graph/fr-006#*

#### FR-007: The same answer for everyone

`req:project-plan/fr-007#1`

The answers about all features MUST depend only on the files of the project. The commands write nothing, and need no Git, no
network and no active feature. `--json` has the same content as the text. `--all` and `--feature` exclude each other. A list
that names no other feature MUST give the same output as without this feature, whatever the other lists contain.

Needs: impl, test, req:task-graph/fr-009#*

#### FR-008: The implementation loop

`req:project-plan/fr-008#1`

`specknit auto` MUST work only on the tasks of its feature. If the only open tasks left wait for other features, it MUST stop
and name what they wait for. It goes on when that is done.

Needs: impl, test, req:auto/fr-003#*

#### FR-009: Template and skill

`req:project-plan/fr-009#1`

The template for tasks and the skill that writes them MUST explain how to name a task of another feature. The skill MUST look
at the waves of all features if others have open tasks, and MUST NOT change the lists of other features.

Needs: test

#### FR-010: Many features

`req:project-plan/fr-010#1`

Four times as many features MUST need about four times the memory and allocations.

Needs: impl, test, req:scale/fr-009#*

### Key Entities

- **Qualified name**: the ID group of a feature and the ID of a task in it, such as `login/T001`. It names a task in the whole project.
- **Common plan**: the tasks of all features in one order.

## Success Criteria *(mandatory)*

### Outcomes Checked by Hand

- The task lists of this repository make one valid plan. `mise run dogfood` checks this.

## Assumptions

- Nobody records here who works on a task. That comes with the claims of issue 204.
- The files that a task names are a planning aid, as in [task-graph](../021-task-graph/spec.md).
