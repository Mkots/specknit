# Feature Specification: Reporters

**Feature Branch**: `030-reporters`

**Created**: 2026-12-24

**Status**: Implemented

**Input**: User description: "Replace the built-in Vitest and Playwright JSON readers with official reporters and one versioned
report format" (issue 70)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Verify what a runner really executed (Priority: P1)

A developer of a web project adds a reporter to the configuration of the test runner once. From then on they run their usual
scripts, and `specknit verify` tells which requirements the results confirm.

**Why this priority**: It is the reason for the feature.

**Independent Test**: Install the packed reporters in a project, run its scripts and verify, without any further option.

**Acceptance Scenarios**:

1. **Given** a tagged test with a table of three rows, **When** all rows pass, **Then** the requirement is verified.
2. **Given** the same test, **When** one row fails, is skipped or was filtered out, **Then** the requirement is not verified, and
   the output names the row and the project.
3. **Given** two projects with the same files and titles, **When** one of them fails, **Then** the other does not hide it.

---

### User Story 2 - Trust a green result (Priority: P1)

A maintainer relies on `specknit verify` in CI. A run that was interrupted, filtered or is missing a part must not look like a
complete one.

**Why this priority**: A false pass is worse than no result.

**Independent Test**: Verify reports of interrupted, filtered and sharded runs, and with a shard or a job missing.

**Acceptance Scenarios**:

1. **Given** three shards of which two have a report, **When** the maintainer verifies, **Then** the missing one is named.
2. **Given** a passed run of unit tests and no run of the browser tests that the settings expect, **When** the maintainer
   verifies, **Then** the result is not green.
3. **Given** reports that a job in CI wrote, **When** another job with the same commit verifies them in another directory,
   **Then** they count.

---

### User Story 3 - Migrate (Priority: P2)

A developer upgrades from the reports of the runners' own JSON reporters.

**Why this priority**: The change breaks existing settings on purpose.

**Independent Test**: Run the new version with old options, old settings and an old report.

**Acceptance Scenarios**:

1. **Given** settings that name `vitest` as the runner, **When** any command reads them, **Then** the message says what to install
   and where the guide is.

### Edge Cases

- A title is computed, or a loop declares the test.
- A function that declares tests is called from several places.
- A table has no rows.
- A runner reports a wrong position, as Vitest does behind a table in a template string.
- A hook fails after all tests of its suite have passed.
- The process ends before the reporter can write.
- Two shards were already merged by the runner, and the raw ones are there as well.
- One shard ran at another commit, or with local changes.
- A run ID was set by hand and used again after a commit.

## Requirements *(mandatory)*

### Functional Requirements

#### FR-001: A published contract

`req:reporters/fr-001#1`

The format of a report MUST be published as a schema with a specification, a policy for compatibility, and valid and invalid
examples. The reporters and the reader are tested with the same examples. The version of the format does not depend on the
version of a package.

Needs: impl, test

#### FR-002: Unusable reports

`req:reporters/fr-002#1`

A report that is malformed, has an unsupported version or contradicts itself MUST be refused with exit code `2` and the reason.
Fields that the reader does not know are ignored.

Needs: impl, test

#### FR-003: Paths of a report

`req:reporters/fr-003#1`

Paths in a report MUST be relative to the root of the project, so that it can be read in another directory. A path that leaves
the workspace of the report is refused, and so is a report of which no test file exists.

Needs: impl, test

#### FR-004: The right test by its position

`req:reporters/fr-004#1`

A tag in JavaScript or TypeScript MUST be linked to the test that contains it or follows it, and through the exact position of
this declaration to all its cases in the report. Rows of a table, tests declared in a loop and computed titles are cases like
others. Each of them has to pass in each project that has it. Titles or the nearest line are never used to guess.

Needs: impl, test, req:runners/fr-005#*

#### FR-005: Suites

`req:reporters/fr-005#1`

A tag at a suite MUST stand for all cases below this suite, by the position of the suite. Every test that the source declares in
it needs a case.

Needs: impl, test

#### FR-006: What cannot be proven

`req:reporters/fr-006#1`

A tag MUST be reported as unresolved with the reason if the report has no positions or none that fits its test, if a table has no
rows, or if the run was filtered and only a run knows the number of cases.

Needs: impl, test, req:runners/fr-006#*

#### FR-007: Partial runs

`req:reporters/fr-007#1`

`specknit verify` MUST NOT be clean with a report of a run that was filtered, focused, interrupted or of unknown extent, or that
failed without a failed test, and MUST name the reason. The results of its tests are still shown.

Needs: impl, test

#### FR-008: Errors outside of tests

`req:reporters/fr-008#1`

An error in a hook, a file or the whole run MUST count as a failure of every tagged test in its scope: the suite, the file, the
project or the run.

Needs: impl, test

#### FR-009: Expected failures

`req:reporters/fr-009#1`

A test that is expected to fail and does MUST be shown as such and MUST NOT verify a requirement.

Needs: impl, test

#### FR-010: Coherent sets

`req:reporters/fr-010#2`

