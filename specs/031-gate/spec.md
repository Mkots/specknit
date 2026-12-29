# Feature Specification: One gate for all checks

**Feature Branch**: `031-gate`

**Created**: 2026-12-24

**Status**: Implemented

**Input**: User description: "Add a unified verification gate with dependency-aware reviews and incremental checks for monorepos" (issue 68, part 1)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - See every lost assurance in one place (Priority: P1)

A maintainer wants one result in CI that says whether the requirements still hold: they are linked, their tests passed, their
outcomes and edge cases are settled, and a person has looked at the tests as they are now.

**Why this priority**: Each command answers one of these questions, and nobody runs five of them before a merge.

**Independent Test**: Break one thing of each kind and run `specknit gate`.

**Acceptance Scenarios**:

1. **Given** an outdated tag, a failed test, an unresolved edge case and a stale review, **When** the maintainer runs the gate,
   **Then** all four are named, and the exit code is `1`.
2. **Given** the same project, **When** they repair one of them, **Then** the other three are still named.
3. **Given** a covered edge case whose test failed, **When** they run the gate, **Then** it is shown as covered, and its test as failed.

---

### User Story 2 - Tell a defect from a check that could not run (Priority: P1)

A job lost a report. The maintainer must not read that as a failed test, and even less as a success.

**Why this priority**: A gate that cannot see something and stays silent is worse than none.

**Independent Test**: Damage a report while a review is stale, and run the gate.

**Acceptance Scenarios**:

1. **Given** a report that cannot be read and a stale review, **When** the gate runs, **Then** the verdict is an error with exit
   code `2`, and the stale review is still named.
2. **Given** a valid report without a result for one test, **When** the gate runs, **Then** this is a defect of the requirement.

### Edge Cases

- The feature has no `scenarios.md` or no `edges.md`.
- A document cannot be read, or an accepted case has lost its scenario.
- A dismissed or not applicable case has no test.
- A scenario or a case names no requirement that exists.
- A tag belongs to no requirement, or two requirements have the same ID.
- The project has tagged tests, and no report at all.

## Requirements *(mandatory)*

### Functional Requirements

#### FR-001: One command that only reads

`req:gate/fr-001#1`

`specknit gate` MUST evaluate the whole project unless a base is given. It reads what is there, offline, and runs no test, calls
no model, records no review and changes no file of the project.

Needs: impl, test

#### FR-002: One verdict

`req:gate/fr-002#1`

The verdict MUST be `pass` with exit code `0` if all required checks passed, `fail` with `1` if there is a known defect, and
`error` with `2` if something could not be evaluated, also if there are defects as well. Then the known defects are still
shown. Every independent reason is a finding of its own.

Needs: impl, test, test:gate/fr-002-two-features

#### FR-003: Traceability

`req:gate/fr-003#1`

Each defect and problem that `specknit trace` finds anywhere in the project MUST be a finding with the wording of flashtrace, at
the requirement that it is about, or at the project if there is none. So is each approval that the policy, or that of
`--trusted-base`, demands and that is missing.

Needs: impl, test, test:gate/fr-003-trusted-base, req:approval/fr-005#*

#### FR-004: Test results

`req:gate/fr-004#1`

Each tagged test that a requirement needs MUST have passed by the rules of `specknit verify` for matching, retries, projects and
age. A failed, skipped, outdated or absent result, a tag that leads to no test, and a run that proves less than its tests say are
defects. A configured report that is missing or cannot be read, and tagged tests without any report, are errors. If execution
evidence is configured, its minimum counts too.

Needs: impl, test, test:gate/fr-004-no-test, test:gate/fr-004-projects, test:gate/fr-004-execution, req:verify/fr-001#*, req:reporters/fr-007#*

#### FR-005: Scenarios and edge cases

`req:gate/fr-005#1`

