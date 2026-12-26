# Feature Specification: The history of requirements

**Feature Branch**: `053-lifecycle`

**Created**: 2026-12-26

**Status**: Implemented

**Input**: User description: "Keep the history of requirements that are split, merged, moved, replaced or withdrawn" (issue 118)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - See a split as a split (Priority: P1)

A developer splits a requirement about passwords into three. The reviewer sees one removed requirement and three added ones, and has to
guess that they belong together. With a record of the split, the review shows it as one change.

**Why this priority**: A removal that nobody understands is either waved through or discussed again.

**Independent Test**: Split a requirement, record it, and run `specknit review --base main`.

**Acceptance Scenarios**:

1. **Given** a recorded split, merge, move, replacement or withdrawal, **When** the reviewer runs `specknit review`, **Then** one entry shows the
   old and the new requirements with the reason.
2. **Given** a moved requirement whose code and tests have the old ID, **When** the trace and the gate run, **Then** the new one has no code,
   no test and no review.

---

### User Story 2 - Find out where a requirement went (Priority: P1)

Two years later, a developer finds the ID `req:runners/fr-003` in an old commit and wants to know what became of it.

**Why this priority**: It is the reason for keeping a history. In this repository, the answer was a sentence at the end of a specification.

**Independent Test**: Query an ID that is gone, and one that came from it.

**Acceptance Scenarios**:

1. **Given** an ID that was replaced, **When** it is queried, **Then** the answer names the successors and the record.
2. **Given** a requirement that came from another one, **When** it is queried, **Then** the answer names its predecessors, also earlier ones.

---

### User Story 3 - Trust the records (Priority: P2)

A maintainer wants mistakes in the records to be found before somebody relies on them.

**Why this priority**: A wrong history is worse than none.

**Independent Test**: Record a split into an ID with a typo and run `specknit lint`.

**Acceptance Scenarios**:

1. **Given** a record with an ID that never existed, a circle, or an ID that is used again, **When** `specknit lint` runs, **Then** it names the
   line.

### Edge Cases

- One part of a split keeps the old ID with a new revision, or several requirements are merged into one that existed.
- A successor is split again later, or a requirement moves to a feature and that one is withdrawn.
- The repository has no history here: a shallow clone, or no Git at all.
- A requirement was added and split on the same branch, so the base never had it.
- The directory of a feature is gone together with its requirements.
- A requirement is deprecated and still there.

## Requirements *(mandatory)*

### Functional Requirements

#### FR-001: The record

`req:lifecycle/fr-001#1`

A feature MUST be able to have a `changes.toml` next to `spec.md`, with a list of tables `changes`. Each has a `type`, which is `split`, `merged`,
`moved`, `replaced`, `withdrawn` or `deprecated`, the old requirements in `from` and the new ones in `to`, by their whole IDs with the revisions
at that time, and optionally `reason` and `decided_by`. A withdrawal needs both. It can be about requirements of other features. A file that
cannot be understood is an error with its line, exit code `2`, for each command that uses it.

Needs: impl, test

#### FR-002: The same rules for a baseline

`req:lifecycle/fr-002#1`

The decisions about a baseline and these records MUST follow the same rules for how many old and new requirements a change has, and for what
it has to say. The decisions stay private and are not read as a history of the project.

Needs: impl, test, req:baseline/fr-005#*

#### FR-003: One change in the review

`req:lifecycle/fr-003#1`

`specknit review` MUST show each recorded change that is new since the base, or whose old requirements changed since then, as one entry with
its record, its reason, and the old and new requirements with their texts and evidence. A requirement is shown once. The entry says that
nothing of the old evidence counts for the new ones.

Needs: impl, test, req:review/fr-004#*, req:review/fr-005#*

#### FR-004: No evidence is inherited

`req:lifecycle/fr-004#1`

A record MUST NOT change the verdict of `trace`, `verify`, `gate`, `matrix` or an unmodified `flashtrace`. A successor needs its own code, tests,
results and reviews, also if its text is the same. Only a test can show that something has no effect.

Needs: test

#### FR-005: History

`req:lifecycle/fr-005#1`

`specknit query` MUST show for a requirement and for a feature the records that lead to it and those that lead on from it, over all steps, with
their places. For an ID that is gone and has a record, it shows these instead of an error, and says that the requirement does not exist any
more.

Needs: impl, test, req:query/fr-001#*

#### FR-006: Broken records

`req:lifecycle/fr-006#1`

`specknit lint` MUST report as errors: a file or a change that breaks the rules of a record, an old or new requirement that never existed, also at
that revision, a circle, a second record that ends the same requirement, and an ID that was ended and is still or again defined. An old
requirement can only live on if it is among the new ones with a higher revision.

Needs: impl, test

#### FR-007: What the history cannot tell

`req:lifecycle/fr-007#1`

Whether an old requirement existed MUST be looked up in the Git history of `HEAD`. If that is incomplete or absent and does not have the
requirement, the lint MUST warn that this is unknown, and name the command that fetches the history.

Needs: impl, test

#### FR-008: Deprecated requirements stay in force

`req:lifecycle/fr-008#1`

A requirement that is recorded as deprecated MUST still be defined, and still needs its code and tests until another record ends it. The query
shows that it is deprecated, and what to use instead if the record says so.

Needs: impl, test

### Key Entities

- **Record**: what became of one or several requirements, as a person wrote it down.
- **Successor**: a requirement that took over from another one. The record says where to look, and proves nothing.

## Success Criteria *(mandatory)*

### Outcomes Checked by Hand

- The replacement of three requirements of `specs/006-runners/`, which this repository had as a sentence, is a record that the query shows.

## Assumptions

- Nobody has to record a change. Without a record, the review shows what was removed and added, as before.
- A requirement that never got into the main branch needs no record.
- An ID in a commit that only another branch has does not count as one that existed.
- Tags in code are not rewritten.
