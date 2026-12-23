# Feature Specification: Dependencies between requirements

**Feature Branch**: `014-dependencies`

**Created**: 2026-12-23

**Status**: Implemented

**Input**: User description: "Track cross-feature requirement dependencies with wildcard and pinned Needs references" (issue 45)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - State what a requirement relies on (Priority: P1)

Permissions rely on authentication. The author writes that into the `Needs:` line of the permission, in the format of flashtrace.

**Why this priority**: Nothing else can be answered without it.

**Independent Test**: Let one requirement need another with `#*` and with `#2`, and run `specknit trace` and `flashtrace`.

**Acceptance Scenarios**:

1. **Given** authentication at revision 2, **When** one requirement needs it at any revision and another one at revision 2,
   **Then** both references match.
2. **Given** that authentication and its evidence are raised to revision 3, **When** the project is traced, **Then** the
   first reference matches, and the second one is uncovered with the requested and the available revision.
3. **Given** that authentication is removed, **When** the project is traced, **Then** both references are broken.

---

### User Story 2 - Follow it through the design (Priority: P2)

The permission forwards its obligations to a design item. The reference belongs there now, and a reader wants to see the
way from the requirement to authentication.

**Why this priority**: flashtrace ignores the needs of a requirement that is forwarded.

**Independent Test**: Forward the consumer to a design item with the reference.

**Acceptance Scenarios**:

1. **Given** a consumer that is forwarded, **When** its dependencies are shown, **Then** they are those of the design item,
   with the forwarding.

### Edge Cases

- Requirements that need each other.
- A reference without a revision, which takes over the revision of the consumer.
- A dependency that exists at the requested revision and lacks a test.
- A design item without a feature, which several requirements share.
- A forwarding for an older revision, which has no effect.

## Requirements *(mandatory)*

### Functional Requirements

#### FR-001: What a dependency is

`req:dependencies/fr-001#1`

A need for another requirement, or for a design item of another feature, MUST count as a dependency. The code, the tests
and the design items that a requirement needs for itself are its own. Commands that show the code and tests of a
requirement MUST NOT mix in those of its dependencies.

Needs: impl, test

#### FR-002: No syntax of its own

`req:dependencies/fr-002#1`

Dependencies MUST come from the references and forwardings that flashtrace reads, without another keyword, a
declaration in the other direction or a stored copy. The output and the exit code of `specknit trace` stay those of
flashtrace.

Needs: impl, test

#### FR-003: Requested and available revision

`req:dependencies/fr-003#1`

For each reference specknit MUST show what was requested, with the file and line, and what became of it: the item that
matches, another revision with those that exist, or nothing. If the item matches and its own coverage is incomplete, both
MUST be visible.

Needs: impl, test

#### FR-004: Forwarding

`req:dependencies/fr-004#1`

The rules of flashtrace for forwarding MUST apply: with an effective one, the dependencies are those of the design item
and the needs of the requirement do not count. Without one, they are its own. The way through the design MUST be shown.

Needs: impl, test

#### FR-005: Both directions

`req:dependencies/fr-005#1`

Dependencies MUST be available from the consumer and from the requirement that it relies on. References always read in
the direction in which they are written.

Needs: impl, test

#### FR-006: Which form to use

`req:dependencies/fr-006#1`

The skills for the specification, its clarification and the plan MUST teach when to rely on any revision and when on a
specific one, that a reference without a revision takes over that of the consumer, and that other valid references stay
as they are. They MUST NOT let an agent change the revision in a reference only to make a defect go away.

Needs: impl, test

### Key Entities

- **Consumer**: the requirement or design item that states the reference.
- **Dependency**: a reference to a requirement, or to the design of another feature.
- **Pin**: a reference with a specific revision.

## Success Criteria *(mandatory)*

### Outcomes Checked by Hand

- The author finds both forms in the README and can copy them.

## Assumptions

- An approval is about the text of a document and has nothing to do with a pin.
- Only the first part of a group names the feature.
