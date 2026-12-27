# Feature Specification: A plan that CI can run

**Feature Branch**: `057-run-plan`

**Created**: 2026-12-27

**Status**: Implemented

**Input**: User description: "Extend incremental verification with a runnable plan for named Turbo tasks and required reports" (issue 195)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Parallel jobs for a pull request (Priority: P1)

A team has a pnpm workspace with Turborepo and tasks such as `test:unit` and `test:e2e`. CI should start one job for each suite that a pull
request can affect, without a copy of specknit's selection in the workflow.

**Why this priority**: The slowest suites need many minutes, and each change waits for all of them.

**Independent Test**: Plan a change of one package in the example, run each unit in a checkout of its own, and run the gate on the reports.

**Acceptance Scenarios**:

1. **Given** a changed requirement with tests in one package, **When** CI plans the change, **Then** it gets a unit for each suite of this package
   and none for the others.
2. **Given** a task that depends on a build, **When** its unit runs in a clean checkout, **Then** Turborepo makes the build before.

---

### User Story 2 - No green verdict from a small plan (Priority: P1)

A maintainer requires the job with the gate, and wants to be sure that nobody gets it green with fewer jobs.

**Independent Test**: Leave out a unit, or give the gate the report of another run or commit.

**Acceptance Scenarios**:

1. **Given** a plan from which a unit was taken away, **When** the gate runs, **Then** it misses the report.
2. **Given** a change without bounds, **When** CI plans it, **Then** every configured suite has a unit.

### Edge Cases

- No package has a task with the name `test`.
- A package has several suites, and nobody said which task writes which report.
- The names of packages or scripts could be options or filters.
- The change needs no tests, or the plan cannot be made. Both have no units.
- The tests of a report are divided into shards.

## Requirements *(mandatory)*

### Functional Requirements

#### FR-001: A plan for programs

`req:run-plan/fr-001#1`

The JSON of `specknit tests` MUST have a field `execution` with a `version` of its own. It names the merge base and the commit that is
checked out, whether there are uncommitted changes, the scope (`affected`, `full`, `no_impact` or `only_removed`), the requirements that the gate would evaluate with
their reasons, the reasons for a full run, how many of all suites are selected, and the units. A unit has a unique `id`, its package, its task, its command, its shard,
and the reports that the settings expect of it, with source and projects. The other fields of the plan stay. Planning writes nothing and gives no verdict.

Needs: impl, test, req:test-plan/fr-006#*

#### FR-002: The task behind a report

`req:run-plan/fr-002#1`

An entry in `[[verify.reports]]` MUST be able to name the script or task that writes the report, in the package with its `root` or in the root of the project. Without a
name, it is the only script for tests of the package. Reports with the same task belong to one unit. If a task is not clear or does not exist, there are no units at all, and
a problem says what to add to the settings. A name that could be an option is refused with exit code `2`. `specknit policy diff` lists another task as a
change.

Needs: impl, test, req:reporters/fr-011#*

#### FR-003: The command of a unit

`req:run-plan/fr-003#1`

The command MUST be a list of arguments and never a text for a shell. It uses Turborepo if its configuration, in the root or in the package, has the task, so that what
the task depends on runs before, and otherwise the script of the package. It never takes the result of the tests from a cache. With `shards`, there is a unit for each shard. A name that means more than itself in a
filter is a problem.

Needs: impl, test, impl:run-plan/fr-003-turbo, req:test-plan/fr-004#*

#### FR-004: Every report that the gate needs

`req:run-plan/fr-004#1`

The units MUST write every report that `specknit gate --base` with the same revision needs, and cover the selected packages with whole suites. The
gate finds out by itself what it evaluates and does not know the plan, so a missing unit or shard, a report of another run and a checkout with other files are no pass.

Needs: impl, test, req:affected/fr-007#*, req:affected/fr-008#*

#### FR-005: Full runs and empty plans

`req:run-plan/fr-005#1`

If the plan recommends the full suite, the units MUST cover all configured reports and all packages with a script for tests, whatever the tasks are called. A `state` tells a
plan with units (`ready`) from a change that needs no tests (`nothing`) and from one whose tests nobody can plan (`unresolved`), which has the problems and no units. If the base
cannot be compared, there is no plan and the exit code is `2`.

Needs: impl, test, req:test-plan/fr-003#*

#### FR-006: A part is called a part

`req:run-plan/fr-006#1`

The run summary, the HTML file and the step outputs of the gate MUST tell an evaluation of the affected part from one of the project. The first two do not call a passed part "clean"
alone, the run summary says how many requirements nobody looked at, and why everything was evaluated if a part was asked for. The step outputs have the field `scope`.

Needs: impl, test, req:affected/fr-006#*

### Key Entities

- **Unit**: one command that writes whole reports, or one shard of them.
- **Problem**: why there are no units although tests have to run, and what to do.

## Success Criteria *(mandatory)*

### Outcomes Checked by Hand

- CI does what the workflow of `examples/turborepo` does, each unit in a clean checkout, for a change of one requirement, of a shared package, without bounds and of a document. The affected
  requirements have the same result as in a full run. See `scripts/ci/example-jobs.mjs`.

## Assumptions

- `--shard=1/3` is an option of the runner behind the task. Vitest and Playwright have it.
- A plan is advice. Whoever changes it gets a red gate, and no other protection is needed.
- Projects without a pnpm workspace have no units. They are one suite for specknit.
