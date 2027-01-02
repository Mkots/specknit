# Feature Specification: Execution evidence for Rust tests

**Feature Branch**: `013-execution`

**Created**: 2026-12-23

**Status**: Implemented

**Input**: User description: "Show whether each nextest test executed its linked Rust implementation" (issue 41)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - See whether a test reached the code (Priority: P1)

A tagged test can pass although it returns early, while another test runs the implementation. The coverage of the whole
suite hides that. A reviewer wants to see, for each test and requirement, whether this test ran the linked code.

**Why this priority**: It is the purpose of the feature.

**Independent Test**: Let two passing tests link to one requirement, of which only one calls the tagged function.

**Acceptance Scenarios**:

1. **Given** a test that starts the program, **When** the program runs the tagged function, **Then** the test has a hit.
2. **Given** two tests of one requirement, **When** only one calls the function, **Then** there are one hit and one miss,
   even if all tests together cover every line.
3. **Given** a test whose failed attempt ran the function, **When** its passing retry skips it, **Then** it has no hit.

---

### User Story 2 - Hold a minimum in CI (Priority: P2)

A team that has closed most gaps wants CI to fail when the share of hits falls.

**Why this priority**: The report is useful without it.

**Independent Test**: Verify a project with one hit and one miss with the minimum 50 and the minimum 51.

**Acceptance Scenarios**:

1. **Given** no minimum, **When** there are gaps, **Then** they are shown and the verdict stays as it was.
2. **Given** 50% hits, **When** the minimum is 50, **Then** `verify` passes, and with 51 it fails.
3. **Given** a miss, **When** its evidence is deleted, **Then** the share of hits does not rise.

### Edge Cases

- Two test binaries contain a test with the same name.
- The evidence is of an earlier run, or was collected for some of the tests only.
- A tag is in front of a constant or a macro, or inside a function.
- A function is not compiled on this platform, or is a `const fn` that ran at compile time.
- A test function is defined in the body of the tagged function.

## Requirements *(mandatory)*

### Functional Requirements

#### FR-001: Off by default

`req:execution/fr-001#1`

`specknit verify` MUST look for execution evidence only if a directory with it is configured or given as an option.
Otherwise, output, JSON and exit codes MUST be as without the feature, and no other tool is needed.

Needs: impl, test

#### FR-002: The function behind a tag

`req:execution/fr-002#1`

An `impl` tag MUST be linked to the Rust function or method that immediately follows it. Only comments and attributes may
be between them. For any other tag, the target is unknown and the report says why.

Needs: impl, test

#### FR-003: Only the passing attempt counts

`req:execution/fr-003#1`

A test MUST be compared with the coverage of the attempt that made it pass, by run, test binary, test name and number of
the attempt. Evidence of another run, another test or a failed attempt MUST NOT count. If the attempt cannot be
determined, the result is unknown.

Needs: impl, test

#### FR-004: Hit, miss or unknown

`req:execution/fr-004#1`

For each distinct test and requirement revision, the result MUST be a hit if the body of at least one linked function was
executed, a miss if all linked functions were measured and none was executed, and unknown otherwise. A tag in front of a
module stands for each of its tests.

Needs: impl, impl:execution/fr-004-pairs, test

#### FR-005: Every target is shown

`req:execution/fr-005#1`

`specknit verify` MUST show each pair of a test and a requirement with all linked targets, as text, in `--json` and in the
HTML report, and give the reason for each unknown result.

Needs: impl, test

#### FR-006: A minimum on request

`req:execution/fr-006#1`

Without a minimum, evidence MUST NOT change the verdict. With one, `specknit verify` MUST exit with `1` if the share of
hits is lower. Misses and unknown results count in the denominator, also those of tests that did not pass. The exact share
is compared, not a rounded one. Without any pair there is no share, and a minimum is not met.

Needs: impl, impl:execution/fr-006-share, test

#### FR-007: Unusable evidence

`req:execution/fr-007#1`

If the directory is missing, or evidence in it that is needed cannot be read, `specknit verify` MUST exit with `2`. The
same goes for a minimum without a directory or outside of 0 to 100.

Needs: impl, test

#### FR-008: Only the files that matter

`req:execution/fr-008#1`

`specknit coverage-files` MUST list each attempt of a run that verifies a requirement, with the Rust files that have the
linked code, and an attempt without such files as well. Evidence with only these attempts and files MUST give the same
result as the complete one. Reports of other test runners may be missing. If no usable report has such an attempt, the command
MUST exit with `2` and say why.

Needs: impl, test

### Key Entities

- **Pair**: a test and a requirement revision that it is linked to.
- **Target**: a function with an `impl` tag for the requirement.
- **Attempt**: one execution of a test, with its child processes.

## Success Criteria *(mandatory)*

### Outcomes Checked by Hand

- In CI, `results_older_than_the_code_are_refused` has a hit in `refuse_outdated`, which runs in a child process.

## Assumptions

- A hit says that code ran, not that the test checks what it does. That stays the work of a reviewer.
- Collecting is external. `scripts/evidence/` is a recipe, and specknit only reads what it leaves.
- Only Rust tests of cargo-nextest count. Tags of tests in other languages are left out of the pairs.
- A process that is killed or replaces itself with another program writes no profile. Code that only it ran is a miss.
- Other runners, thresholds for lines and branches, and an analysis of assertions are out of scope.
