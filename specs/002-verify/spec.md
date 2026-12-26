# Feature Specification: Verify

**Feature Branch**: `002-verify`

**Created**: 2026-12-22

**Status**: Implemented

**Input**: User description: "Adapters that let the results of a test run influence the trace. The first one is for
Rust tests, tried on specknit's own tests."

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Know that the tagged tests pass (Priority: P1)

The trace proves that a test exists for each requirement, but not that it passes. After a test run, a developer wants
one command that tells whether every requirement is backed by a test that passed in this run.

**Why this priority**: It closes the gap between "there is a test" and "it works".

**Independent Test**: Run the tests of a small Rust project, break one test, and compare the results of the command.

**Acceptance Scenarios**:

1. **Given** a clean trace and a run in which all tests passed, **When** the developer verifies the project, **Then**
   the result is clean.
2. **Given** a run in which a tagged test failed, **When** the developer verifies the project, **Then** the command
   names the tag, the requirement and the failed test, and exits with `1`, while the trace is still clean.
3. **Given** a run that was limited to a few tests, **When** the developer verifies the project, **Then** the tagged
   tests that did not run are reported.
4. **Given** source code that was changed after the run, **When** the developer verifies the project, **Then** the
   command refuses and asks for a new run.

---

### User Story 2 - Several tests for one requirement (Priority: P2)

flashtrace allows a test tag only once, but a requirement is often checked by several tests. The developer puts them
into one module and tags the module.

**Why this priority**: Without it, only one of the tests counts. The first story works without it.

**Independent Test**: Tag a module with two tests and let one of them fail.

**Acceptance Scenarios**:

1. **Given** a tagged module with two tests, **When** one of them fails or did not run, **Then** the requirement is not
   verified, and the test is named.

### Edge Cases

- The same test name exists in two test binaries, or a shared module is compiled into several of them.
- A parameterized test appears in the results as several cases below the name of its function.
- A tag is followed by something that is not a test, or sits in a file that no test binary contains.
- A tag sits in a test written in a language without an adapter.
- The file with the results is missing or is not a report.

## Requirements *(mandatory)*

### Functional Requirements

#### FR-001: Failing tests count as defects

`req:verify/fr-001#1`

`specknit verify` MUST report every test tag whose tests did not all pass in the given run, with the requirement that
needs it and the tests concerned. A test that failed, was skipped or did not run is not a passed test.

Needs: impl, test

#### FR-002: The trace still counts

`req:verify/fr-002#1`

`specknit verify` MUST NOT be clean while `specknit trace` reports defects, and MUST state how many there are. The
report of `specknit trace` itself does not depend on test results.

Needs: impl, test

#### FR-003: The right Rust test

`req:verify/fr-003#1`

A tag in Rust code MUST be linked to the test function that contains it or follows it, by test binary and module path,
so that a test with the same name elsewhere has no influence.

Needs: impl, test

#### FR-004: Tagged modules

`req:verify/fr-004#1`

A tag in front of a Rust module MUST stand for all tests in the module, including those in other files. Each of them
has to pass.

Needs: impl, test

#### FR-005: Tags without a result

`req:verify/fr-005#1`

`specknit verify` MUST report a test tag that it cannot link to a test, and say why.

Needs: impl, test

#### FR-006: Outdated results

`req:verify/fr-006#2`

`specknit verify` MUST refuse results of a run that tested another content of a source file of the project, and name the file. If
the run does not say what it tested, results that are older than a source file are refused.

Needs: impl, test

#### FR-007: Flaky tests

`req:verify/fr-007#2`

`specknit verify` MUST name a test that passed only after it was repeated as flaky. It counts as passed unless the settings say
otherwise.

Needs: impl, test

#### FR-008: Unusable results

`req:verify/fr-008#1`

When the results are missing or cannot be read, `specknit verify` MUST exit with `2` and say how to produce them.

Needs: impl, test

#### FR-009: Unknown age

`req:verify/fr-009#2`

When `specknit verify` cannot find out whether a source file is what the results are about, it MUST exit with `2` and name
the file and the reason. A file that a project need not have, such as a lock file, may be missing.

Needs: impl, test

#### FR-010: Policy for flaky tests

`req:verify/fr-010#1`

`verify.retries.policy` MUST decide about tests that passed only when they were repeated: `allow`, the default, `fail` or
`threshold`. It can be set for each profile. `threshold` without `max_flaky_percent`, or this limit without a policy, is refused.

Needs: impl, test

#### FR-011: No flaky test for a requirement

`req:verify/fr-011#1`

With the policy `fail`, a flaky test MUST NOT verify a requirement. `specknit verify` and `gate` report it as flaky, with a code of
its own in the gate, and scenarios and the other commands do not take it for passed. Flaky tests without a requirement do not matter.

Needs: impl, test

#### FR-012: A limited share of flaky tests

`req:verify/fr-012#1`

With the policy `threshold`, a share of flaky tests above `max_flaky_percent` MUST be a defect. The share is that of all tests that ran in
the reports that count, whether or not they belong to a requirement, and the output has both numbers.

Needs: impl, test

#### FR-013: Unknown attempts

`req:verify/fr-013#1`

If a report does not tell the attempts of a passed test, the policies `fail` and `threshold` MUST NOT be satisfied by it, and the
output says what is unknown.

Needs: impl, test

#### FR-014: Counts

`req:verify/fr-014#1`

The JSON of `verify` and `gate` MUST count the tests behind the requirements as passed, flaky, failed, failed as expected, skipped and
not run, each test once.

Needs: impl, test

#### FR-015: What a test relies on

`req:verify/fr-015#1`

`specknit verify` MUST NOT take a test for passed if something that it relies on (`req:review-inputs/fr-001`), such as test data, is another
one than in the run. The tag is unverified with the file as the reason, and the exit code is `1`, because the results of the other
tests still count.

Needs: impl, test, req:review-inputs/fr-001#*

#### FR-016: What nobody knows about a test

`req:verify/fr-016#1`

If it is not known what a verified test relies on, the text of `specknit verify` MUST say for how many tags, and its JSON the reasons for
each of them. That is no defect.

Needs: impl, test

#### FR-017: Results that Git tracks

`req:verify/fr-017#1`

`specknit verify` MUST refuse results in a file that Git tracks, also if a link leads to it, exit with `2` and name the file: whoever makes
the change can write them, and nothing shows that a test run did. The other commands that look at results MUST NOT count them either. Outside of a
repository nothing is tracked. If Git cannot say it, this is a warning, and an error if `verify.require_fingerprint` is set.

Needs: impl, test

### Key Entities

- **Test tag**: a tag of the kind `test` in code. It stands for one test or for a module of tests.
- **Test result**: the outcome of one test in one run: passed, flaky, failed or skipped.
- **Adapter**: the part that knows a test runner and a language. It links tags to test results.

## Success Criteria *(mandatory)*

### Outcomes Checked by Hand

- specknit verifies its own requirements in CI, with its own tests.
- An adapter for another test runner can be added without changing the verdict or the output.

## Assumptions

- Rust results come from cargo-nextest. `cargo test` has no stable output for programs.
- specknit reads results and does not run tests. How tests are run stays the decision of the project.
- Only tags of the kind `test` are checked. Tags of other kinds, such as an `e2e` of a later adapter, are not.
- A tagged test that is excluded on the current platform did not run, and is reported.
- Files that the trace ignores are not compared with the age of the results, apart from Cargo's own files.
- Adapters for Vitest and Playwright are out of scope here, see `specs/006-runners/`.
