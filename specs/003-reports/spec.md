# Feature Specification: Reports

**Feature Branch**: `003-reports`

**Created**: 2026-12-22

**Status**: Implemented

**Input**: User description: "Publish Specknit reports in GitHub Actions run summaries, and as standalone HTML files"
(issue 11)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - See on the run page what failed (Priority: P1)

A developer opens a failed run in GitHub Actions and wants to see which requirement, file or test needs attention
without searching the step logs.

**Why this priority**: It is the reason for the feature and useful without the other stories.

**Independent Test**: Run a command with `--github-actions` and a file as the summary destination, and read the file.

**Acceptance Scenarios**:

1. **Given** a project with findings, **When** a step runs `lint`, `trace` or `verify` with `--github-actions`,
   **Then** the run page shows the outcome, the key counts and the places to look at.
2. **Given** a report with hundreds of findings, **When** the step runs, **Then** the summary shows the first ones, says
   how many are missing and points to the log.
3. **Given** a command that cannot run, **When** the step runs, **Then** the summary says so and points to the log.

---

### User Story 2 - Let later steps react (Priority: P2)

A developer wants a later step of the workflow to run only when a command found defects.

**Why this priority**: The exit code already stops a job; this is needed only for finer reactions.

**Independent Test**: Run a command with `--github-actions` and a file as the output destination, and read the file.

**Acceptance Scenarios**:

1. **Given** a step with an `id`, **When** its command finds defects, **Then** the step has the outputs `ok=false` and
   `outcome=defects`.

---

### User Story 3 - Read the full report in a browser (Priority: P2)

A developer wants the complete report as one file to read locally or to attach to a run.

**Why this priority**: It lets the run summary stay short. The first story works without it.

**Independent Test**: Run each command with `--html-report` and open the file without a network connection.

**Acceptance Scenarios**:

1. **Given** a project with findings, **When** the developer passes `--html-report`, **Then** the file shows all of
   them, and the exit code is still `1`.

### Edge Cases

- Paths, test names and messages contain Markdown or HTML.
- The destination file already has content that does not end with a line break.
- Only one of the two destinations is set, or one of them cannot be written.
- An HTML report written into the project is itself a file that flashtrace reads.
- A report from an earlier run exists, and the command now fails.

## Requirements *(mandatory)*

### Functional Requirements

#### FR-001: Run summary

`req:reports/fr-001#1`

With `--github-actions`, `lint`, `trace` and `verify` MUST each append one Markdown section to the file named by
`GITHUB_STEP_SUMMARY`. It states the outcome and the key counts, and lists lint findings with file, line and rule, trace
defects with the ID concerned, and unverified test tags with the requirement and the status of the tests or the reason.

Needs: impl, test

#### FR-002: Short summary

`req:reports/fr-002#1`

The run summary MUST have a limited size, state how many entries were left out, and point to the step log for the full
report. Errors are listed before warnings.

Needs: impl, test

#### FR-003: Safe Markdown

`req:reports/fr-003#1`

Content of the repository MUST NOT be able to change the layout of the run summary.

Needs: impl, test

#### FR-004: Step outputs

`req:reports/fr-004#1`

With `--github-actions`, `lint`, `trace` and `verify` MUST append `ok=true` or `ok=false`, and `outcome=clean`,
`outcome=defects` or `outcome=error`, to the file named by `GITHUB_OUTPUT`.

Needs: impl, test

#### FR-005: Commands that could not run

`req:reports/fr-005#1`

A command that starts but cannot produce a report MUST be recorded as an error in every requested destination, with a
pointer to the log in the run summary. A report of an earlier run MUST NOT remain at the path given to
`--html-report`.

Needs: impl, test

#### FR-006: Unwritable destinations

`req:reports/fr-006#1`

A destination that cannot be written MUST be named on the error stream and MUST NOT keep the others from being written.
The exit code is then `2` if it would have been `0`, and unchanged otherwise.

Needs: impl, test

#### FR-007: Nothing changes without the options

`req:reports/fr-007#2`

`--github-actions` and `--html-report` MUST NOT change what a command prints on the output stream. The
destinations of GitHub Actions are not touched unless `--github-actions` or the project's configuration
(`req:config/fr-005#1`) asks for it, and then a destination whose variable is not set is skipped.

Needs: impl, test

#### FR-008: HTML report

`req:reports/fr-008#1`

With `--html-report`, `lint`, `trace` and `verify` MUST write their full report, clean or not, as one HTML file that
needs no other files.

Needs: impl, test

#### FR-009: Safe HTML

`req:reports/fr-009#1`

Values in an HTML report MUST be escaped, so that they are shown as text.

Needs: impl, test

#### FR-010: Reports are not sources

`req:reports/fr-010#1`

An HTML report inside the project MUST NOT add items to the trace, and MUST NOT make the results of a test run count as
outdated.

Needs: impl, test

### Key Entities

- **Destination**: a place a report is published to: the run summary, the step outputs or an HTML file.
- **Outcome**: clean, defects or error, equal to the exit codes `0`, `1` and `2`.

## Success Criteria *(mandatory)*

### Outcomes Checked by Hand

- specknit's own CI shows a summary for lint, trace and verify on the run page.
- The HTML reports are readable in a light and a dark browser theme.

## Assumptions

- Where a requirement says "with `--github-actions`", the setting of the configuration has the same effect.
- Wrong arguments are rejected before a command starts, so they leave no summary and no outputs.
- `--html-report` replaces an existing file, because the user named it.
- Outputs beyond `ok` and `outcome` can follow when a workflow needs them. Until then, `--json` has the data.
