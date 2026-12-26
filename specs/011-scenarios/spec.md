# Feature Specification: Acceptance scenarios for the web

**Feature Branch**: `011-scenarios`

**Created**: 2026-12-23

**Status**: Implemented

**Input**: User description: "Make web acceptance scenarios reviewable" (issue 35, part of issue 29)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - See which outcomes have evidence (Priority: P2)

An agent delivers a checkout. The reviewer wants to see for each outcome that a visitor can meet, such as a declined
card or a small screen, which tests in which package show it and whether they passed.

**Why this priority**: The trace works for requirements, and one requirement can have several outcomes.

**Independent Test**: Describe a checkout with two outcomes, test one of them, and run `specknit scenarios`.

**Acceptance Scenarios**:

1. **Given** an accepted and a declined payment and a test for the first only, **When** the reviewer runs
   `specknit scenarios`, **Then** the declined payment is open.
2. **Given** a scenario that asks for the project `phone`, **When** there is a result for the desktop only, **Then** the
   missing result is named.
3. **Given** a scenario that asks for `desktop` only, **When** its test passed there and was skipped on `phone`,
   **Then** the scenario has passed.
4. **Given** a passed test, **When** nobody has read it, **Then** the scenario is shown as passed and not reviewed.

---

### User Story 2 - Think of the outcomes that are easy to forget (Priority: P2)

While planning, the author gets a list of kinds of outcomes and decides which of them matter.

**Why this priority**: What nobody wrote down cannot be missing in a report.

**Independent Test**: Create the document and read the kinds in it.

**Acceptance Scenarios**:

1. **Given** a feature with a spec, **When** the author runs `specknit scenarios setup`, **Then** there is a document
   with a line for each kind, all undecided.

### Edge Cases

- One test is named for two outcomes. It may check only one of them, so the link is unclear until a person confirms it.
- The table names a test that the requirement does not need. The trace would not miss it, so the link is unclear.
- The feature has no `scenarios.md`. The command says how to create it. No other command needs it.

## Requirements *(mandatory)*

### Functional Requirements

#### FR-001: Document from a template

`req:scenarios/fr-001#1`

`specknit scenarios setup` MUST create `scenarios.md` in a feature that has a spec, and keep an existing one. Its table
has undecided lines for success, empty and loading states, validation, authorization, keyboard and mobile. The document
adds no items and no syntax for flashtrace.

Needs: impl, test

#### FR-002: The table

`req:scenarios/fr-002#1`

`specknit scenarios` MUST read the table by the names of its columns. A missing document, a missing column or a line
with another number of cells is an error that names the place.

Needs: impl, test

#### FR-003: One view of an outcome

`req:scenarios/fr-003#1`

For each scenario the view MUST give the requirement, the contract, the implementation and the tests, whichever package
holds them. It lists the requirements of the feature that no scenario names.

Needs: impl, test

#### FR-004: Evidence

`req:scenarios/fr-004#3`

A scenario that applies has passed only if every test it names exists for the current revision and passed in a current
run, by the rules of `verify` and with the results that count for the scenario. Otherwise it is open. It is unclear if
its requirement or contract does not exist, if the requirement does not need the test, or if a test also stands for
another scenario with the same projects and no review counts. The column Reviewed counts, unless the project asks for
current reviews. The view MUST give the reasons, and name the projects in which a test did not pass.

Needs: impl, test

#### FR-005: Projects

`req:scenarios/fr-005#3`

If a scenario names projects of a runner, each of them MUST have a passed result for one of its tests, and only results
in these projects count. A result of a runner without projects always counts, and so does every result if the scenario
names no project. A project without a result is named, and a test without a result that counts has none. A scenario that names no project
inherits those that the settings demand for its tests. If it leaves out one of them without a reason in the column Reason, it is
unclear.

If a scenario names projects of a runner, each of them MUST have a passed result for one of its tests, and only results
in these projects count. A result of a runner without projects always counts, and so does every result if the scenario
names no project. A project without a result is named, and a test without a result that counts has none.

A scenario that names no project inherits those that the settings demand for its tests. If it leaves out one of them
without a reason in the column Reason, it is unclear.

Needs: impl, test, test:scenarios/fr-005-inherited

#### FR-006: Passed is not reviewed

`req:scenarios/fr-006#1`

The view MUST show apart whether the tests passed and whether the document says that a person reviewed them. Neither
replaces the other. The exit code is `1` if a scenario that applies has not passed or is undecided. A missing review does
not change it.

Needs: impl, test

#### FR-007: Skills

`req:scenarios/fr-007#1`

The skill for planning MUST offer the document for features with a web interface. The skill for convergence MUST use the
view and MAY suggest missing scenarios as tasks. Neither may confirm a review.

Needs: test

### Key Entities

- **Scenario**: an outcome that a visitor can see.
- **Review**: the statement of a person that the tests check the outcome.

## Success Criteria *(mandatory)*

### Outcomes Checked by Hand

- From the output alone a reader can name the outcome without a test and the file to open.

## Assumptions

- The author decides which kinds apply. specknit does not guess them.
- The column Reviewed does not say whether a review is older than the last change. That is what `024-scenario-review` adds.
