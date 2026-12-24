# Feature Specification: Review of assertions

**Feature Branch**: `022-test-review`

**Created**: 2026-12-24

**Status**: Implemented

**Input**: User description: "Review test assertions against individual requirements in an independent Claude Code
session" (issue 56)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Find a test that checks the wrong outcome (Priority: P1)

A developer has a green trace and green tests. They want to know, for one requirement or a feature, whether the assertions
would notice if the promised behaviour were missing.

**Why this priority**: The trace proves a link and the test run proves a pass. Neither looks at the assertion.

**Independent Test**: Review a requirement about a lockout whose only test looks for an alert.

**Acceptance Scenarios**:

1. **Given** a lockout after the third invalid code and a passing test that only looks for an alert, **When** the
   requirement is reviewed, **Then** the missing checks before, during and after the lockout are named.
2. **Given** a second test that checks these moments through a helper, **When** the review is repeated, **Then** the
   evidence of both tests is credited, and the working tree is unchanged.

---

### User Story 2 - Review the tests of a pull request (Priority: P1)

A reviewer wants the same answer for everything that a branch touches, also if it changes only a test.

**Why this priority**: A weakened assertion leaves the requirement and the trace as they were.

**Independent Test**: Change only a test and its helper, and review the branch.

**Acceptance Scenarios**:

1. **Given** a branch that changes a test and no requirement, **When** it is reviewed, **Then** the requirement of the test
   is in the scope, and the changed helper is not lost.

---

### User Story 3 - Act on the findings (Priority: P2)

The convergence, or another controller, turns the findings into tasks, once each.

**Why this priority**: A report that nobody acts on changes nothing, and two lists of the same gap are noise.

**Independent Test**: Read what the skill for the convergence does with a report.

**Acceptance Scenarios**:

1. **Given** a gap that has an open task, **When** the convergence reads the report again, **Then** no second task is added.

### Edge Cases

- The helper with the assertion is in a package that is not installed.
- The requirement does not say what should happen.
- The test and the code agree with each other and contradict the requirement.
- The session that asks for the review wrote the tests itself, and cannot start another one.
- A changed file has no tag, and no linked test uses it.

## Requirements *(mandatory)*

### Functional Requirements

#### FR-001: A skill with three scopes

`req:test-review/fr-001#1`

`specknit init` MUST install the skill `/specknit-review-tests`. It reviews the tests of a feature, of single requirements,
or of what changed since a Git revision, and names what it left out and which links it could not resolve.

Needs: impl, test

#### FR-002: Changed tests

`req:test-review/fr-002#1`

A review since a revision MUST include the requirements of changed tests even if the requirements did not change. A changed
file without a tag, such as a helper, MUST be followed to the linked tests that use it, or named as unresolved.

Needs: test, req:impact/fr-003#*, req:impact/fr-005#*

#### FR-003: An independent reviewer

`req:test-review/fr-003#1`

The review MUST be done in a fresh context, which gets the scope and not the explanation of whoever wrote the code or the
tests. The reviewer derives the expected behaviour from the requirement and its scenarios before it opens production code.
If there is no such reviewer, the report MUST say so.

Needs: test

#### FR-004: Conditions

`req:test-review/fr-004#1`

The review MUST split each requirement into conditions that can be observed, and look for the precondition, the action and
the assertion of each one in all linked tests together, including the helpers, fixtures and mocks they use.

Needs: test

#### FR-005: Verdict on a condition

`req:test-review/fr-005#1`

A condition is covered, partial, missing, contradictory or inconclusive. The report MUST cite the requirement with its
revision and the places in the tests, explain the gap, and suggest the smallest useful check. An outcome that the
specification leaves open is a question and not a missing test. Code that cannot be read never counts as coverage.

Needs: test

#### FR-006: Assertions that prove nothing

`req:test-review/fr-006#1`

The review MUST look for assertions that cannot fail, assertions that can be skipped, failures that are swallowed, mocks in
the place of the behaviour under review, and checks of a message without the change of state that was promised.

Needs: test

#### FR-007: Advice, apart from results

`req:test-review/fr-007#1`

The review MUST NOT change a file or run the tests. It shows the results of the last test run and the human review in
**Reviewed** apart from its findings, and replaces neither. No command of specknit calls a model, and the verdicts of
`trace` and `verify` do not depend on the review.

Needs: test

#### FR-008: Findings become tasks once

`req:test-review/fr-008#1`

The skill for the convergence MUST use the findings of a review of the current state. A gap that an open task names is not
added again, an unspecified outcome is a question for the user, and an inconclusive condition is not a gap in the tests.

Needs: test

#### FR-009: Examples with known findings

`req:test-review/fr-009#1`

The repository MUST have a project for trying the skill, with the expected findings next to it. The expectation is itself
checked: if the behaviour of a missing condition is broken, the tests of the project still pass, and if that of a covered
one is broken, they fail.

Needs: test

### Key Entities

- **Condition**: something about a requirement that can be observed from outside, with the situation it holds in.
- **Finding**: the verdict on a condition, with its evidence.

## Success Criteria *(mandatory)*

### Outcomes Checked by Hand

- A fresh agent that follows the skill in the example project reports the expected findings, and the tree is unchanged.

## Assumptions

- The answer of a model differs in its words from run to run. So the expectation fixes the condition, the verdict and the
  place, not the text, and CI does not call a model.
- Whether a review is outdated is seen by the commit and the files that the report names.
