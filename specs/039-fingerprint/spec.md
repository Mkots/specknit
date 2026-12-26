# Feature Specification: Results tied to the content that was tested

**Feature Branch**: `039-fingerprint`

**Created**: 2026-12-26

**Status**: Implemented

**Input**: User description: "Tie test evidence to the content that was tested, not to file times" (issue 98)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - No pass for code that nobody tested (Priority: P1)

A cache restores a source file with an old modification time. The tests ran before with another version of it. The maintainer relies
on the gate to notice that, because no time shows it.

**Why this priority**: Until now the gate passed. A false pass is worse than no result.

**Independent Test**: Run the tests, change a source file, restore its modification time, and verify.

**Acceptance Scenarios**:

1. **Given** current results, **When** a source file gets another content and keeps its modification time, **Then** there is no
   pass, and the message names the file.
2. **Given** current results, **When** a source file is deleted, **Then** there is no pass.
3. **Given** results of a job, **When** another job checks out the same content with new modification times, **Then** they count.
4. **Given** tests that ran with uncommitted changes, **When** the same files are committed, **Then** the results count.

---

### User Story 2 - Demand a proof in CI (Priority: P1)

A team wants its pipeline to accept only results that prove what they are about.

**Independent Test**: Switch the setting on for the profile of CI, and verify reports with and without a fingerprint.

**Acceptance Scenarios**:

1. **Given** the setting, **When** a report has no fingerprint, **Then** there is an error that says how to get one.
2. **Given** the setting, **When** the results are of another commit than the one that is checked out, **Then** there is an error.
3. **Given** no setting, **When** a report has no fingerprint, **Then** the modification times decide, and a warning says so.

### Edge Cases

- The run started with changed, new or deleted files.
- A file is ignored by Git, such as a lock file that nobody commits.
- The project is a directory of a larger repository.
- Git changes line ends on checkout.
- The commit of the run is not in this repository.
- There is no Git, or no commit.
- A report belongs to another run than the recorded fingerprint.

## Requirements *(mandatory)*

### Functional Requirements

#### FR-001: What a fingerprint is

`req:fingerprint/fr-001#1`

A fingerprint MUST identify the content of every file of the project that Git does not ignore, as it was when the run started: the
commit that was checked out, and each file that differed from it, with the ID of its content or as deleted.

Needs: impl, test

#### FR-002: Content instead of times

`req:fingerprint/fr-002#1`

If a run has a fingerprint, each file that `specknit verify`, `gate` and the other commands hold against the results MUST be
compared by its content, and its modification time plays no part. A new or a deleted source file is a difference as well. Specs,
installed skills and the output of the runners are not compared.

Needs: impl, test, req:verify/fr-006#*, req:reporters/fr-013#*

#### FR-003: The reporters

`req:fingerprint/fr-003#1`

The reporters for Vitest and Playwright MUST record the fingerprint in their report when the run starts, without the `specknit`
program. Without Git or a commit they leave it out.

Needs: impl, test

#### FR-004: Runners without a place for it

`req:fingerprint/fr-004#1`

`specknit fingerprint` MUST record the fingerprint for the run whose ID nextest or an option names, in a file that Git ignores, and
`verify` uses it only for the report with the same ID. It exits with `2` if it cannot record. Only the last 20 files are kept.

Needs: impl, test

#### FR-005: Without a fingerprint

`req:fingerprint/fr-005#1`

If a run has no fingerprint, or its commit is not in the repository, the modification times MUST decide as before, and the output
MUST have a warning with the reason and what to do.

Needs: impl, test

#### FR-006: A required fingerprint

`req:fingerprint/fr-006#1`

With `verify.require_fingerprint = true`, in the shared settings or in a profile, results without a usable fingerprint, and results
of another commit than the one that is checked out, MUST be an error with exit code `2` that says how to get one.

Needs: impl, test

#### FR-007: Files that Git ignores

`req:fingerprint/fr-007#1`

If a file that is held against the results is ignored by Git or outside of the project, its modification time decides, and this
MUST be named in a warning. If fingerprints are required, it is an error.

Needs: impl, test

### Key Entities

- **Fingerprint**: which content a run tested.
- **Run ID**: the name that a runner gives to a run, and that its report repeats.

## Success Criteria *(mandatory)*

### Outcomes Checked in CI

- All three sources of specknit itself carry fingerprints, and the profile of CI demands them.

## Assumptions

- A fingerprint shows a mistake, no forgery. Whoever can write a report can claim anything.
- Compiling belongs to the runner. A file that changes while Cargo compiles, or one that Cargo does not compile again because its
  time is old, is not noticed.
- Files with the Git flags `assume-unchanged` or `skip-worktree` are what Git says about them.