An outcome that applies MUST have passed as `specknit scenarios` defines it, and every edge case MUST be settled as
`specknit edges` defines it. A missing, unresolved or outdated decision is a defect. A valid dismissal and what does not apply
need no test. The state of an edge case is shown apart from the results of its tests.

Needs: impl, test, test:gate/fr-005-unknown-requirement, req:scenarios/fr-004#*, req:edges/fr-004#*

#### FR-006: Reviews

`req:gate/fr-006#1`

A recorded review that is not current MUST be a defect. If the project requires current reviews, so is a missing one. Neither the
word "yes" in the table nor a passed test makes a review current.

Needs: impl, test, test:gate/fr-006-unverifiable, test:gate/fr-006-without-scenarios, req:scenario-review/fr-005#*

#### FR-007: What nobody asked for

`req:gate/fr-007#2`

A check without its optional document MUST be shown as `not_configured`, and one that does not concern the requirement as
`not_applicable`. Neither fails, unless the [policy](../041-policy/spec.md) demands the check. With `gate.require_scenarios` or `gate.require_edges` in `specknit.toml`, shared or in a profile,
a feature with requirements and without the document is a defect. A document that cannot be read is an error, whatever the
settings are.

Needs: impl, test, req:config/fr-003#*

#### FR-008: One report

`req:gate/fr-008#2`

The first line MUST say whether the policy is satisfied, with its level, and claim no more than that. The report MUST have the verdict, the scope, the state of each check for each evaluated requirement, the counts, and for each
finding a stable code, a message, the place, and the requirement if there is one. The text shows only requirements with findings.
The JSON has a version and every evaluated requirement. The order depends only on the content, and the JSON has neither a time
nor a duration.

Needs: impl, test

#### FR-009: Other destinations

`req:gate/fr-009#1`

`--html-report` and `--github-actions` MUST publish the report as for `specknit verify`.

Needs: impl, test, test:gate/fr-009-unwritable, test:gate/fr-009-not-started, req:reports/fr-006#*

#### FR-010: Results and what tests rely on

`req:gate/fr-010#1`

A passed result MUST NOT count if something that its test relies on (`req:review-inputs/fr-001`) changed after the run started,
also if it is a file without a part in the trace, such as test data. A renewed review does not change that, and a new run renews no
review.

Needs: impl, test, test:gate/fr-010-new-run, req:review-inputs/fr-001#*

#### FR-011: One evaluation

`req:gate/fr-011#2`

All commands MUST come to the same result for a test, a scenario, an edge case and a review, because they use the same evaluation of the same view
of the project. This holds for the gate, for the command for each of them, and for `matrix`, `status` and `explain`.

Needs: impl, test

#### FR-012: Kinds of evidence

`req:gate/fr-012#2`

The text, the JSON, the HTML report and the run summary MUST show the same kinds of evidence, each on its own, as counts for all
evaluated requirements. The JSON and the HTML report MUST also show them for each evaluated requirement:

| Kind | Proven |
|---|---|
| Traced | It is linked to all that it needs |
| Tests passed | The linked tests passed |
| Execution confirmed | One of the tests ran the linked code |
| Reviewed | Each scenario that applies to it has a current recorded review, and there is one |

Evidence that nobody measured MUST NOT look like evidence that is absent, and neither is a kind that the requirement does not need. The
policy decides what is demanded, and MUST NOT change what is shown here.

Needs: impl, test, req:execution/fr-001#*, req:scenario-review/fr-005#*

### Key Entities

- **Check**: traceability, tests, scenarios, edge cases or review, each with one state for a requirement.
- **Finding**: one reason against the verdict, with a code that scripts can rely on.

## Success Criteria *(mandatory)*

### Outcomes Checked by Hand

- From the text alone a reader can say what to repair and where.

## Assumptions

- Nobody can know that all edge cases were found. Covered means that the known ones have a linked test.
- `lint` and `untraced` stay commands of their own: they are about the documents and files, not about a requirement.
- The other commands and their exit codes do not change.
