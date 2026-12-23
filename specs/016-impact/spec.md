# Feature Specification: Impact of a change

**Feature Branch**: `016-impact`

**Created**: 2026-12-23

**Status**: Implemented

**Input**: User description: "Explain what a change of a requirement or file can affect, before and after it" (issue 45)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Before the edit (Priority: P1)

An agent is about to change a file or a requirement and wants to know what else to look at.

**Why this priority**: It is cheaper than a broken feature.

**Independent Test**: Ask for a file with code of a requirement that others rely on.

**Acceptance Scenarios**:

1. **Given** a file with code for authentication, **When** its impact is shown, **Then** authentication and its consumers are
   named as possibly affected, with their tests.

---

### User Story 2 - In the review (Priority: P1)

A reviewer looks at a branch and wants to know which features it can affect. The trace may be green, because the consumers
accept any revision.

**Why this priority**: A green trace hides it.

**Independent Test**: Raise authentication and compare with the base.

**Acceptance Scenarios**:

1. **Given** a raised requirement, **When** the impact since the base is shown, **Then** direct and indirect consumers are
   named, also those whose references still match.
2. **Given** a consumer that lost its reference in the same change, **When** it is shown, **Then** the removed link is named.

### Edge Cases

- A removed requirement whose consumers are still there.
- A changed file without a tag.
- A change of a test only.
- A changed file that has code for several requirements.

## Requirements *(mandatory)*

### Functional Requirements

#### FR-001: What to ask

`req:impact/fr-001#1`

`specknit impact` MUST answer for requirements, for files, or for everything that changed since a Git revision. An ID or a
file that does not exist is an error, as for `specknit query`.

Needs: impl, test, req:query/fr-001#*

#### FR-002: Affected requirements

`req:impact/fr-002#1`

The impact MUST name the changed requirements with the reason, and everything that relies on them, directly or not, up to
`--depth` if it is given. It MUST tell apart what follows from the definition of a requirement, and what is only possible
because a file with its code changed. A change of a test affects nobody else.

Needs: impl, test

#### FR-003: Since a base

`req:impact/fr-003#1`

The changes since a revision MUST be those of `specknit review`, with the same merge base and the same files. Links and
requirements that only the base has MUST be included and marked.

Needs: impl, test, req:review/fr-001#*

#### FR-004: Tests to review

`req:impact/fr-004#1`

The impact MUST name the tests of the changed and of the affected requirements, and keep them apart.

Needs: impl, test

#### FR-005: Features and unknown effects

`req:impact/fr-005#1`

The impact MUST name the features with changed or affected requirements, and the files whose effect is unknown because
they have no tag.

Needs: impl, test

#### FR-006: Advice

`req:impact/fr-006#1`

The impact MUST NOT change anything or influence the exit code, which is `0` if there is an answer. The text and `--json`
say the same, in the same order each time.

Needs: impl, test

#### FR-007: Use by agents

`req:impact/fr-007#1`

The skill for the implementation MUST let the agent look up the requirements and the impact of a file before it changes
existing code, and name the tests that deserve a review.

Needs: impl, test

### Key Entities

- **Explicit**: the definition of a requirement changes, and references lead to it.
- **Possible**: a file changes that has something for the requirement.

## Success Criteria *(mandatory)*

### Outcomes Checked by Hand

- For a merged pull request of this repository, the impact names the requirements that it touched.

## Assumptions

- Which lines of a file belong to which tag is not known, so a changed file counts for all of its tags.
