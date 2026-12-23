# Feature Specification: Context for agents

**Feature Branch**: `009-context`

**Created**: 2026-12-23

**Status**: Implemented

**Input**: User description: "Give each agent an explicit feature and task context" (issue 33, part of issue 29)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Work on two features side by side (Priority: P1)

Two agents work in the same repository, each on its own feature. Neither may redirect the other by changing the active
feature.

**Why this priority**: The active feature is one file, so with two sessions the last writer wins.

**Independent Test**: Make a third feature active, and ask for the state of the two others.

**Acceptance Scenarios**:

1. **Given** another active feature, **When** an agent names its own, **Then** the command uses that one and the active
   feature stays.

---

### User Story 2 - Resume a task (Priority: P1)

A fresh session takes over a task. It wants the text of the task, the requirement as it is now, what exists already, and
where to read on, without reading every document.

**Why this priority**: Rebuilding the context is a cost of every session.

**Independent Test**: Ask for the context of one task in the example from two directories.

**Acceptance Scenarios**:

1. **Given** a task that names a requirement, **When** an agent asks for its context, **Then** it gets this requirement
   with its revision, the linked code and tests, and no other work.
2. **Given** a requirement whose revision was raised after the tasks were written, **When** an agent asks, **Then** a
   warning says that the task is outdated.
3. **Given** two selected tasks that name the same file, **When** an agent asks, **Then** a warning says so.

### Edge Cases

- A task names neither a file nor a requirement. The context says that this is unknown.
- `tasks.md` does not exist yet. The context has all requirements of the feature.
- The task ID does not exist, or exists twice. This is an error.

## Requirements *(mandatory)*

### Functional Requirements

#### FR-001: A named feature

`req:context/fr-001#1`

`feature status`, `plan setup`, `tasks setup` and `context` MUST accept `--feature` with an ID group, a directory name or
a path. Without it they use the active feature. Naming a feature MUST NOT make it active. An unknown name is an error
that lists the known ones.

Needs: impl, test

#### FR-002: Context of tasks

`req:context/fr-002#1`

`specknit context` MUST give the tasks named with `--task`, or else all open ones, and the requirements that they name
with ID, revision, text, linked code and tests, and needs that nothing covers. It writes nothing. The result depends on
the files only: every directory of the project gives the same, with paths that start at the root of the project.

Needs: impl, test

#### FR-003: Metadata of tasks

`req:context/fr-003#1`

For each task the context MUST give its line, whether it is done, its phase, its story, the marker `[P]`, and the paths
and requirements in its text. If a task has no phase, path or requirement, the context MUST call it unknown.

Needs: impl, test

#### FR-004: Sections to read

`req:context/fr-004#1`

The context MUST name the sections of `plan.md` and the files in `contracts/` that mention one of the requirements or
paths, with their first and last line.

Needs: impl, test

#### FR-005: Warnings

`req:context/fr-005#1`

The context MUST warn when selected tasks name the same file, when tasks of an earlier phase are open, and when a task
names a requirement that does not exist or has another revision. Phases of different user stories do not wait for each
other. Warnings do not change the exit code.

Needs: impl, test

#### FR-006: Questions and checks

`req:context/fr-006#1`

The context MUST list the open clarification markers in the spec, the plan and the tasks, and the commands that check
the work.

Needs: impl, test

#### FR-007: Skills

`req:context/fr-007#1`

Every skill that works on a feature MUST pass on the feature that the user names. The skills for implementation and
convergence MUST use `specknit context`.

Needs: test

#### FR-008: Links to other requirements

`req:context/fr-008#1`

For each requirement the context MUST show what it relies on and what relies on it, with the references and whether they
match. The code and tests of these requirements are not shown.

Needs: impl, test

### Key Entities

- **Context**: tasks, requirements, places to read, questions and warnings. It refers to the design and does not copy it.

## Success Criteria *(mandatory)*

### Outcomes Checked by Hand

- An agent without the skills can use the JSON output alone.

## Assumptions

- `tasks.md` has the format of the template. Its phases are second-level headings that start with "Phase".
- `SPECIFY_FEATURE_DIRECTORY` stays another way to choose a feature for one session.
