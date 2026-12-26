# Feature Specification: One view of the project

**Feature Branch**: `047-snapshot`

**Created**: 2026-12-26

**Status**: Implemented

**Input**: User description: "One analysis engine behind all commands" (issue 109)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - The same facts in every command (Priority: P1)

A developer sees a gap in `specknit status`, and looks at it with `specknit matrix` and `specknit explain`. All of them have to mean the same tests,
results and links.

**Why this priority**: Two commands that disagree make both worthless.

**Independent Test**: Run several commands on one project, and compare what they say about each requirement.

**Acceptance Scenarios**:

1. **Given** a project with gaps, **When** the gate, the matrix, the status and the commands for single checks look at it, **Then** they agree on each
   requirement.
2. **Given** a broken report, **When** someone runs `specknit trace`, **Then** it gives its verdict, because it needs no report.

---

### User Story 2 - No work is done twice (Priority: P1)

A team runs several commands in each pull request. The time should go into the project and not into reading it again.

**Independent Test**: Count what is parsed while a command runs.

**Acceptance Scenarios**:

1. **Given** a helper that all tests use, **When** the gate evaluates them, **Then** the helper is parsed once.
2. **Given** a change of one file, **When** the gate compares it with a base, **Then** only this file is parsed twice, once for each side.

### Edge Cases

- A part cannot be loaded, such as a report, while others can.
- A command writes files and looks at the project afterwards.
- The base of a comparison is a temporary directory that is removed at the end.
- Two packages have a file with the same name and text, which lead to different files.
- A file cannot be parsed, and several tests rely on it.

## Requirements *(mandatory)*

### Functional Requirements

#### FR-001: One model

`req:snapshot/fr-001#1`

Every command that evaluates requirements, code, tests or reviews MUST ask the same model of the project for them. A part is loaded when a command
asks for it, so a command never fails because of a part that it does not need: `specknit trace` reads no reports. An error stays with its part, and
the gate still names the other defects.

Needs: impl, test

#### FR-002: Parsed once

`req:snapshot/fr-002#1`

A command that only reads MUST trace each state of the project at most once, and parse each source file and each report at most once.

Needs: impl, test

#### FR-003: Two states share what is equal

`req:snapshot/fr-003#1`

A command that compares the project with a base MUST parse a source file that is the same on both sides only once. What a file leads to is
still found out for each side.

Needs: impl, test

### Key Entities

- **Snapshot**: one state of a project: its trace, the results and the sources of the tests, and what these rely on.

## Success Criteria *(mandatory)*

### Outcomes Checked by Hand

- The text, the JSON and the exit codes of all commands are those of the version before, for this repository, the Turborepo example and the
  projects of the test suite.
- No run in `benches/README.md` takes longer than before, and no other command takes noticeably longer.

## Assumptions

- Parsing is counted and not reading. A file is still read by flashtrace, for its fingerprint and by the parser, which takes little time.
- The parsed files stay in memory until the command ends. This needs more memory than parsing them again.
- Nothing is kept between two runs. That is a question of its own (issue 110).
