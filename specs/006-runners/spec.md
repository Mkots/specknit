# Feature Specification: Runners

**Feature Branch**: `006-runners`

**Created**: 2026-12-23

**Status**: Implemented

**Input**: User description: "Support Vitest and Playwright through extensible verify adapters" (issue 21)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Verify TypeScript and JavaScript tests (Priority: P1)

A developer has requirements whose tests run with Vitest or Playwright. They want `specknit verify` to tell whether
these tests passed, as it does for Rust.

**Why this priority**: It is the reason for the feature.

**Independent Test**: Verify a project against the report of a real Vitest run, and one against a Playwright run.

**Acceptance Scenarios**:

1. **Given** a tagged Vitest test that passed, **When** the developer verifies, **Then** the requirement is
   verified.
2. **Given** a Playwright test that passed in one project and failed in another, **When** the developer verifies,
   **Then** the requirement is not verified, and the report names the test and the project in which it failed.
3. **Given** a tag at a function that declares tests, **When** the developer verifies, **Then** the tag is reported with
   the reason, whatever the results say.

---

### User Story 2 - One repository, several runners (Priority: P1)

A monorepo has packages with unit tests and a package with browser tests. One command has to check all of them.

**Why this priority**: Specs span packages, and a run of one runner covers only some of the tags.

**Independent Test**: Configure the reports of two Vitest packages and one Playwright package, and let one test fail.

**Acceptance Scenarios**:

1. **Given** two packages with a test of the same name in a file of the same relative path, **When** one of them fails,
   **Then** only the tag in that package is unverified.

---

### User Story 3 - Add another runner (Priority: P2)

A contributor wants to support a further test runner without touching the verdict, the command line or the reports.

**Why this priority**: The first two stories work without it.

**Independent Test**: Register an adapter that exists only in the tests, and verify a project with it.

**Acceptance Scenarios**:

1. **Given** an adapter and its entry in the registry, **When** its name is used as the runner, **Then** all forms of the
   report show its results.

### Edge Cases

- A test title contains escapes, quotes or repeated spaces.
- A tagged suite contains a test with a generated title.
- A Playwright suite has no title.
- The options fit several configured reports, or a report that is about another workspace.
- Jobs run parts of a Cargo workspace, and each writes a report with an ID of its own.
- A file was imported by neither runner, so that no report mentions it.

## Requirements *(mandatory)*

### Functional Requirements

#### FR-001: Reports named by options

`req:runners/fr-001#2`

`specknit verify` MUST accept `--runner`, `--source`, `--results` and `--root` for one report. If the settings list reports, the
options choose the one that fits all of them, and everything that the settings demand of it still counts. `--results` chooses the
report with this place, or names another place for the only one that fits the other options. If none or several fit, that is an
error with exit code `2` that names them. Without reports in the settings, the options describe the report, and the runner is
`nextest` if they do not name one. An unknown runner, or a runner without a default report and no `--results`, is an error with exit
code `2`.

Needs: impl, test

#### FR-002: Reports in the configuration

`req:runners/fr-002#1`

Each `[[verify.reports]]` in `specknit.toml` MUST name a `runner` and can have `results` and `root`, both relative to the
root of the project and inside it. A list in a profile replaces the shared one. An unknown runner is an error in the
configuration.

Needs: impl, test

#### FR-005: The right JavaScript test

`req:runners/fr-005#2`

A tag in JavaScript or TypeScript MUST be linked to the declaration of the test or suite that contains it or follows it, also in
a loop or with a computed title. A tag in front of a loop stands for the only declaration in it. A tag at a suite stands for all
tests in it.

Needs: impl, test

#### FR-006: Declarations that cannot be mapped

`req:runners/fr-006#2`

If a test is declared in a function that can be called from several places, or a loop at the tag declares several tests, the tag
MUST be reported as unresolved with the reason. That includes a suite that contains such a function.

Needs: impl, test

#### FR-007: Several reports

`req:runners/fr-007#1`

`specknit verify` MUST check each tag against the reports that cover its file. Every execution that these reports have of
a selected test has to pass, and each is shown with its project or browser, if the report names one. Equal names or
relative paths in different packages have no influence on each other.

Needs: impl, test

#### FR-008: Age of each report

`req:runners/fr-008#2`

Every report MUST be about the present sources, by the content that its run tested, or by the start of the run if the content is
unknown. A report without a usable start is refused.

Needs: impl, test

#### FR-010: Contract of an adapter

`req:runners/fr-010#1`

An adapter MUST only link places in the source to tests and turn a report into cases. The verdict, the age check, the
command line and all reports work with any registered adapter without a change.

Needs: impl, test

#### FR-011: One run of a Cargo workspace

`req:runners/fr-011#1`

`specknit verify` and `gate` MUST refuse several nextest reports about the same Cargo workspace unless they name the same run, and
name both reports and runs. A report that does not name its run fits no other one. Reports in specknit's own format and reports about
another Cargo workspace have no influence on this.

Needs: impl, test

### Key Entities

- **Runner**: a program that runs tests. Its adapter knows its report and how its tests are declared.
- **Case**: one execution of a test, with suite, titles, project and outcome.
- **Workspace root**: the directory whose tests a report describes.

## Success Criteria *(mandatory)*

### Outcomes Checked by Hand

- The fixtures are output of real Vitest and Playwright runs and can be produced again with one command.

## Assumptions

- specknit still starts no test runner and does not evaluate configuration files of the runners.
- Existing uses of `verify` with nextest keep their options, exit codes and JSON fields.
- The existing policy applies: skipped is not passed, also if a test is skipped in only one Playwright project.
- How results of Vitest and Playwright are read is described in `specs/030-reporters/`. `changes.toml` says what became of FR-003,
  FR-004 and FR-009.
