# Feature Specification: Old tests on new code

**Feature Branch**: `065-replay`

**Created**: 2027-01-02

**Status**: Implemented

**Input**: User description: "Evaluate old tests on new code from a report of CI" (issue 222)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Learn whether the behaviour changed (Priority: P1)

Code and its test changed together while the requirement did not. The reviewer knows where to look, but not whether the behaviour is another one. The test
as it was before, run on the code as it is now, can tell.

**Why this priority**: It turns a place to look at into an answer, and a repair without a change of behaviour needs no attention any more.

**Independent Test**: Break the code, change the expectation to match, run the three combinations, and ask for the evaluation.

**Acceptance Scenarios**:

1. **Given** code that accepts what the requirement refuses and a test that expects that, **When** the old test fails on the new code, **Then** the pair needs
   attention.
2. **Given** a refactoring of the code and of the test, **When** the old test passes on the new code, **Then** no difference is reported.

---

### User Story 2 - Let CI run the tests (Priority: P1)

A maintainer adds a job that asks what to run, runs it in checkouts of its own, and hands the reports back.

**Why this priority**: Without a plan nobody knows which files belong to the old test, and without a check a report of other code could pass for an answer.

**Independent Test**: Follow the plan in three checkouts, and evaluate the reports. Repeat it with a report of another commit.

**Acceptance Scenarios**:

1. **Given** a change with a pair, **When** the plan is asked for, **Then** it names both commits, the tests, and each file to bring back from the base.
2. **Given** reports of which one is about another commit, **When** they are evaluated, **Then** there is no evaluation, and the reason is named.

### Edge Cases

- The test failed on the base already, or passes only when it is repeated.
- The old test needs something that the new code does not offer any more.
- A helper of the test changed, or is used by the code as well.
- The test moved to another file, is in the file of the code, or is run by something else than Vitest.
- One test stands for two requirements, and only one of them was withdrawn or has a new revision.
- A combination has no report, one of a part of the files, or one that was interrupted.
- Nothing changed together.

## Requirements *(mandatory)*

### Functional Requirements

#### FR-001: Plan

`req:replay/fr-001#1`

Since a base, specknit MUST name the pairs of requirement and test that changed together and can be evaluated, the commits of the base and of the head, the files with the tests,
and every file to bring back from the base for the old tests, helpers and fixtures included, with the ID of its content. It MUST refuse a working tree with changes that are in no commit.

Needs: impl, test, req:joint-change/fr-001#*, req:review-inputs/fr-001#*

#### FR-002: Pairs without a plan

`req:replay/fr-002#1`

A pair whose old test cannot run on the new code in a way that means something MUST be listed as inconclusive with the reason, and never left out silently. This holds if the test moved to another
file, is no test of Vitest, lost its tag, needs a file that is also part of the code, or imports a name that the new code does not offer any more.

Needs: impl, test, req:joint-change/fr-005#*

#### FR-003: Reports that belong to the question

`req:replay/fr-003#1`

specknit MUST refuse reports, with the reason, if one of the three combinations is missing or incomplete, or if a run tested another commit or other contents of files than the plan
says. Which version of each helper was used MUST follow from the reports. They are only read as data.

Needs: impl, test, req:fingerprint/fr-002#*, req:reporters/fr-010#*

#### FR-004: Answer for each pair

`req:replay/fr-004#1`

For each pair of a requirement and a test, specknit MUST say: needs attention, if the old test passed on the old code, the new test passed on the new code, and the old test failed on the new
code; no difference found, if all three passed. Each pair is judged on its own, whatever happened to other requirements of the same test.

Needs: impl, test

#### FR-005: Inconclusive

`req:replay/fr-005#1`

Every other result MUST be inconclusive with the reason: a control that failed, a test that passed only when it was repeated, was skipped or has no result, and a file that could not be loaded.

Needs: impl, test

#### FR-006: New revision

`req:replay/fr-006#1`

If the old test fails on the new code and the requirement has a new revision with another text, the answer MUST say so instead of asking for attention.

Needs: impl, test, req:revision/fr-006#*

#### FR-007: Only information

`req:replay/fr-007#1`

specknit MUST start no test and change no file of the project for this, and an answer MUST change neither the exit code nor the verdict of the gate. Plan and answer are available as text and as JSON with a version.

Needs: impl, test

### Key Entities

- **Combination**: old or new tests on old or new code. Three of them are run.
- **Control**: a combination with a known answer. Without it, the third one proves nothing.

## Success Criteria *(mandatory)*

### Outcomes Checked by Hand

- CI runs the plan for real in a copy of the example, for broken code and for a refactoring.
- The pull requests of this repository get an answer for the npm packages.

## Assumptions

- "No difference found" says nothing about what the old test did not check.
- A file that the test uses and nothing links to the code counts as a part of the test.
- Dependencies, settings of the runner that no test relies on, and everything else are those of the head.
- Other runners, moved tests and tests in a browser can follow when the cost and the false alarms are known.
