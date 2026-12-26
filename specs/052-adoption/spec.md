# Feature Specification: Start in an existing project

**Feature Branch**: `052-adoption`

**Created**: 2026-12-26

**Status**: Implemented

**Input**: User description: "Record what is not covered today, and demand requirements only for new and changed code" (issue 115)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Start without specifying everything (Priority: P1)

A team has a large repository without requirements. They want a required check in CI from the first day, and cannot stop to specify everything.

**Why this priority**: Without this, the gate says either nothing about code without a requirement, or too much.

**Independent Test**: Take a project without specs, record it, run the gate, and add a file.

**Acceptance Scenarios**:

1. **Given** a project without specs, **When** the team runs `specknit init --existing`, `specknit adoption record` and `specknit gate`, **Then** the gate
   passes, and the record has every source and test file.
2. **Given** that project, **When** somebody adds a file without a requirement, **Then** the gate fails and names the file, and none of the old ones.

---

### User Story 2 - Never fall back (Priority: P1)

More and more of the code gets requirements. What is covered once must stay covered.

**Why this priority**: A list of exceptions that can grow in silence is no progress.

**Independent Test**: Link a recorded file, record again, take the link away, and run the gate.

**Acceptance Scenarios**:

1. **Given** a recorded file that got a requirement, **When** the gate runs, **Then** it demands that the file leaves the record.
2. **Given** a file that is not in the record, **When** it loses its last link, **Then** the gate fails.
3. **Given** new gaps, **When** the team records again, **Then** the record does not take them without an explicit option.

### Edge Cases

- The record is missing, broken, or from a newer version.
- A recorded file is deleted or renamed.
- A recorded file is saved with other line endings.
- A requirement with recorded gaps gets a new revision.
- One profile demands more than the other.

## Requirements *(mandatory)*

### Functional Requirements

#### FR-001: Record the gaps

`req:adoption/fr-001#1`

`specknit adoption record` MUST write to `.specify/adoption.json` which source and test files lead to no requirement, with a hash of their text, and which
requirements miss something that the policy demands. The file has one line for each file, in a fixed order, and is the same on
another computer with the same commit. Whether a test ran its code is not recorded, because that depends on the run.

Needs: impl, test, req:untraced/fr-001#*, req:policy/fr-004#*

#### FR-002: New and changed files

`req:adoption/fr-002#1`

A file that leads to no requirement MUST be excused only if it is recorded, and with the mode `new-and-changed` only as long as its text is the recorded
one. Other line endings are no change.

Needs: impl, test

#### FR-003: The gate looks at the record

`req:adoption/fr-003#1`

With the table `[adoption]` in the settings, `specknit gate` MUST fail for each file that is not excused, whatever `--base` says, and MUST accept what a recorded
requirement misses, as long as its revision is the recorded one. A missing or unusable record is an error, and never a pass. A defect of
the trace, a failed test and an outdated review are never excused.

Needs: impl, test, req:gate/fr-011#*

#### FR-004: The record only shrinks

`req:adoption/fr-004#1`

The gate MUST fail if a recorded gap is closed and still in the record. `specknit adoption record` MUST take closed gaps out, and MUST NOT add a gap to a record
that exists, unless `--accept-new` is given. Without it, new gaps are named and the exit code is `1`.

Needs: impl, test

#### FR-005: How far the project is

`req:adoption/fr-005#1`

`specknit adoption` MUST show how many files lead to a requirement, how many requirements have their code and tests, and how many have passed tests, and
which gaps are recorded, closed or not recorded. It changes nothing and gives no verdict.

Needs: impl, test

#### FR-006: Percentages with their numbers

`req:adoption/fr-006#1`

Each percentage MUST come with its number and with what it is a share of. It is rounded down, so that 100% means all. Of nothing, there is no
percentage.

Needs: impl, test

#### FR-007: Setting

`req:adoption/fr-007#1`

`adoption.mode` MUST be `new` or `new-and-changed`, by default the latter, and be the same in every profile.

Needs: impl, test, req:config/fr-003#*

#### FR-008: Start with init

`req:adoption/fr-008#1`

`specknit init --existing` MUST turn the setting on, unless the project has it already, and name `specknit adoption record` as the next step.

Needs: impl, test, req:init-modes/fr-006#*

#### FR-009: Guide

`req:adoption/fr-009#1`

The documentation MUST lead from an existing repository to a required check in CI, and a test MUST follow its commands in the example without its specs.

Needs: test

## Success Criteria *(mandatory)*

### Outcomes Checked by Hand

- specknit's own repository uses the record instead of a comparison with the base branch.

## Assumptions

- Writing requirements for old code is up to the team. `/specknit-extract` and `/specknit-specify` help.
- There is no setting that allows a regression. Whoever wants that uses `--accept-new`, which a review shows.
- A renamed file is a new one, as in `specknit untraced`.
