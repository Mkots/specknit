# Feature Specification: Traceability matrix

**Feature Branch**: `017-matrix`

**Created**: 2026-12-23

**Status**: Implemented

**Input**: User description: "Share one row per requirement with its design, implementation, tests and results" (issue 45)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - See where a feature stands (Priority: P2)

A reviewer wants one table with every requirement, instead of the reports of three commands.

**Why this priority**: The information is there, but in several places.

**Independent Test**: Run `specknit matrix --html-report matrix.html` after the tests.

**Acceptance Scenarios**:

1. **Given** a requirement with an outdated implementation and a passing test, **When** the matrix is shown, **Then** the row
   shows both, and the outdated implementation as a gap.

### Edge Cases

- There are no test results.
- A test passed, but the sources are newer.
- A requirement that needs no test.
- A design item that is missing, so that nobody knows what else is needed.

## Requirements *(mandatory)*

### Functional Requirements

#### FR-001: One row for each requirement

`req:matrix/fr-001#1`

`specknit matrix` MUST show one row for each requirement, of the project or of one feature, with its revision. Design
items are in the row of the requirement that they belong to, and get their own only if there is none.

Needs: impl, test

#### FR-002: Links

`req:matrix/fr-002#1`

Each row MUST say for design, implementation and tests whether they are linked, made for another revision, missing or not
needed, and which dependencies are broken or incomplete.

Needs: impl, test, req:dependencies/fr-003#*

#### FR-003: Results

`req:matrix/fr-003#1`

Each row MUST show the results of its tests: passed, failed, skipped, outdated or unavailable. The rules are those of
`specknit tests`. A good result MUST NOT hide a gap: a row names all of them.

Needs: impl, test, req:test-plan/fr-005#*

#### FR-004: Approvals

`req:matrix/fr-004#1`

If approvals are enabled, each row MUST show whether the document with the requirement is approved, by whom or why not. This
is no gap of the requirement.

Needs: impl, test

#### FR-005: Output

`req:matrix/fr-005#1`

The matrix MUST be available as text, as JSON and, with `--html-report`, as a standalone HTML file. It decides nothing and
exits with `0` if it could be made.

Needs: impl, test

#### FR-006: Kinds of evidence

`req:matrix/fr-006#1`

Each row MUST show the kinds of evidence of `req:gate/fr-012` as the gate has them, also if they are absent or were not measured.

Needs: impl, test, req:gate/fr-012#*

### Key Entities

- **Gap**: something that is missing, outdated, failed or unknown for a requirement.

## Success Criteria *(mandatory)*

### Outcomes Checked by Hand

- The HTML file can be read without specknit.

## Assumptions

- `trace` and `verify` stay the gates in CI.
