# Feature Specification: Two systems compared

**Feature Branch**: `037-parity`

**Created**: 2026-12-24

**Status**: Implemented

**Input**: User description: "Verify parity after a rewrite" (issue 80)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Find what differs by accident (Priority: P2)

The new system runs. QA runs one Playwright suite against both systems, as two projects, and wants to know which differences
were intended.

**Why this priority**: It follows the export and can be used later.

**Independent Test**: Write reports for two projects, and compare.

**Acceptance Scenarios**:

1. **Given** results for both systems, **When** QA runs `specknit parity original`, **Then** preserved behaviour that fails on the new system is an unexpected difference, and the longer password is an intended one.
2. **Given** no result for the new system, **When** QA runs it, **Then** the requirement is unverified, and the exit code is not 0.

### Edge Cases

- A test was skipped, or ran in one environment only.
- The results are older than the tests.
- The absence of a removed behaviour cannot be observed.
- A requirement needs no test.

## Requirements *(mandatory)*

### Functional Requirements

#### FR-001: Two environments

`req:parity/fr-001#1`

`specknit parity <baseline>` MUST take the results of `verify.reports` and tell the environments apart by the names of the test
projects in `parity.baseline` and `parity.target` of `specknit.toml`. It runs no tests. Nothing of it is part of an export.

Needs: impl, test

#### FR-002: Expectations

`req:parity/fr-002#1`

Preserved behaviour MUST pass the same tests in both environments. Modified behaviour MUST pass the tests for the revision of
the baseline there, and those for the current revision in the target. Added behaviour MUST pass in the target.

Needs: impl, test, req:baseline/fr-004#*

#### FR-003: Removed behaviour

`req:parity/fr-003#1`

A removed requirement MUST have a test in the decisions that shows its absence and passes in the target, or the statement that
the absence cannot be observed, which is shown.

Needs: impl, test

#### FR-004: No evidence is no pass

`req:parity/fr-004#1`

A test that is missing, skipped, outdated, or without a result in the environment MUST make the requirement unverified.

Needs: impl, test

#### FR-005: Report

`req:parity/fr-005#1`

The text and `--json` MUST have counts, the IDs and the reasons, and tell unexpected differences, intended changes, missing
decisions and missing evidence apart. The exit code is `0` only if there are neither unexpected differences nor missing
decisions or evidence. `specknit gate` does not depend on any of this.

Needs: impl, test

### Key Entities

- **Environment**: a system under test, which is one or more projects of the test runner.

## Assumptions

- The tests live in the analysis workspace or in a separate one for QA with a copy of the specifications, the baseline and its
  decisions.
