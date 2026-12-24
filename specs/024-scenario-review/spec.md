# Feature Specification: Detect stale reviews of scenarios

**Feature Branch**: `024-scenario-review`

**Created**: 2026-12-24

**Status**: Implemented

**Input**: User description: "Detect stale human scenario reviews when requirements, scenarios or tests change" (issue 58)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Notice that a reviewed test was weakened (Priority: P1)

A reviewer read a test and confirmed that it checks an outcome. Later someone replaces its assertion with a weaker one, and
the test still passes. The reviewer wants to see that the confirmation was about another test.

**Why this priority**: Until now, the word "yes" in the table stayed there, and hid that one test stands for two outcomes.

**Independent Test**: Record a review, weaken the assertion, run the tests, and run `specknit scenarios`.

**Acceptance Scenarios**:

1. **Given** a current review of a test that expects the balance `$100`, **When** another test in the same file changes,
   **Then** the review is still current.
2. **Given** the same review, **When** the assertion only expects that the balance is visible, and the test passes, **Then**
   the test is shown as passed, the review as stale, and the changed test is named.
3. **Given** that this test also stands for a second outcome and the project asks for current reviews, **When** the review
   is stale, **Then** the scenario is unclear again.
4. **Given** a stale review, **When** the tests pass again, **Then** it stays stale until a person renews it.

---

### User Story 2 - Record what was reviewed (Priority: P1)

A reviewer selects one scenario, sees the requirement and the tests in full, and confirms on the terminal.

**Why this priority**: Without a record there is nothing to compare with.

**Independent Test**: Run `specknit scenarios approve` in a terminal, and look at the preview and `reviews.json`.

**Acceptance Scenarios**:

1. **Given** two scenarios with the same name, **When** the reviewer names it, **Then** nothing is recorded, and the message
   says how to tell them apart.
2. **Given** an agent without a terminal, **When** it runs the command, **Then** nothing is recorded.

### Edge Cases

- Rows of the table or tests in a file change places.
- The text of a requirement changes, but not its revision.
- A test is removed, moved, or replaced in the table.
- The test cannot be found from its tag, for example because a table of values generates it, or its body is a function that
  is declared elsewhere.
- Two scenarios have the same name or ID, or a scenario with a review is gone.
- The table says "yes" from the time before this feature.
- A file changes while the reviewer reads the preview.

## Requirements *(mandatory)*

### Functional Requirements

#### FR-001: Only a person records a review

`req:scenario-review/fr-001#1`

Only `specknit scenarios approve --scenario NAME` MUST record a review. It shows the outcome, the requirement with its
revision and text, the linked tests with their source and state, and what changed since an earlier review. Then it asks for
confirmation on the terminal, and has no other way to get it. What was shown is what is recorded. With `--preview` it shows
the same and records nothing. No other command changes a review.

Needs: impl, test

#### FR-002: Select a scenario

`req:scenario-review/fr-002#1`

A scenario MUST be selected by its exact name, or by the ID in an optional column `ID`. A selection that fits no scenario or
several MUST be refused, and the lines named. A table without that column stays valid.

Needs: impl, test, req:scenarios/fr-002#*

#### FR-003: What a review is about

`req:scenario-review/fr-003#2`

A review MUST hold the ID and revision of the requirement and a fingerprint of its title and text, the name, kind, applicability, contract and
projects of the scenario, and for each test its ID, file, name and a fingerprint of its source, and what the tests
rely on (`req:review-inputs/fr-007`). It does not hold the column
Reviewed, line numbers, or results. White space does not count in a text, and neither white space nor comments count in the
source of a test.

Needs: impl, test

#### FR-004: The source of one test

`req:scenario-review/fr-004#1`

The source of a test MUST be the declaration at its tag and nothing around it. If it cannot be determined, or if the
declaration does not contain the body of the test, there MUST be a reason instead of a guess. Such a scenario cannot be
approved.

Needs: impl, test, req:runners/fr-005#*

#### FR-005: State of a review

`req:scenario-review/fr-005#1`

As soon as a feature has records or the project asks for them, `specknit scenarios` MUST show for each scenario that applies
or has a record whether its review is current, stale, missing or unverifiable, as text and as JSON, next to the test results
and apart from them. A stale review names each input that changed and its place, and an unverifiable one the reason. Records
that fit no scenario are listed. The state does not depend on results, and does not change the exit code.

Needs: impl, test

#### FR-006: Ask for current reviews

`req:scenario-review/fr-006#1`

If `scenarios.require_current_review` is `true` in `specknit.toml`, only a current review MUST count as the review of a test
that stands for several outcomes. The setting is the same for all profiles. By default the column Reviewed counts, and
without records the output is as before. A "yes" in that column is shown and never becomes a record.

Needs: impl, test, req:scenarios/fr-004#*

#### FR-007: Signed reviews

`req:scenario-review/fr-007#1`

If a rule of the approvals protects `reviews.json`, a review MUST be unverifiable as long as the file is not approved. Signing
it uses `specknit approve`, which the message after a new review names.

Needs: impl, test, req:approval/fr-005#*

#### FR-008: Skills

`req:scenario-review/fr-008#1`

The skills that deal with scenarios MUST say that an agent may read the state of a review and use the preview, but never
record a review, and never change `reviews.json` or the setting.

Needs: test

#### FR-009: The file

`req:scenario-review/fr-009#2`

The reviews of a feature MUST be stored in its `reviews.json`, with a version, paths from the root of the project and an order
that does not depend on the table. A file that cannot be read, has an unknown version, or has two reviews of the same scenario
is an error that names it.

Needs: impl, test

### Key Entities

- **Review**: the statement of a person that the tests check the outcome, bound to what the person saw.
- **Fingerprint**: a hash of the normalized text. It says whether something changed, not who confirmed it.

## Success Criteria *(mandatory)*

### Outcomes Checked by Hand

- A reviewer finds out from the output which test to read again, and what it was before from Git.

## Assumptions

- What is outside of the declaration, such as hooks and helpers, and the content of the contract are inputs of the review
  (`specs/032-review-inputs`).
- Whoever can write `reviews.json` can claim a review. Only a signature shows who made it.
- Only tests of the supported runners can be reviewed, because others cannot be found from their tags.
