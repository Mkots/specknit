# Feature Specification: Monorepos

**Feature Branch**: `007-monorepo`

**Created**: 2026-12-23

**Status**: Implemented

**Input**: User description: "Support pnpm and Turborepo monorepos" (issue 23)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - One specification for all packages (Priority: P1)

A team keeps its requirements in the root of a pnpm workspace. The code for one of them is in an app, its unit tests are
in a shared package and its end-to-end test is in a third one. The team wants one answer to the question whether the
requirement is done.

**Why this priority**: It is the reason for the feature.

**Independent Test**: Trace the example from the root and from a package.

**Acceptance Scenarios**:

1. **Given** a requirement with evidence in three packages, **When** a developer runs `specknit trace` in one of them,
   **Then** the verdict and the evidence are those of a run in the root.
2. **Given** two features, **When** a developer selects one, **Then** the report has its evidence from every package.

---

### User Story 2 - Trust the results of all packages (Priority: P1)

CI runs the tests of all packages with Turborepo. Afterwards one command says which requirements passed, also if a test
failed.

**Why this priority**: A green trace says nothing about the tests.

**Independent Test**: Run the tests of the example and `specknit verify`, then remove one report and repeat it.

**Acceptance Scenarios**:

1. **Given** reports of Vitest and Playwright from several packages, **When** `specknit verify` runs, **Then** it gives
   one report, and tests with the same name in different packages are kept apart.
2. **Given** a report that is missing, older than the sources or has a failed test, **When** `specknit verify` runs,
   **Then** the requirement does not appear as verified.

---

### User Story 3 - Notice generated files (Priority: P2)

Playwright copies the source of a failed test, with its tags, into a Markdown file. A developer wants to hear that such
files are traced, instead of searching for the reason of a duplicate.

**Why this priority**: The ignore rules that most projects have already prevent it.

**Independent Test**: Remove the ignore rules of the example and run `specknit check`.

**Acceptance Scenarios**:

1. **Given** generated files that are ignored, **When** any command runs, **Then** they change nothing.
2. **Given** generated files that are not ignored, **When** a developer runs `specknit check`, **Then** it names their
   directories.

### Edge Cases

- A package has a `specknit.toml` of its own. The root's `.specify/` decides, so it is not read.
- Turborepo restores a report from its cache. The report has the time of the original run.
- Only the affected packages were tested, so the reports of the others are missing.

## Requirements *(mandatory)*

### Functional Requirements

#### FR-001: One project from every directory

`req:monorepo/fr-001#1`

In every directory below a root with `.specify/`, `lint`, `trace` and `check` MUST use the configuration, the profile and
the evidence that they use in the root, and reach the same verdict. A `specknit.toml` in a package has no effect.

Needs: impl, test

#### FR-002: A feature spans packages

`req:monorepo/fr-002#1`

A trace that is limited to a feature MUST include all evidence of its ID group, whichever package holds it and whichever
directory the command runs in.

Needs: impl, test

#### FR-003: Generated files

`req:monorepo/fr-003#1`

Files that the ignore rules exclude MUST NOT count as evidence. `check` MUST name the directories of Turborepo, of
Playwright and of the configured test reports from which files are traced, and advise to ignore them. This does not fail
the check, and `trace` keeps the verdict of `flashtrace`.

Needs: impl, test

#### FR-004: Results of several packages

`req:monorepo/fr-004#1`

With a report for each package in the root configuration, `verify` MUST give the same result in every directory of the
project and keep apart tests that have the same name and path within their packages. A requirement whose report is
missing, outdated or has a failed test for it is not verified.

Needs: test

### Key Entities

- **Workspace**: the repository with its root `.specify/`, `specs/` and `specknit.toml`.
- **Package**: a directory with its own tests and test report. It has no specification of its own.

## Success Criteria *(mandatory)*

### Outcomes Checked by Hand

- CI runs the example with the real pnpm, Turborepo, Vitest and Playwright, and `specknit verify` accepts the results.

## Assumptions

- There is one project for the whole repository. Nested projects are out of scope.
- `verify` reads the reports as described in `specs/006-runners/`. This feature adds no reader and no plugin for Turborepo.
- Paths in the output of `trace` and `verify` start at the working directory, as flashtrace prints them.
