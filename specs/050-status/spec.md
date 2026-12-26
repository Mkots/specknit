# Feature Specification: Where the project stands

**Feature Branch**: `050-status`

**Created**: 2026-12-26

**Status**: Implemented

**Input**: User description: "Add `specknit status` and `specknit explain`" (issue 117)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - See where the project stands (Priority: P1)

A developer opens a project that uses specknit and wants to know how far it is and what to do next, without knowing which of the
commands to start with.

**Why this priority**: Today one has to know eight commands to put the answer together.

**Independent Test**: Break one thing of each kind in a project and run `specknit status`.

**Acceptance Scenarios**:

1. **Given** a requirement without code and another with a failed test, **When** the developer runs `specknit status`, **Then** both
   problems are counted, each with a command that shows its details, and the exit code is `0`.
2. **Given** a project whose tests did not run, **When** they run it, **Then** the number of verified requirements is unknown and not zero.
3. **Given** a requirement whose text changed at the same revision, **When** they run it, **Then** this is counted, although the trace is green.

---

### User Story 2 - Understand one requirement (Priority: P1)

The gate complains about a requirement, or somebody doubts that it is really checked. The developer wants to see everything about it in
one place.

**Why this priority**: A state without its reason sends people through the other commands again.

**Independent Test**: Explain a requirement whose test failed and whose review is current.

**Acceptance Scenarios**:

1. **Given** a requirement with a failed test, **When** the developer explains it, **Then** the place of the test and its message are shown.
2. **Given** a requirement that passes every check, **When** they explain it, **Then** each check names what it relies on.

### Edge Cases

- The directory was never initialized, or there is no requirement yet.
- There is no Git repository, or the default base does not exist in it.
- The settings or the documents cannot be read.
- One ID is defined twice, or at two revisions.
- A requirement belongs to no feature.

## Requirements *(mandatory)*

### Functional Requirements

#### FR-001: The numbers of the project

`req:status/fr-001#1`

`specknit status` MUST show how many requirements there are, how many are implemented, how many are verified by their tests, and how
many have a current review. The numbers MUST be those of `specknit gate` and `specknit matrix` for the same project and profile. A
requirement that needs no code or no test is counted apart.

Needs: impl, test, req:gate/fr-011#*, req:matrix/fr-002#*

#### FR-002: Unknown is not zero

`req:status/fr-002#1`

If no result can be used, the number of verified requirements MUST be shown as unknown. If that is so for some requirements, their number
MUST be shown.

Needs: impl, test

#### FR-003: Problems

`req:status/fr-003#1`

Every finding of the gate MUST belong to a problem. Missing and outdated links are counted by the gap that the matrix has for the
requirement, such as a missing implementation. Each problem has its number and a command that shows its details, with the profile in use.

Needs: impl, test, req:gate/fr-008#*, req:matrix/fr-003#*

#### FR-004: Changed text at the same revision

`req:status/fr-004#1`

Requirements whose text changed at the same revision since `--base`, by default `origin/main`, MUST be counted as `specknit review` counts
them. If the default base cannot be compared with, the output MUST say so and show the rest. A base that the user names and that does not
exist is an error.

Needs: impl, test, req:review/fr-004#*

#### FR-005: Next steps

`req:status/fr-005#1`

The status MUST end with the next steps: the commands for the problems, errors first, or what comes next if there is no problem, no
requirement or no `.specify/` yet. If results are missing or outdated, running the tests is one of the steps.

Needs: impl, test

#### FR-006: Information, no verdict

`req:status/fr-006#1`

`status` and `explain` MUST only read, exit with `0` whatever they find, and with `2` if they cannot say anything about the
requirements. Both have a text for people and a JSON with a version. `status` is the first command in the help.

Needs: impl, test

#### FR-007: One requirement

`req:status/fr-007#1`

`specknit explain <ID>` MUST show the text of one requirement, its design, code, tests, dependencies and decisions as `specknit query`
does, the state of each check as the gate does, and how it changed since the base. The ID may leave out its kind and its revision. An
ID that fits nothing, a design item, or several revisions is an error that says what to name instead.

Needs: impl, test, req:query/fr-001#*, req:query/fr-002#*, req:gate/fr-011#*

#### FR-008: A reason for every state

`req:status/fr-008#1`

For each check, `explain` MUST name at least one reason, also for a state that is good, that does not apply or that nobody asked for. A
reason has a file, and the line if it is about one.

Needs: impl, test

#### FR-009: The policy

`req:status/fr-009#1`

`status` MUST show how many things the policy only warns about, apart from the problems. `explain` MUST name the exemptions of the
requirement with their reasons, and the warnings about it, as reasons of the check that they belong to.

Needs: impl, test, req:policy/fr-005#*, req:policy/fr-006#*

## Success Criteria *(mandatory)*

### Outcomes Checked by Hand

- Somebody who does not know the other commands can say what to do next from the text of `status`.

## Assumptions

- `gate` stays the check for CI. `status` never fails because of a problem.
- `query`, `context --brief` and `matrix` stay as they are. `query` answers for many requirements and follows links, `explain` says why one
  requirement has its state.
