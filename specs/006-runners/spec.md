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

**Independent Test**: Verify a project against the JSON report of a real Vitest run, and one against a Playwright run.

**Acceptance Scenarios**:

1. **Given** a tagged Vitest test that passed, **When** the developer verifies with the runner `vitest`, **Then** the
   requirement is verified.
2. **Given** a Playwright test that passed in one project and failed in another, **When** the developer verifies,
   **Then** the requirement is not verified, and the report names the test and the project in which it failed.
3. **Given** a tag at a test whose title is computed, **When** the developer verifies, **Then** the tag is reported with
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
- Two tests in one file have the same titles.
- A Playwright suite has no title.
- A report was written on another computer, so that its absolute paths do not exist here.
- A file was imported by neither runner, so that no report mentions it.

## Requirements *(mandatory)*

### Functional Requirements

#### FR-001: Reports named by options

`req:runners/fr-001#1`

`specknit verify` MUST accept `--runner`, `--results` and `--root` for one report. They replace the configured reports.
Without any option and configuration, or with `--results` alone, the runner is `nextest`, with its default report.
An unknown runner, or a runner without a default report and no `--results`, is an error with exit code `2`.

Needs: impl, test

#### FR-002: Reports in the configuration

`req:runners/fr-002#1`

Each `[[verify.reports]]` in `specknit.toml` MUST name a `runner` and can have `results` and `root`, both relative to the
root of the project and inside it. A list in a profile replaces the shared one. An unknown runner is an error in the
configuration.

Needs: impl, test

#### FR-003: Vitest

`req:runners/fr-003#1`

The runner `vitest` MUST read the output of Vitest's JSON reporter. Passed, flaky, failed, skipped and missing tests stay
distinct. A test that passed although the report has failures of earlier attempts is flaky.

Needs: impl, test

#### FR-004: Playwright

`req:runners/fr-004#1`

The runner `playwright` MUST read the output of the JSON reporter of Playwright Test, and keep the results of each
project apart. A test that Playwright lists but did not start did not run.

Needs: impl, test

#### FR-005: The right JavaScript test

`req:runners/fr-005#1`

A tag in JavaScript or TypeScript MUST be linked to the test or suite that contains it or follows it, by file, titles of
the enclosing suites and title. A tag at a suite stands for all tests in it.

Needs: impl, test

#### FR-006: Titles that cannot be mapped

`req:runners/fr-006#1`

If a title is not a constant, a test is declared in a loop or function, or titles repeat in a file, the tag MUST be
reported as unresolved with the reason. That includes a suite that contains such a test.

Needs: impl, test

#### FR-007: Several reports

`req:runners/fr-007#1`

`specknit verify` MUST check each tag against the reports that cover its file. Every execution that these reports have of
a selected test has to pass, and each is shown with its project or browser, if the report names one. Equal names or
relative paths in different packages have no influence on each other.

Needs: impl, test

#### FR-008: Age of each report

`req:runners/fr-008#1`

Every report MUST be newer than the sources, by the start of the run that it records. A report without a usable start is
refused.

Needs: impl, test

#### FR-009: Reports of another place

`req:runners/fr-009#1`

A report whose test files are all outside its workspace root MUST be refused with both paths named, instead of
reporting that no test ran.

Needs: impl, test

#### FR-010: Contract of an adapter

`req:runners/fr-010#1`

An adapter MUST only link places in the source to tests and turn a report into cases. The verdict, the age check, the
command line and all reports work with any registered adapter without a change.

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
- A test that is expected to fail and does (`test.fails`, `test.fail`) passed, as both runners report it.
- Vitest's JSON has no project names. Executions in several projects are all checked, but look alike.
- A failed `afterAll` of Vitest is recorded for the file and not for a test, so it does not affect a tag. The exit code of
  the runner covers it.
