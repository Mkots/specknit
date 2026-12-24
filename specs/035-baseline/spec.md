# Feature Specification: A baseline and what became of it

**Feature Branch**: `035-baseline`

**Created**: 2026-12-24

**Status**: Implemented

**Input**: User description: "Freeze a baseline and edit the target" (issue 80)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Freeze what was reviewed (Priority: P1)

After the review, the owner freezes the requirements under a name and starts to change them for the new product.

**Why this priority**: Without a fixed point, a loss cannot be told from a decision.

**Independent Test**: Create a baseline, change the specifications, and compare.

**Acceptance Scenarios**:

1. **Given** only approved requirements, **When** the owner creates the baseline `original`, **Then** it holds their documents, whatever happens to Git afterwards.
2. **Given** a baseline with that name, **When** the owner creates it again, **Then** nothing changes, and the exit code is 2.

---

### User Story 2 - See every difference (Priority: P1)

The owner raises the password length, adds a field, removes another on purpose and forgets a rule.

**Why this priority**: The forgotten rule is what a rewrite usually loses.

**Independent Test**: Compare the example of issue 80 with its baseline.

**Acceptance Scenarios**:

1. **Given** these changes, **When** the owner runs `specknit baseline diff original`, **Then** one requirement is preserved, one modified, one added, one intentionally removed, and one is missing with exit code 1.
2. **Given** a new framework in the constitution and the decisions, **When** the owner compares again, **Then** every requirement is preserved.

### Edge Cases

- A requirement was renamed, split, or merged with another one.
- A decision to remove a requirement that is still there.
- The text changed and the revision did not.
- The file of the baseline was edited.

## Requirements *(mandatory)*

### Functional Requirements

#### FR-001: Create a snapshot

`req:baseline/fr-001#1`

`specknit baseline create <name>` MUST store the specifications, scenarios, edge cases and contracts of all features in one
file below `.specify/baselines/`, from which they can be restored without Git. It also creates an empty table for decisions.

Needs: impl, test

#### FR-002: Only what was reviewed

`req:baseline/fr-002#1`

If the project has a ledger, `baseline create` MUST refuse as long as a requirement is not approved in it. Without a ledger,
and for entries of the inventory that are unresolved or unexamined, it says so.

Needs: impl, test, req:extract/fr-004#*

#### FR-003: Immutable

`req:baseline/fr-003#1`

A baseline MUST NOT be replaced, and one whose content does not fit its checksum MUST NOT be used.

Needs: impl, test

#### FR-004: Compare the target

`req:baseline/fr-004#1`

`specknit baseline diff <name>` MUST call each requirement preserved, modified, added, intentionally removed, or missing
without a decision. Missing ones and contradictory decisions are listed separately and lead to exit code `1`. Decisions about
the technology change nothing here.

Needs: impl, test

#### FR-005: Private decisions

`req:baseline/fr-005#1`

The table next to the baseline MUST take removals, renames and splits. A removal without a reason and a name does not count.
A renamed requirement with the same text is preserved, and the parts of a split one are not additions.

Needs: impl, test

#### FR-006: Lost scenarios

`req:baseline/fr-006#1`

A scenario that applied to a preserved requirement and is gone MUST be reported like a missing requirement, unless the table
has a reason for it.

Needs: impl, test

#### FR-007: Same revision

`req:baseline/fr-007#1`

A changed text at the same revision MUST be marked, as `specknit review` does, with the advice to raise the revision if the
meaning changed.

Needs: impl, test, req:review/fr-004#*

### Key Entities

- **Baseline**: the reviewed documents at one point, with a name.
- **Target**: the documents in `specs/` as they are now.

## Assumptions

- The target is edited in the analysis workspace, in the same files.
- Prose outside of requirements and `scenarios.md` is not compared.
