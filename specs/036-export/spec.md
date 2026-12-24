# Feature Specification: A specification to hand over

**Feature Branch**: `036-export`

**Created**: 2026-12-24

**Status**: Implemented

**Input**: User description: "Export a standalone, documents-only specification" (issue 80)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Hand over documents (Priority: P1)

The owner exports the target. Another team gets a directory with nothing but the product definition.

**Why this priority**: It is the purpose of the whole workflow.

**Independent Test**: Export the example, and read the result without the analysis workspace.

**Acceptance Scenarios**:

1. **Given** a complete target, **When** the owner exports it into a new directory, **Then** it says that passwords must contain at least 12 characters, and nothing about 8 or about a change.
2. **Given** a rule that is missing without a decision, **When** the owner exports, **Then** nothing is written.
3. **Given** the name of the studied application in the name of a file, in a hidden comment or in a link, **When** the owner exports, **Then** each of them alone blocks the export.

---

### User Story 2 - Check it before there is code (Priority: P2)

The other team, or the owner, checks the documents where nothing else is available.

**Why this priority**: The receiver has no access to the evidence.

**Independent Test**: Copy the export elsewhere and check it there.

**Acceptance Scenarios**:

1. **Given** an export, **When** somebody runs `specknit export check` in it, **Then** the documents are ready, and the implementation is not evaluated.

### Edge Cases

- A requirement in the middle was removed, so the numbers have gaps.
- A requirement refers to one that is not exported.
- A symbolic link or an image is among the contracts.
- No names of the studied application are configured.
- The target directory exists, or is inside of the project.

## Requirements *(mandatory)*

### Functional Requirements

#### FR-001: Only known documents

`req:export/fr-001#1`

`specknit export --spec-only` MUST take only `spec.md`, `scenarios.md`, `edges.md` and Markdown contracts of the features, the
constitution, and accepted decisions. What belongs to the work on them, such as plans and reviews, is left out and named. Any
other file and every symbolic link blocks the export.

Needs: impl, test

#### FR-002: Local IDs

`req:export/fr-002#1`

The export MUST number features, requirements and decisions without gaps, start each revision at 1, and adapt every reference
and link. A reference to something that is not exported blocks it.

Needs: impl, test

#### FR-003: No history

`req:export/fr-003#1`

The export MUST leave out the description that a specification was made from, its dates and status, clarifications, who
reviewed or decided what, and edge cases and scenarios that do not apply.

Needs: impl, test

#### FR-004: Private names

`req:export/fr-004#1`

The export MUST search the names of files and the whole text, comments and links included, for the aliases in
`export.aliases` of `specknit.toml` and for the paths and identifiers in the ledger, in any case and with any separator. A
match blocks it. So does a project with a ledger that configures no aliases.

Needs: impl, test

#### FR-005: References to a predecessor

`req:export/fr-005#1`

Phrases such as "the old site" MUST block the export. Words that can be harmless, such as "legacy" or "previously", and web
addresses are listed for the review.

Needs: impl, test

#### FR-006: Documents only

`req:export/fr-006#1`

Code, images, comments, raw HTML links, hidden characters and front matter in a document MUST block the export.

Needs: impl, test

#### FR-007: Nothing undecided

`req:export/fr-007#1`

The export MUST be blocked by an open question or placeholder, an undecided scenario or edge case, a requirement that is
missing compared with the baseline, a requirement that the ledger lists without an approval, and a protected file without a valid
approval.

Needs: impl, test, req:baseline/fr-004#*, req:extract/fr-004#*

#### FR-008: Preview

`req:export/fr-008#1`

`--preview` MUST show the documents as they would be exported, with everything that is left out and all
findings, and write nothing.

Needs: impl, test

#### FR-009: All or nothing

`req:export/fr-009#1`

The export MUST go to a directory outside of the repository that does not exist or is empty, and appear there completely or not
at all. It starts nothing afterwards.

Needs: impl, test

#### FR-010: Check in isolation

`req:export/fr-010#1`

`specknit export check` MUST check a directory with exported documents without any other source, and tell whether the documents
are ready apart from the implementation, which it does not evaluate. `trace` and `gate` do not change.

Needs: impl, test

#### FR-011: Confirmation

`req:export/fr-011#1`

The export MUST show the same as the preview and ask on the terminal whether it is free of indirect references. There is no
option to skip the question, and without a terminal nothing is exported.

Needs: impl, test, req:export/fr-008#*

### Key Entities

- **Handoff**: the exported directory.
- **Alias**: a name by which the studied application could be recognized.

## Assumptions

- Copied texts of the user interface cannot be recognized, so the person who confirms looks for them.
- The boundary between the workspaces is up to the people. specknit cannot enforce who has access to what.
