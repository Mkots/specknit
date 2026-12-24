# Feature Specification: Find the specification for a change

**Feature Branch**: `025-discover`

**Created**: 2026-12-24

**Status**: Implemented

**Input**: User description: "Route changes and untraced files to existing specifications with /specknit-discover" (issue 53)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Where does this belong? (Priority: P1)

A developer wants to add sign-in with Google and does not know whether that extends the authentication, the registration,
both or neither.

**Why this priority**: The wrong specification is found late, and a second one for the same behaviour contradicts the first.

**Independent Test**: Ask about a change in a project with two features that sound alike.

**Acceptance Scenarios**:

1. **Given** a request for existing accounts only, **When** it is compared with the specifications, **Then** the requirement
   about sessions is cited, and the answer says why creating accounts is out of scope.
2. **Given** a request that does not say what happens to a new user, **When** it is compared, **Then** that question comes
   before any proposal to change the registration.

---

### User Story 2 - What is this file for? (Priority: P2)

A developer has a file, or a whole branch, that leads to no requirement and wants to know which one it should have.

**Why this priority**: It needs the list of these files, which exists already.

**Independent Test**: Ask about a directory with an untagged, a mistagged, a linked and an unrelated file.

**Acceptance Scenarios**:

1. **Given** these four files, **When** the directory is examined, **Then** they are told apart, and the unrelated one gets no
   requirement.

### Edge Cases

- No feature is active, or there are no specifications at all.
- A changed file was deleted, is ignored, or cannot be read by flashtrace.
- Two requirements fit, and they contradict each other.
- Only the directory suggests a requirement.

## Requirements *(mandatory)*

### Functional Requirements

#### FR-001: What to start from

`req:discover/fr-001#1`

`specknit init` MUST install a skill that takes a description of a change, paths, or a Git base, and finds the specifications
it belongs to. It works without an active feature and without tasks, and does not change which feature is active.

Needs: impl, test

#### FR-002: Evidence for files

`req:discover/fr-002#1`

For paths and a base, the skill MUST take the state of each file from the commands of specknit, and tell apart files without a
tag, files whose tags fit no requirement, linked files, and those that were left out. This includes changed files that had no
link before the change.

Needs: impl, test, req:untraced/fr-001#*, req:untraced/fr-003#*, req:query/fr-003#*, req:review/fr-001#*

#### FR-003: Recommendation

`req:discover/fr-003#1`

The skill MUST compare the intended behaviour with the text of the requirements and contracts, and recommend one outcome with
its reason: reuse a requirement, revise one, add one to a feature, split the work, propose a new feature, link nothing, or
leave it open. It cites the feature, the ID with its revision and the place of each candidate, keeps confirmed links apart
from inferred ones, and names contradictions and questions that would change the answer. A shared directory is not enough.

Needs: impl, test

#### FR-004: Advice only

`req:discover/fr-004#1`

The skill MUST NOT write specifications, tags, tasks or ignore rules, and names the next step instead. The skill that compares
the code with the documents refers to it for files that could belong to several features.

Needs: impl, test

### Key Entities

- **Confirmed link**: a tag that fits a requirement.
- **Inferred match**: the text of a requirement describes the behaviour, and no tag says so.

## Success Criteria *(mandatory)*

### Outcomes Checked by Hand

- For the requests in `tests/fixtures/discover/cases.md`, the skill gives the expected answers.

## Assumptions

- Writing a specification for existing code is another task.
