# Feature Specification: Reporters for other test runners

**Feature Branch**: `040-conformance`

**Created**: 2026-12-26

**Status**: Implemented

**Input**: User description: "Publish the reporter core as a package, and give authors of a reporter a way to check it" (issue 113)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Check what a reporter writes (Priority: P1)

A developer writes a reporter for a runner that specknit does not support. They want to know whether its reports are right before
anybody relies on them.

**Why this priority**: A reporter that hides a retry or an interrupted run makes requirements look verified.

**Independent Test**: Run the prescribed tests with a reporter, and compare the reports with a command.

**Acceptance Scenarios**:

1. **Given** a report, **When** it does not fit the format or cannot be true, **Then** the command says why and exits with `1`.
2. **Given** the reports of the prescribed tests, **When** the reporter calls a repeated test passed, **Then** the case of the
   retries fails, and the others do not.
3. **Given** a runner without retries, **When** the author writes that down with a reason, **Then** the case is left out and shown.

---

### User Story 2 - Build on what exists (Priority: P2)

A developer writes a reporter in JavaScript and does not want to write files, run IDs and the state of Git again.

**Independent Test**: Follow the guide with the test runner of Node.js.

### Edge Cases

- A case has no reports, or its directory has a wrong name.
- Reports are right by themselves and do not belong together.
- A report has a version that this specknit does not know.

## Requirements *(mandatory)*

### Functional Requirements

#### FR-001: Validate reports

`req:conformance/fr-001#1`

`specknit reporter validate` MUST check each named report, and each below a named directory, by the rules of `specknit verify`, without a
project and offline. It says what is wrong with each file, and whether they are one run with all its shards. The exit code is `1` if
something is wrong, and `2` if a file cannot be read or there is none.

Needs: impl, test, req:reporters/fr-002#*, req:reporters/fr-010#*

#### FR-002: Notes

`req:conformance/fr-002#1`

For a valid report, the command MUST name what limits its use: tests without a position or without attempts, no statement about what was
tested, and each reason for which `specknit verify` would not be clean. Notes do not change the exit code.

Needs: impl, test

#### FR-003: The conformance suite

`req:conformance/fr-003#1`

`specknit reporter conformance` MUST compare the reports in a directory for each case with what happened in the prescribed tests. For each
case it shows its requirement and the first thing that is wrong. A case without reports is a defect. A directory that is no case, or
none at all, is an error with exit code `2`.

Needs: impl, test

#### FR-004: What a runner cannot do

`req:conformance/fr-004#1`

An author MUST be able to leave out a case with a reason in `conformance.toml`, and the result shows it. The cases without which a wrong
result could look verified cannot be left out.

Needs: impl, test

#### FR-005: The cases

`req:conformance/fr-005#1`

There MUST be cases for a passed, a failed and a skipped test, an expected failure, retries, a table of parameters, equal titles, a
failing hook, a filtered and an interrupted run, shards, two runs, and the content that was tested. Each has a valid and a broken example
in `schemas/conformance/`, and `--list` says what to run for it.

Needs: impl, test

#### FR-006: The official reporters

`req:conformance/fr-006#1`

The reporters for Vitest and Playwright MUST pass the suite in CI, by the command and with reports of real runs.

Needs: test:conformance/fr-006-vitest, test:conformance/fr-006-playwright

#### FR-007: The package

`req:conformance/fr-007#1`

What the reporters share MUST be a package on npm with the version of specknit, `@mkots/specknit-reporter-sdk`. The official reporters
keep it bundled and have no dependencies. Only CI and a release show this, so there is no test in the suite.

Needs: impl

#### FR-008: The guide

`req:conformance/fr-008#1`

A guide MUST show how to write a reporter, with an example for the test runner of Node.js that passes the suite. It says what another
language needs before a reporter for it is of use.

Needs: test

### Key Entities

- **Case**: a kind of run with prescribed tests, and what its reports have to say.

## Success Criteria *(mandatory)*

### Outcomes Checked in CI

- Vitest, Playwright and the example pass, each with the reports of the same commit.

## Assumptions

- Reporters for more runners are issues of their own.
- specknit loads no plugins. A file in the documented format is enough.
