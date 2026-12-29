# Feature Specification: Code and test changed together

**Feature Branch**: `061-joint-change`

**Created**: 2026-12-29

**Status**: Implemented

**Input**: User description: "Show when code and its test changed together and the requirement did not" (issue 219)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - See that a test followed the code (Priority: P1)

An agent breaks the code and changes the expectation of the test to match. All tests pass and all links fit. The reviewer has to learn that both
sides changed while the requirement stayed the same, to look at exactly this test.

**Why this priority**: A passed test proves nothing if it was adapted to the mistake, and no other check notices it.

**Independent Test**: Let the code accept what the requirement refuses, invert the expectation, and ask for the impact since the base.

**Acceptance Scenarios**:

1. **Given** a requirement that amounts over 100 are rejected, **When** the code accepts all of them and the test expects that, **Then** the pair of
   requirement and test is named with both places.
2. **Given** the same requirement, **When** only the code or only the test changed, **Then** no pair is named.

---

### User Story 2 - Demand a review of such changes (Priority: P2)

A team wants that a person looks at each of these tests before the merge.

**Why this priority**: The information helps whoever reads it. A rule helps when nobody does.

**Independent Test**: Demand it in the policy, change code and test, and run the gate before and after a recorded review.

**Acceptance Scenarios**:

1. **Given** the rule and a joint change, **When** the gate runs, **Then** it fails until the review of the scenario is current.
2. **Given** no rule, **When** the gate runs, **Then** its verdict is the one of before.

### Edge Cases

- The expectation moves to a helper, or only a helper, a fixture or a snapshot changes.
- One test stands for two requirements, and only one of them changed or lost its tag.
- Code and tests are in the same file.
- Only comments or the position of the code changed.
- The revision is raised, and the text stays the same.
- The test is one that only a run can name, or it relies on something that cannot be resolved.
- There is no base, or it cannot be compared.

## Requirements *(mandatory)*

### Functional Requirements

#### FR-001: Pairs

`req:joint-change/fr-001#1`

Since a base, specknit MUST name each pair of a requirement and a linked test for which the text of the requirement is the same, its implementation
changed, and the test changed. A change that a person confirmed as editorial leaves the text the same. Each pair is judged on its own, whatever happened to
other requirements of the same test. A test is only a changed one if the base had one for the requirement. The number of assertions plays no part.

Needs: impl, test, req:review/fr-001#*, req:revision/fr-006#*

#### FR-002: Changed implementation

`req:joint-change/fr-002#1`

The implementation MUST count as changed if the declaration at one of its tags changed, if something else in the file of a tag changed, or if a file changed that
a binding names as implementation. Tests in the same file, comments and white space do not count where the language is understood. The output MUST say which of these it was.

Needs: impl, test, req:bindings/fr-002#*

#### FR-003: Changed test

`req:joint-change/fr-003#1`

The test MUST count as changed if its declaration changed, or something that it relies on as a review of a scenario sees it, such as a helper, a
fixture or a snapshot. The output MUST name what changed, with the way from the test. Code under test is no part of the test.

Needs: impl, test, req:review-inputs/fr-001#*, req:review-inputs/fr-002#*

#### FR-004: Other reasons

`req:joint-change/fr-004#1`

These MUST be reported next to the pairs, each with a code of its own: a tag that the requirement had in the base and has no more, a pair whose requirement has another text at the
same revision, a pair whose requirement has a new revision, and a scenario of a requirement that is gone or does not apply any more. A requirement that is new or gone has no
pairs.

Needs: impl, test, req:review/fr-005#*

#### FR-005: Unknown

`req:joint-change/fr-005#1`

If the implementation changed and it cannot be told whether the test did, this MUST be reported as unknown with the reason, and never as if nothing was found. The same holds
for a document that cannot be read, and for a base that is missing or cannot be compared.

Needs: impl, test

#### FR-006: Where it is shown

`req:joint-change/fr-006#1`

`specknit impact --base` and `specknit gate` with a base MUST show the same findings, as text and as JSON. Each has a stable code, the IDs, the paths, the
reason and the base. The text says that code and test changed together, and not that the test is weaker. By itself, a finding changes no verdict and no exit code.

Needs: impl, test, req:impact/fr-006#*, req:gate/fr-008#*

#### FR-007: Rule of the policy

`req:joint-change/fr-007#1`

With the rule `require_review_on_joint_change`, the gate MUST demand a current recorded review of the scenarios that name the test, for each pair, for each tag that is
gone, and for what is unknown. A new revision needs no review for this rule unless its text is the same as before. The rule is off in each level. Without a base that can be compared, a rule
that is demanded is an error in the profile `ci`, and the report says that nobody looked.

Needs: impl, test, req:policy/fr-002#*, req:scenario-review/fr-005#*

### Key Entities

- **Pair**: one requirement and one of its tests.
- **Joint change**: code and test changed, and the requirement did not. It is a reason to look, and no defect.

## Success Criteria *(mandatory)*

### Outcomes Checked by Hand

- The branch of this feature shows its own joint changes.

## Assumptions

- Code that the implementation calls in a file without a tag of the requirement is not seen. A binding or a tag adds it.
- Whether the new expectation is right is up to a person or `/specknit-review-tests`.
- A repair often changes both sides for a good reason, so the default is information.
