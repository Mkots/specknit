# Feature Specification: Queries over requirements

**Feature Branch**: `015-query`

**Created**: 2026-12-23

**Status**: Implemented

**Input**: User description: "Explore requirements by ID, feature or file, upstream and downstream, with a Mermaid export" (issue 45)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Look a requirement up (Priority: P1)

Before a refactoring, an agent wants to know which requirements a file serves, and what they say.

**Why this priority**: It replaces reading all specs.

**Independent Test**: Run `specknit query --file src/verify/freshness.rs` in this repository.

**Acceptance Scenarios**:

1. **Given** a file with tags of two features, **When** it is queried, **Then** the requirements of both are shown with their
   code and tests.
2. **Given** an ID with a typo, **When** it is queried, **Then** the command fails and suggests close IDs.

---

### User Story 2 - Follow the references (Priority: P1)

A reviewer of a change in authentication wants to see who relies on it, directly and through others.

**Why this priority**: A change of one feature can break another one.

**Independent Test**: Query authentication downstream with the depths 1 and 2.

**Acceptance Scenarios**:

1. **Given** billing relies on permissions and permissions on authentication, **When** authentication is queried downstream
   with depth 1, **Then** permissions are shown, and that there is more.
2. **Given** the same, **When** the depth is 2, **Then** billing is shown too.

---

### User Story 3 - Share a diagram (Priority: P3)

The reviewer puts the result into a pull request.

**Why this priority**: The text says the same.

**Independent Test**: Paste the diagram into Markdown on GitHub.

**Acceptance Scenarios**:

1. **Given** a title with quotes and brackets, **When** the diagram is made, **Then** it shows them.

### Edge Cases

- A cycle, and two ways to the same requirement.
- A name that is an ID and a feature.
- A file that is ignored, has no tags or is outside of the project.
- An ID that is defined twice, or at two revisions.

## Requirements *(mandatory)*

### Functional Requirements

#### FR-001: Lookup by ID or feature

`req:query/fr-001#1`

`specknit query` MUST find a requirement or design item by its ID, with or without the kind and the revision, and all
items of a feature by its name. If nothing fits, or several things do, it MUST exit with `2` and name close or matching
IDs. It MUST NOT choose one itself.

Needs: impl, test

#### FR-002: What is shown

`req:query/fr-002#1`

For each requirement the query MUST show its text, revision and status, its design, code and tests with their files and
lines, what is missing or made for another revision, and its direct dependencies in both directions.

Needs: impl, test

#### FR-003: Lookup by file

`req:query/fr-003#1`

For a file the query MUST show the requirements that it defines or has tags for, in all features. It MUST say if the file
is not traced, has no tags, or has a tag that nothing needs.

Needs: impl, test

#### FR-004: Walks

`req:query/fr-004#1`

`--upstream` MUST follow the references to what a requirement relies on, `--downstream` back to what relies on it, and
`--depth` limits both. Only dependencies count as steps, not the way to the design of an item. Each item is listed once
at its shortest distance, with all links between the items. If there is more beyond the limit, the output says so. A
cycle ends.

Needs: impl, test

#### FR-005: Mermaid

`req:query/fr-005#1`

`--mermaid` MUST print the walks as a flowchart with the same items and links. The IDs, revisions and titles are only
labels, and no text of the project can become a part of its syntax.

Needs: impl, test

### Key Entities

- **Walk**: the items within reach in one direction, with the links between them.

## Success Criteria *(mandatory)*

### Outcomes Checked by Hand

- GitHub shows the diagram in Markdown.

## Assumptions

- A query decides nothing, so it exits with `0` when it found something.
- Paths in the output start at the root of the project. A given path starts in the working directory, or else in the root.
