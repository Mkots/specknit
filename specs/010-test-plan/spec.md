# Feature Specification: Focused test runs

**Feature Branch**: `010-test-plan`

**Created**: 2026-12-23

**Status**: Implemented

**Input**: User description: "Plan a focused test run and explain its limits" (issue 34, part of issue 29)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Test what a change can break (Priority: P1)

A developer edits a shared package of a pnpm workspace. They want the commands for the tests that matter now, and the
reason for each package, without running the whole repository.

**Why this priority**: It is the fast loop during the work.

**Independent Test**: Change the shared package of the example and run `specknit tests`.

**Acceptance Scenarios**:

1. **Given** a change in a shared package, **When** the developer asks for a plan, **Then** it has this package, the
   packages with a test for the requirements in the changed file, and apart from them the packages that use it.
2. **Given** a changed file outside of all packages, **When** they ask, **Then** the plan recommends the full suite.

---

### User Story 2 - Know what is still open (Priority: P1)

After a partial run the developer wants to see which tests have a current result and which do not.

**Why this priority**: A partial run that looks complete is worse than none.

**Independent Test**: Write the report of one package only and run `specknit tests`.

**Acceptance Scenarios**:

1. **Given** current results of Vitest and none of Playwright, **When** the developer asks, **Then** the browser test is
   shown without a result.
2. **Given** a report that Turborepo restored from its cache, **When** they ask, **Then** its tests are outdated.

### Edge Cases

- The project is no pnpm workspace. The plan selects nothing and recommends the full suite.
- A package has no script `test`. Scripts such as `test:unit` are used, and without any the plan says so.
- `pnpm-workspace.yaml` or a manifest cannot be read. This is an error.

## Requirements *(mandatory)*

### Functional Requirements

#### FR-001: Packages of the workspace

`req:test-plan/fr-001#1`

The packages MUST be those that `pnpm-workspace.yaml` in the root of the project selects, with the names, scripts and
dependencies in their manifests. Without this file there are none. A file that cannot be understood is an error.

Needs: impl, test

#### FR-002: Selection with reasons

`req:test-plan/fr-002#3`

`specknit tests` MUST select each package that has a changed file, that has a test for an affected requirement, that has a
test for a requirement that relies on an affected one, or that depends, directly or not, on a package with changes. A
requirement is affected if it was changed or removed, or if its implementation is in a changed file. The plan gives every
reason, and keeps packages apart that are only selected for one of the last two. The changes are those of `specknit review`.
Packages with other tests that `specknit gate` needs for the same change are selected too (`req:affected/fr-007`).

Needs: impl, test

#### FR-003: Uncertain scope

`req:test-plan/fr-003#2`

The plan MUST list changed files that have no tag, apart from documents. It MUST recommend the full suite, with the
reasons, if there is a change outside of all packages, a changed or removed requirement without a linked test, a
selected package with a linked test or an expected report and without a script for its tests, a deleted manifest, or no workspace.

Needs: impl, test

#### FR-004: Commands

`req:test-plan/fr-004#2`

The plan MUST give commands with the real names and scripts, and the configured reports that they should write. They use Turborepo if the root
installs it and its configuration has the task, whatever it is called, and pnpm otherwise. The commands for the full suite cover the scripts of
all packages. It MUST NOT run them.

Needs: impl, test

#### FR-005: State of each test

`req:test-plan/fr-005#1`

For each test tag the plan MUST say whether its tests passed, failed or were skipped in a current run, have outdated
results, have no result, or cannot be resolved, and whether the tag is in the selection. The rules for matching and age
are those of `verify`. A missing or unusable report does not stop the command.

Needs: impl, test

#### FR-006: Always partial

`req:test-plan/fr-006#1`

The output MUST call itself partial, whatever the results are, and refer to `specknit verify`. It writes nothing, and
the exit code is `0` when a plan was possible.

Needs: impl, test

#### FR-007: Where packages are searched

`req:test-plan/fr-007#1`

Packages MUST only be searched in the directories to which the patterns of `pnpm-workspace.yaml` lead. For `**`, directories that Git ignores
MUST be left out. A package that a pattern leads to without `**` counts even if Git ignores it, as for pnpm.

Needs: impl, test

### Key Entities

- **Direct evidence**: a changed file, or a trace link to a changed requirement or its implementation.
- **Selection**: the packages in the plan.

## Success Criteria *(mandatory)*

### Outcomes Checked by Hand

- The suggested commands run in the example with the real pnpm, Turborepo, Vitest and Playwright.

## Assumptions

- `verify` does not change. It stays the check of the whole repository.
- Other package managers can follow when they are needed.
- Dependencies come from the manifests, not from the imports in the code.