Reports in a directory MUST be read as a set. Shards of a source count together and only if all are present and tested the same
code. A missing shard, two different reports for the same part, a merged report next to its shards, and reports of different runs
are refused with exit code `2`. So are shards with different commits, and one with a commit next to one without: the second was
run with changes, or cannot tell. The message names both files and what they tested. Shards that all have no commit are accepted,
and their age decides.

Needs: impl, test

#### FR-011: Expected reports

`req:reporters/fr-011#1`

An entry in `[[verify.reports]]` MUST be able to name the source, its projects and the number of its shards. If one of them is
missing in the reports, there is no verdict, and the message names it.

Needs: impl, test

#### FR-020: Every applicable project

`req:reporters/fr-020#1`

With `coverage = "all-applicable-projects"`, an entry in `[[verify.reports]]` MUST demand a result of each case of each linked test
in each of its `projects`. A case without one is a defect that names the test and the project, also in the gate. Without
`coverage`, a test counts where it ran.

Needs: impl, test, req:reporters/fr-011#*

#### FR-021: Projects that do not apply

`req:reporters/fr-021#1`

An entry in `[[verify.matrix]]` replaces the projects for the tests of its features, and is inherited by their requirements and
scenarios. Scenarios that apply can leave out some for the tests that they name, if each of them names projects and a reason. In a
project that is left out, a missing or skipped result MUST NOT be a defect, but a failed one is. The report says which projects
were left out, why, and where that is written. What the runner is configured to leave out is no reason.

Needs: impl, test, req:reporters/fr-020#*

#### FR-022: A matrix without gaps

`req:reporters/fr-022#1`

There MUST be no verdict but a message if the matrix names a feature or a project that does not exist, has two entries for a
feature, or leaves out a project that `coverage` demands without a `reason`.

Needs: impl, test

#### FR-012: Verification without settings

`req:reporters/fr-012#1`

Without options and settings, `specknit verify` MUST read the reports in `.specknit/results/`, and in a Cargo project the
default report of nextest. If both exist, it asks for an explicit choice. Options come before the profile, the profile before the
shared settings, and these before the discovery.

Needs: impl, test

#### FR-013: Age after a move

`req:reporters/fr-013#2`

A report that says what it tested MUST count in another checkout with the same content of the source files, whatever their times
are, and MUST be outdated where the content differs. Without that, a source file that is newer than the report makes it outdated,
and a copy of a report never becomes newer.

Needs: impl, test

#### FR-019: One commit for each run

`req:reporters/fr-019#1`

Reports of different sources with the same run ID MUST be refused with exit code `2` if they name different commits, with both
files and both commits. This does not hold for the ID `local`, which stands for the last run of each source, and a report without
a commit is accepted: the age of each source is checked on its own.

Needs: impl, test

#### FR-014: Migration

`req:reporters/fr-014#1`

The runners `vitest` and `playwright` and the JSON of the runners' own reporters MUST be refused, with a message that names the
new package and the guide.

Needs: impl, test

#### FR-015: Vitest

`req:reporters/fr-015#1`

The reporter for Vitest MUST record all collected cases with project, position, suites, expected and actual outcome and attempts,
the errors with their scope, and whether the run was complete, sharded or filtered. A missing setting for the positions is
reported with the setting to add. Reruns in watch mode write nothing.

Needs: impl, test

#### FR-016: Playwright

`req:reporters/fr-016#1`

The reporter for Playwright MUST record the same for the selected tests of each project and repetition, including those that never
started, with each attempt.

Needs: impl, test

#### FR-017: Writing

`req:reporters/fr-017#2`

A reporter MUST replace the report of the previous run when it starts, by one that is marked as incomplete, and write the final
one at once. If it cannot write, the run fails. It works next to other reporters.

It MUST NOT create, change or remove anything outside the project when a link leads there from a place in the project. Then the run
fails before anything is written, and the message names the link. A place outside may be used only if the option `output` names it.

Needs: impl, test

#### FR-018: Publication

`req:reporters/fr-018#1`

The packages of the reporters MUST have the version of `specknit` and be published before it. CI runs both runners, in the lowest
supported and the current version, with the packed files. Only CI and a release show this, so there is no test in the suite.

Needs: impl

### Key Entities

- **Report**: what one process of a runner recorded.
- **Source**: a configuration of a runner that is run as a whole, such as the unit tests of a package. It has a name.
- **Shard**: a part of a source that a process ran.
- **Run**: all processes that belong together, such as those of a workflow in CI.
- **Case**: one execution of a test: a row, a repetition, in one project.

## Success Criteria *(mandatory)*

### Outcomes Checked in CI

- The example monorepo installs both reporters, runs its normal scripts and is verified without further options.

## Assumptions

- The gate over all checks and the selection of affected requirements belong to issue 68. A report only records its extent.
- Vitest from 4.1.0 and Playwright from 1.50 are supported.
- Positions behind a table in a template string are wrong in Vitest, so such tests are unresolved.
- A report that Playwright merged from shards has an unknown extent. The supported way is the directory with all shards.
- Settings of a runner that a command line option replaces, such as another list of files, cannot be told from the configuration.
- specknit does not find out by itself that a job is missing. That needs an entry in the settings.
- Reviews of scenarios keep their rules: a test whose title is computed has no bounded source.
